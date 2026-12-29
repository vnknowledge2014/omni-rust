//! Real JSON-RPC 2.0 `Content-Length`-framed LSP client for `rust-analyzer`
//! with an RAII [`Drop`] guard ensuring zero orphan child processes survive.

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use omni_rust_core::schema::TypedHoleResultV1;
use omni_rust_ports::OsProcessRunner;
use omni_rust_up::resolver::{resolve_for_workspace, rustup_which};
use serde_json::{Value, json};

use crate::CompilerError;
use crate::cal::ActiveCalRing;

/// Discovers the `rust-analyzer` executable via `omni-rust-up`, `rustup which`, or `$CARGO_HOME/bin`.
pub fn find_rust_analyzer(workspace_root: Option<&Path>) -> Result<PathBuf, CompilerError> {
    let lookup_root = workspace_root.unwrap_or_else(|| Path::new("."));
    if let Ok(resolved) = resolve_for_workspace(lookup_root, None)
        && let Some(ra) = resolved.rust_analyzer_path
        && ra.is_file()
    {
        return Ok(ra);
    }

    let runner = OsProcessRunner::new();
    if let Some(ra) = rustup_which(&runner, "stable", "rust-analyzer")
        && ra.is_file()
    {
        return Ok(ra);
    }

    if let Some(cargo_home) = std::env::var_os("CARGO_HOME") {
        let candidate = PathBuf::from(cargo_home).join("bin").join("rust-analyzer");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    if let Some(home) = std::env::var_os("HOME") {
        let candidate = PathBuf::from(home)
            .join(".cargo")
            .join("bin")
            .join("rust-analyzer");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err(CompilerError::LspUnavailable {
        reason: "rust-analyzer not found via omni-rust-up, rustup which, or ~/.cargo/bin"
            .to_owned(),
    })
}

/// Converts a filesystem path into a properly percent-encoded `file://` URI.
pub fn path_to_file_uri(path: &Path) -> Result<String, CompilerError> {
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = abs.to_str().ok_or_else(|| CompilerError::InvalidInput {
        reason: format!("path is not valid UTF-8: {}", abs.display()),
    })?;

    let normalized = raw.replace('\\', "/");
    let mut uri = String::with_capacity(normalized.len() + 16);
    uri.push_str("file://");
    if !normalized.starts_with('/') {
        uri.push('/');
    }
    for byte in normalized.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~' | b':') {
            uri.push(byte as char);
        } else {
            uri.push('%');
            uri.push(hex_nibble(byte >> 4));
            uri.push(hex_nibble(byte & 0x0f));
        }
    }
    Ok(uri)
}

const fn hex_nibble(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

/// Warm LSP session connected to a single `rust-analyzer` child process.
///
/// The [`Drop`] implementation sends LSP `shutdown` + `exit` notifications and
/// force-terminates/reaps the child process if it has not exited within a short
/// grace window, guaranteeing zero orphan `rust-analyzer` processes survive.
pub struct LspSession {
    child: Child,
    child_pid: u32,
    stdin: BufWriter<ChildStdin>,
    rx: Receiver<Result<Value, String>>,
    quiescent: Arc<AtomicBool>,
    next_id: u64,
    shut_down: bool,
    opened_files: BTreeSet<PathBuf>,
}

impl LspSession {
    /// Starts `rust-analyzer` for `workspace_root` and completes the LSP
    /// `initialize` / `initialized` handshake.
    pub fn start(workspace_root: &Path) -> Result<Self, CompilerError> {
        let ra_path = find_rust_analyzer(Some(workspace_root))?;
        let canonical_root =
            fs::canonicalize(workspace_root).unwrap_or_else(|_| workspace_root.to_path_buf());
        let root_uri = path_to_file_uri(&canonical_root)?;
        let workspace_name = canonical_root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("workspace")
            .to_owned();

        let mut cmd = Command::new(&ra_path);
        cmd.current_dir(&canonical_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(cargo_bin) = ra_cargo_bin_dir() {
            let current_path = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = vec![cargo_bin];
            paths.extend(std::env::split_paths(&current_path));
            if let Ok(joined) = std::env::join_paths(paths) {
                cmd.env("PATH", joined);
            }
        }

        let mut child = cmd.spawn().map_err(|err| CompilerError::LspUnavailable {
            reason: format!("failed to spawn {}: {err}", ra_path.display()),
        })?;
        let child_pid = child.id();

        let stdin = match child.stdin.take() {
            Some(s) => BufWriter::new(s),
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CompilerError::LspProtocol {
                    message: "rust-analyzer child stdin pipe was unavailable".to_owned(),
                });
            }
        };
        let stdout = match child.stdout.take() {
            Some(s) => s,
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CompilerError::LspProtocol {
                    message: "rust-analyzer child stdout pipe was unavailable".to_owned(),
                });
            }
        };
        if let Some(stderr) = child.stderr.take() {
            thread::spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut sink = [0u8; 4096];
                while let Ok(n) = reader.read(&mut sink) {
                    if n == 0 {
                        break;
                    }
                }
            });
        }

        let (tx, rx) = mpsc::sync_channel::<Result<Value, String>>(1024);
        let quiescent = Arc::new(AtomicBool::new(false));
        let quiescent_flag = Arc::clone(&quiescent);

        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                match read_lsp_message(&mut reader) {
                    Ok(Some(msg)) => {
                        if msg.get("method").and_then(Value::as_str)
                            == Some("experimental/serverStatus")
                            && let Some(q) = msg
                                .get("params")
                                .and_then(|p| p.get("quiescent"))
                                .and_then(Value::as_bool)
                        {
                            quiescent_flag.store(q, Ordering::SeqCst);
                        }
                        if tx.send(Ok(msg)).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        let _ = tx.send(Err(err));
                        break;
                    }
                }
            }
        });

        let mut session = Self {
            child,
            child_pid,
            stdin,
            rx,
            quiescent,
            next_id: 1,
            shut_down: false,
            opened_files: BTreeSet::new(),
        };

        let init_params = json!({
            "processId": std::process::id(),
            "rootUri": root_uri,
            "workspaceFolders": [{
                "uri": root_uri,
                "name": workspace_name,
            }],
            "capabilities": {
                "textDocument": {
                    "hover": {
                        "dynamicRegistration": false,
                        "contentFormat": ["markdown", "plaintext"]
                    },
                    "completion": {
                        "dynamicRegistration": false,
                        "completionItem": {
                            "snippetSupport": false,
                            "labelDetailsSupport": true
                        }
                    }
                },
                "experimental": {
                    "serverStatusNotification": true
                }
            },
            "initializationOptions": {
                "checkOnSave": false,
                "diagnostics": { "enable": false },
                "cargo": {
                    "buildScripts": { "enable": false }
                },
                "procMacro": { "enable": false }
            }
        });

        let init_result = session.send_request("initialize", init_params, Duration::from_secs(20));
        if let Err(err) = init_result {
            session.shutdown_inner();
            return Err(err);
        }

        if let Err(err) = session.send_notification("initialized", json!({})) {
            session.shutdown_inner();
            return Err(err);
        }

        Ok(session)
    }

    /// Returns the OS process ID of the managed `rust-analyzer` child process.
    #[must_use]
    pub const fn pid(&self) -> u32 {
        self.child_pid
    }

    /// Sends `textDocument/didOpen` (once per file) and queries `textDocument/hover`
    /// and `textDocument/completion` at the 0-based `(line_0, col_0)` cursor position,
    /// retrying until `rust-analyzer` finishes indexing or a 20-second deadline expires.
    pub fn query_typed_hole(
        &mut self,
        file: &Path,
        line_0: u32,
        col_0: u32,
    ) -> Result<TypedHoleResultV1, CompilerError> {
        let canonical = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
        let file_uri = path_to_file_uri(&canonical)?;
        let content = fs::read_to_string(&canonical).map_err(|err| CompilerError::Io {
            path: canonical.display().to_string(),
            message: err.to_string(),
        })?;

        if self.opened_files.insert(canonical.clone()) {
            self.send_notification(
                "textDocument/didOpen",
                json!({
                    "textDocument": {
                        "uri": file_uri,
                        "languageId": "rust",
                        "version": 1,
                        "text": content,
                    }
                }),
            )?;
        }

        let pos_params = json!({
            "textDocument": { "uri": file_uri },
            "position": { "line": line_0, "character": col_0 }
        });

        let deadline = Instant::now() + Duration::from_secs(60);
        let mut hover_markdown: Option<String> = None;
        let mut completions: Vec<String> = Vec::new();

        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let per_req_timeout = deadline
                .saturating_duration_since(now)
                .min(Duration::from_secs(10));

            let mut hover_refreshed_at_quiescent = false;
            let is_quiescent = self.quiescent.load(Ordering::SeqCst);
            let hover_is_unknown = hover_markdown
                .as_deref()
                .is_some_and(|h| h.contains("{unknown}"));
            if (hover_markdown.is_none() || hover_is_unknown)
                && let Ok(hover_resp) =
                    self.send_request("textDocument/hover", pos_params.clone(), per_req_timeout)
            {
                let candidate = extract_hover_markdown(&hover_resp);
                if candidate.is_some() {
                    hover_markdown = candidate;
                }
                if is_quiescent {
                    hover_refreshed_at_quiescent = true;
                }
            }

            let now = Instant::now();
            if completions.is_empty() && now < deadline {
                let comp_timeout = deadline
                    .saturating_duration_since(now)
                    .min(Duration::from_secs(10));
                if let Ok(comp_resp) =
                    self.send_request("textDocument/completion", pos_params.clone(), comp_timeout)
                {
                    completions = extract_completion_labels(&comp_resp);
                }
            }

            let hover_resolved = hover_markdown
                .as_deref()
                .is_some_and(|h| !h.contains("{unknown}"));
            let got_hover = hover_markdown.is_some();
            let got_completions = !completions.is_empty();
            if hover_resolved && got_completions {
                break;
            }
            if is_quiescent
                && (hover_resolved || hover_refreshed_at_quiescent)
                && (got_hover || got_completions)
            {
                break;
            }

            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            thread::sleep(remaining.min(Duration::from_millis(500)));
        }

        let expected_type = hover_markdown
            .as_deref()
            .and_then(extract_expected_type_from_hover);

        Ok(TypedHoleResultV1 {
            file: canonical.display().to_string(),
            line: (line_0 as usize).saturating_add(1),
            col: (col_0 as usize).saturating_add(1),
            expected_type,
            hover_markdown,
            completions,
            active_ring: Some(ActiveCalRing::Ring1StableSurface.as_str().to_owned()),
        })
    }

    /// Gracefully shuts down the `rust-analyzer` session and waits for process exit.
    pub fn shutdown(mut self) {
        self.shutdown_inner();
    }

    fn shutdown_inner(&mut self) {
        if self.shut_down {
            return;
        }
        self.shut_down = true;

        // Best-effort LSP shutdown request + exit notification.
        let _ = self.send_request("shutdown", Value::Null, Duration::from_millis(1500));
        let _ = self.send_notification("exit", Value::Null);
        let _ = self.stdin.flush();

        let wait_deadline = Instant::now() + Duration::from_millis(1500);
        let exited = loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break true,
                Ok(None) => {
                    if Instant::now() >= wait_deadline {
                        break false;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
                Err(_) => break false,
            }
        };

        if !exited {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }

    fn send_notification(&mut self, method: &str, params: Value) -> Result<(), CompilerError> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        write_lsp_message(&mut self.stdin, &payload)
    }

    fn send_request(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, CompilerError> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        write_lsp_message(&mut self.stdin, &payload)?;

        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(CompilerError::LspProtocol {
                    message: format!("timed out waiting for LSP response to '{method}' (id={id})"),
                });
            }

            let msg = match self.rx.recv_timeout(remaining) {
                Ok(Ok(val)) => val,
                Ok(Err(err)) => return Err(CompilerError::LspProtocol { message: err }),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return Err(CompilerError::LspProtocol {
                        message: format!(
                            "timed out waiting for LSP response to '{method}' (id={id})"
                        ),
                    });
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(CompilerError::LspProtocol {
                        message: format!("rust-analyzer stdout closed while awaiting '{method}'"),
                    });
                }
            };

            let msg_id = msg.get("id");
            let msg_method = msg.get("method").and_then(Value::as_str);

            // Handle server-to-client requests so rust-analyzer never stalls.
            if let (Some(req_id), Some(req_method)) = (msg_id, msg_method) {
                let result = if req_method == "workspace/configuration" {
                    let count = msg
                        .get("params")
                        .and_then(|p| p.get("items"))
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                    Value::Array(vec![Value::Null; count])
                } else {
                    Value::Null
                };
                let reply = json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": result,
                });
                let _ = write_lsp_message(&mut self.stdin, &reply);
                continue;
            }

            // Ignore server-to-client notifications.
            if msg_method.is_some() {
                continue;
            }

            if msg_id.and_then(Value::as_u64) == Some(id) {
                if let Some(err_obj) = msg.get("error") {
                    return Err(CompilerError::LspProtocol {
                        message: format!("LSP error for '{method}': {err_obj}"),
                    });
                }
                return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }
}

impl Drop for LspSession {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}

fn ra_cargo_bin_dir() -> Option<PathBuf> {
    if let Some(cargo_home) = std::env::var_os("CARGO_HOME") {
        let p = PathBuf::from(cargo_home).join("bin");
        if p.is_dir() {
            return Some(p);
        }
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".cargo").join("bin"))
        .filter(|p| p.is_dir())
}

fn write_lsp_message<W: Write>(writer: &mut W, payload: &Value) -> Result<(), CompilerError> {
    let body = serde_json::to_vec(payload)?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer
        .write_all(header.as_bytes())
        .map_err(|err| CompilerError::LspProtocol {
            message: format!("failed writing LSP header: {err}"),
        })?;
    writer
        .write_all(&body)
        .map_err(|err| CompilerError::LspProtocol {
            message: format!("failed writing LSP body: {err}"),
        })?;
    writer.flush().map_err(|err| CompilerError::LspProtocol {
        message: format!("failed flushing LSP stream: {err}"),
    })
}

fn read_lsp_message<R: BufRead>(reader: &mut R) -> Result<Option<Value>, String> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = reader
            .read_line(&mut line)
            .map_err(|err| format!("failed reading LSP header line: {err}"))?;
        if bytes_read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':')
            && key.trim().eq_ignore_ascii_case("content-length")
        {
            let parsed = value
                .trim()
                .parse::<usize>()
                .map_err(|err| format!("invalid Content-Length '{value}': {err}"))?;
            content_length = Some(parsed);
        }
    }

    let len = content_length.ok_or_else(|| "missing Content-Length header".to_owned())?;
    if len > 64 * 1024 * 1024 {
        return Err(format!("LSP payload too large: {len} bytes"));
    }
    let mut buf = vec![0u8; len];
    reader
        .read_exact(&mut buf)
        .map_err(|err| format!("failed reading LSP body ({len} bytes): {err}"))?;
    let val =
        serde_json::from_slice::<Value>(&buf).map_err(|err| format!("invalid LSP JSON: {err}"))?;
    Ok(Some(val))
}

fn extract_hover_markdown(result: &Value) -> Option<String> {
    let contents = result.get("contents")?;
    let text = match contents {
        Value::String(s) => s.trim().to_owned(),
        Value::Object(map) => map.get("value").and_then(Value::as_str)?.trim().to_owned(),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(|item| match item {
                    Value::String(s) => Some(s.trim().to_owned()),
                    Value::Object(m) => m
                        .get("value")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().to_owned()),
                    _ => None,
                })
                .filter(|s| !s.is_empty())
                .collect();
            parts.join("\n\n")
        }
        _ => return None,
    };

    if text.is_empty() { None } else { Some(text) }
}

fn extract_expected_type_from_hover(markdown: &str) -> Option<String> {
    // Prefer the first fenced Rust code block returned by rust-analyzer hover.
    let mut rest = markdown;
    while let Some(open) = rest.find("```") {
        let after_open = rest.get(open + 3..)?;
        let line_end = after_open.find('\n')?;
        let body_start = after_open.get(line_end + 1..)?;
        let close = body_start.find("```")?;
        let block = body_start.get(..close)?.trim();
        if !block.is_empty() {
            let first_line = block
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or(block);
            return Some(first_line.to_owned());
        }
        rest = body_start.get(close + 3..)?;
    }

    let first = markdown.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(first.to_owned())
}

fn extract_completion_labels(result: &Value) -> Vec<String> {
    let items = match result {
        Value::Array(arr) => arr.as_slice(),
        Value::Object(map) => map
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]),
        _ => &[],
    };

    items
        .iter()
        .filter_map(|item| item.get("label").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frames_and_parses_content_length_messages() {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": { "ok": true }
        });
        let mut wire = Vec::new();
        write_lsp_message(&mut wire, &payload).unwrap();
        let mut reader = BufReader::new(Cursor::new(wire));
        let decoded = read_lsp_message(&mut reader).unwrap().unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn extracts_hover_and_completion_fields() {
        let hover = json!({
            "contents": {
                "kind": "markdown",
                "value": "```rust\nlet x: Vec<String>\n```\n\nLocal binding"
            }
        });
        let md = extract_hover_markdown(&hover).unwrap();
        assert_eq!(
            extract_expected_type_from_hover(&md).as_deref(),
            Some("let x: Vec<String>")
        );

        let comps = json!({
            "isIncomplete": false,
            "items": [
                { "label": "push" },
                { "label": "len" }
            ]
        });
        assert_eq!(extract_completion_labels(&comps), vec!["push", "len"]);
    }

    #[test]
    fn encodes_file_uri_with_spaces() {
        let uri = path_to_file_uri(Path::new("/tmp/my workspace/src/main.rs")).unwrap();
        assert!(uri.starts_with("file:///"));
        assert!(uri.contains("my%20workspace/src/main.rs"));
    }
}

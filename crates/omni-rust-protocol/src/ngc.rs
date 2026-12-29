//! GAP NGC JSON-RPC 2.0 server over `stdio://` and owner-only `unix://` domain sockets.
//!
//! Logical branches exposed:
//! - `omni_rustc`: `cal.check`, `borrow.explain`, `layout.inspect`, `impact.plan`, `mir.inspect`, `hole.query`
//! - `omni_rust_verify`: `lint.workspace`, `verify.ladder`, `port.selftest`, `port.branches`, `receipt.verify`
//! - `omni_rust_silicon`: `hardware.detect`, `mca.inspect`
//! - `omni_rust_upstream`: `doctor`, `matrix`, `delta`, `draft` (local inbox only; `submit` is always denied)

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use omni_rust_architect::linter::{lint_workspace, summarize_findings};
use omni_rust_borrow::{
    extract_borrow_loan_graphs, parse_rustc_json_diagnostics, parse_textual_mir, rank_repairs,
};
use omni_rust_compiler::cal::{check_workspace, inspect_mir_file};
use omni_rust_compiler::impact::plan_impact;
use omni_rust_compiler::layout::inspect_type_layouts;
use omni_rust_compiler::lsp_daemon::LspSession;
use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::schema::{
    Edition, RustVersion, SCHEMA_VERSION, VerificationReceiptV1, VerificationTier,
};
use omni_rust_silicon::mca::inspect_multi_arch;
use omni_rust_up::doctor::run_doctor;
use omni_rust_up::upstream::{AI_POLICY_REFERENCE, AUTO_SUBMIT_FORBIDDEN, package_upstream_draft};
use omni_rust_up::watchdog::{run_matrix, watch_version_delta_for_edition};
use omni_rust_verify::ladder::run_verification_ladder;
use omni_rust_verify::port_oracle::{
    extract_static_branches, run_rust_anything_selftest_with_only,
};
use omni_rust_verify::receipt_builder::verify_receipt_offline;
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::sync::{Semaphore, watch};

use crate::{
    BoundedLine, ERR_POLICY_DENIED, MAX_LINE_BYTES, ProtocolError, read_bounded_line,
    wrap_untrusted,
};

const MAX_UNIX_CONNECTIONS: usize = 16;
const DEFAULT_INBOX_DIR: &str = ".omni-rust/upstream-inbox";

/// Wire protocol version identifier returned by `Describe`.
pub const NGC_PROTOCOL_VERSION: &str = "gap-ngc/2.1";

/// Processes a single JSON-RPC 2.0 NDJSON line and returns an optional serialized response.
///
/// Returns `None` for valid JSON-RPC notifications (requests without an `"id"` field).
#[must_use]
pub fn handle_ngc_line(raw_line: &str) -> Option<String> {
    if raw_line.len() > MAX_LINE_BYTES {
        let resp = jsonrpc_error(
            Value::Null,
            -32600,
            format!("request line exceeds {MAX_LINE_BYTES} bytes"),
            None,
        );
        return serde_json::to_string(&resp).ok();
    }

    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let parsed: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(err) => {
            let resp = jsonrpc_error(Value::Null, -32700, format!("parse error: {err}"), None);
            return serde_json::to_string(&resp).ok();
        }
    };

    dispatch_ngc_value(&parsed).and_then(|v| serde_json::to_string(&v).ok())
}

/// Dispatches a parsed JSON-RPC 2.0 request object against the 4 logical NGC branches.
///
/// Returns `None` for valid notifications without an `"id"` field.
#[must_use]
pub fn dispatch_ngc_value(req: &Value) -> Option<Value> {
    let Some(obj) = req.as_object() else {
        return Some(jsonrpc_error(
            Value::Null,
            -32600,
            "invalid request: expected JSON object",
            None,
        ));
    };

    let has_id = obj.contains_key("id");
    let id = obj.get("id").cloned().unwrap_or(Value::Null);

    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(jsonrpc_error(
            id,
            -32600,
            "invalid request: jsonrpc must be '2.0'",
            None,
        ));
    }

    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(jsonrpc_error(
            id,
            -32600,
            "invalid request: missing string 'method'",
            None,
        ));
    };

    let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

    let outcome = match method {
        "Describe" => Ok(build_describe()),
        "Health" => Ok(build_health()),
        "Query" => handle_query(&params),
        "Mutate" => handle_mutate(&params),
        other if is_submit_operation(other) || other == "omni_rust_upstream.submit" => {
            Err(policy_denied_upstream_submit())
        }
        other => Err(RpcError::new(-32601, format!("method not found: {other}"))),
    };

    if !has_id {
        return None;
    }

    Some(match outcome {
        Ok(result) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        }),
        Err(err) => jsonrpc_error(id, err.code, err.message, err.data),
    })
}

/// Runs the GAP NGC JSON-RPC 2.0 server over `stdin`/`stdout` (NDJSON).
///
/// # Errors
///
/// Returns [`ProtocolError::Io`] on unrecoverable stream I/O failure.
pub async fn serve_ngc_stdio() -> Result<(), ProtocolError> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    serve_ngc_stream(BufReader::new(stdin), stdout).await
}

/// Runs the GAP NGC JSON-RPC 2.0 server on an owner-only Unix domain socket.
///
/// Enforces:
/// - parent directory is not a symlink and has mode `0o700`
/// - socket path is not a symlink (nor regular file or directory)
/// - bound socket file has mode `0o600`
/// - graceful shutdown removes the socket file
///
/// # Errors
///
/// Returns [`ProtocolError::InsecureSocket`] if symlink or mode invariants fail, or
/// [`ProtocolError::Io`] on bind/accept failures.
#[cfg(unix)]
pub async fn serve_ngc_unix(
    socket_path: &Path,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), ProtocolError> {
    let path_owned = socket_path.to_path_buf();
    let safe_path = tokio::task::spawn_blocking(move || prepare_unix_socket_path(&path_owned))
        .await
        .map_err(|err| ProtocolError::Io {
            context: "prepare socket join".to_owned(),
            message: err.to_string(),
        })??;

    let listener = tokio::net::UnixListener::bind(&safe_path).map_err(|err| ProtocolError::Io {
        context: format!("bind unix socket {}", safe_path.display()),
        message: err.to_string(),
    })?;

    let chmod_path = safe_path.clone();
    if let Err(err) = tokio::task::spawn_blocking(move || set_socket_mode_0600(&chmod_path))
        .await
        .map_err(|join_err| ProtocolError::Io {
            context: "chmod socket join".to_owned(),
            message: join_err.to_string(),
        })
        .and_then(|res| res)
    {
        let cleanup_path = safe_path.clone();
        let _ = tokio::task::spawn_blocking(move || remove_socket_if_socket(&cleanup_path)).await;
        return Err(err);
    }

    let permits = Arc::new(Semaphore::new(MAX_UNIX_CONNECTIONS));
    let accept_result: Result<(), ProtocolError> = loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break Ok(());
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _addr)) => {
                        let Ok(permit) = Arc::clone(&permits).try_acquire_owned() else {
                            drop(stream);
                            continue;
                        };
                        tokio::spawn(async move {
                            let _permit = permit;
                            let (read_half, write_half) = stream.into_split();
                            let _ = serve_ngc_stream(BufReader::new(read_half), write_half).await;
                        });
                    }
                    Err(err) => {
                        break Err(ProtocolError::Io {
                            context: format!("accept on unix socket {}", safe_path.display()),
                            message: err.to_string(),
                        });
                    }
                }
            }
        }
    };

    drop(listener);
    let cleanup_path = safe_path.clone();
    let _ = tokio::task::spawn_blocking(move || remove_socket_if_socket(&cleanup_path)).await;
    accept_result
}

/// Non-Unix placeholder returning [`ProtocolError::Invalid`].
#[cfg(not(unix))]
pub async fn serve_ngc_unix(
    _socket_path: &Path,
    _shutdown: watch::Receiver<bool>,
) -> Result<(), ProtocolError> {
    Err(ProtocolError::Invalid(
        "unix domain sockets are only supported on Unix targets".to_owned(),
    ))
}

async fn serve_ngc_stream<R, W>(mut reader: R, mut writer: W) -> Result<(), ProtocolError>
where
    R: tokio::io::AsyncBufRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    loop {
        let line = match read_bounded_line(&mut reader, MAX_LINE_BYTES).await {
            Ok(BoundedLine::Eof) => break,
            Ok(BoundedLine::Line(l)) => l,
            Ok(BoundedLine::TooLarge) => {
                let err_json = jsonrpc_error(
                    Value::Null,
                    -32600,
                    format!("request line exceeds {MAX_LINE_BYTES} bytes"),
                    None,
                );
                if let Ok(encoded) = serde_json::to_string(&err_json) {
                    write_ndjson_line(&mut writer, &encoded).await?;
                }
                continue;
            }
            Ok(BoundedLine::InvalidUtf8) => {
                let err_json = jsonrpc_error(
                    Value::Null,
                    -32700,
                    "parse error: input line is not valid UTF-8",
                    None,
                );
                if let Ok(encoded) = serde_json::to_string(&err_json) {
                    write_ndjson_line(&mut writer, &encoded).await?;
                }
                continue;
            }
            Err(err) => {
                return Err(ProtocolError::Io {
                    context: "read NGC line".to_owned(),
                    message: err.to_string(),
                });
            }
        };

        let response = tokio::task::spawn_blocking(move || handle_ngc_line(&line))
            .await
            .map_err(|err| ProtocolError::Io {
                context: "NGC handler join".to_owned(),
                message: err.to_string(),
            })?;

        if let Some(encoded) = response {
            write_ndjson_line(&mut writer, &encoded).await?;
        }
    }
    Ok(())
}

async fn write_ndjson_line<W>(writer: &mut W, line: &str) -> Result<(), ProtocolError>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    writer
        .write_all(line.as_bytes())
        .await
        .map_err(|err| ProtocolError::Io {
            context: "write NGC response".to_owned(),
            message: err.to_string(),
        })?;
    writer
        .write_all(b"\n")
        .await
        .map_err(|err| ProtocolError::Io {
            context: "write NGC newline".to_owned(),
            message: err.to_string(),
        })?;
    writer.flush().await.map_err(|err| ProtocolError::Io {
        context: "flush NGC response".to_owned(),
        message: err.to_string(),
    })?;
    Ok(())
}

#[cfg(unix)]
fn prepare_unix_socket_path(socket_path: &Path) -> Result<PathBuf, ProtocolError> {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};

    let Some(file_name) = socket_path.file_name() else {
        return Err(ProtocolError::InsecureSocket {
            path: socket_path.display().to_string(),
            reason: "socket path must include a file name".to_owned(),
        });
    };
    let Some(parent) = socket_path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return Err(ProtocolError::InsecureSocket {
            path: socket_path.display().to_string(),
            reason: "socket path must include an explicit parent directory".to_owned(),
        });
    };

    if let Ok(meta) = fs::symlink_metadata(parent) {
        if meta.file_type().is_symlink() {
            return Err(ProtocolError::InsecureSocket {
                path: parent.display().to_string(),
                reason: "parent directory must not be a symlink".to_owned(),
            });
        }
        if !meta.is_dir() {
            return Err(ProtocolError::InsecureSocket {
                path: parent.display().to_string(),
                reason: "parent path exists and is not a directory".to_owned(),
            });
        }
    } else {
        fs::create_dir_all(parent).map_err(|err| ProtocolError::Io {
            context: format!("create socket parent dir {}", parent.display()),
            message: err.to_string(),
        })?;
        // Re-check symlink invariant after creation.
        let meta = fs::symlink_metadata(parent).map_err(|err| ProtocolError::Io {
            context: format!("stat socket parent dir {}", parent.display()),
            message: err.to_string(),
        })?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(ProtocolError::InsecureSocket {
                path: parent.display().to_string(),
                reason: "parent directory failed post-create symlink check".to_owned(),
            });
        }
    }

    fs::set_permissions(parent, fs::Permissions::from_mode(0o700)).map_err(|err| {
        ProtocolError::Io {
            context: format!("chmod 0700 {}", parent.display()),
            message: err.to_string(),
        }
    })?;

    let candidate = parent.join(file_name);
    if let Ok(meta) = fs::symlink_metadata(&candidate) {
        let ftype = meta.file_type();
        if ftype.is_symlink() {
            return Err(ProtocolError::InsecureSocket {
                path: candidate.display().to_string(),
                reason: "refusing to bind or unlink symlinked socket path".to_owned(),
            });
        }
        if !ftype.is_socket() {
            return Err(ProtocolError::InsecureSocket {
                path: candidate.display().to_string(),
                reason: "existing path is not a Unix domain socket".to_owned(),
            });
        }
        fs::remove_file(&candidate).map_err(|err| ProtocolError::Io {
            context: format!("remove stale socket {}", candidate.display()),
            message: err.to_string(),
        })?;
    }

    Ok(candidate)
}

#[cfg(unix)]
fn set_socket_mode_0600(socket_path: &Path) -> Result<(), ProtocolError> {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};

    let meta = fs::symlink_metadata(socket_path).map_err(|err| ProtocolError::Io {
        context: format!("stat socket {}", socket_path.display()),
        message: err.to_string(),
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_socket() {
        return Err(ProtocolError::InsecureSocket {
            path: socket_path.display().to_string(),
            reason: "bound path is not a regular Unix domain socket".to_owned(),
        });
    }
    fs::set_permissions(socket_path, fs::Permissions::from_mode(0o600)).map_err(|err| {
        ProtocolError::Io {
            context: format!("chmod 0600 {}", socket_path.display()),
            message: err.to_string(),
        }
    })
}

#[cfg(unix)]
fn remove_socket_if_socket(socket_path: &Path) {
    use std::os::unix::fs::FileTypeExt;

    if let Ok(meta) = fs::symlink_metadata(socket_path)
        && !meta.file_type().is_symlink()
        && meta.file_type().is_socket()
    {
        let _ = fs::remove_file(socket_path);
    }
}

struct RpcError {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    fn with_data(code: i64, message: impl Into<String>, data: Value) -> Self {
        Self {
            code,
            message: message.into(),
            data: Some(data),
        }
    }
}

fn jsonrpc_error(id: Value, code: i64, message: impl Into<String>, data: Option<Value>) -> Value {
    let mut err = serde_json::Map::new();
    err.insert("code".to_owned(), json!(code));
    err.insert("message".to_owned(), json!(message.into()));
    if let Some(d) = data {
        err.insert("data".to_owned(), d);
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": Value::Object(err),
    })
}

fn policy_denied_upstream_submit() -> RpcError {
    RpcError::with_data(
        ERR_POLICY_DENIED,
        format!(
            "upstream submission denied under {AI_POLICY_REFERENCE}: automated PR/issue submission is forbidden; use omni_rust_upstream.draft for local human review"
        ),
        json!({
            "policy_reference": AI_POLICY_REFERENCE,
            "auto_submit_allowed": !AUTO_SUBMIT_FORBIDDEN,
            "human_signoff_required": true,
        }),
    )
}

fn is_submit_operation(op: &str) -> bool {
    matches!(
        op.trim().to_ascii_lowercase().as_str(),
        "submit"
            | "upstream.submit"
            | "omni_rust_upstream.submit"
            | "auto_pr"
            | "pr.open"
            | "issue.submit"
    )
}

fn build_describe() -> Value {
    json!({
        "protocol_version": NGC_PROTOCOL_VERSION,
        "schema_version": SCHEMA_VERSION,
        "server": "omni-rust",
        "server_version": env!("CARGO_PKG_VERSION"),
        "max_line_bytes": MAX_LINE_BYTES,
        "auto_submit_allowed": !AUTO_SUBMIT_FORBIDDEN,
        "ai_policy_reference": AI_POLICY_REFERENCE,
        "branches": [
            {
                "id": "omni_rustc",
                "mode": "read_only",
                "operations": [
                    "cal.check",
                    "borrow.explain",
                    "layout.inspect",
                    "impact.plan",
                    "mir.inspect",
                    "hole.query"
                ]
            },
            {
                "id": "omni_rust_verify",
                "mode": "read_only",
                "operations": [
                    "lint.workspace",
                    "verify.ladder",
                    "port.selftest",
                    "port.branches",
                    "receipt.verify"
                ]
            },
            {
                "id": "omni_rust_silicon",
                "mode": "read_only",
                "operations": [
                    "hardware.detect",
                    "mca.inspect"
                ]
            },
            {
                "id": "omni_rust_upstream",
                "mode": "read_only_and_local_inbox",
                "operations": [
                    "doctor",
                    "matrix",
                    "delta",
                    "draft"
                ],
                "denied_operations": [
                    "submit",
                    "upstream.submit"
                ]
            }
        ]
    })
}

fn build_health() -> Value {
    json!({
        "status": "ok",
        "schema_version": SCHEMA_VERSION,
        "hardware": HardwareProfile::detect(),
        "branches": ["omni_rustc", "omni_rust_verify", "omni_rust_silicon", "omni_rust_upstream"],
        "auto_submit_allowed": !AUTO_SUBMIT_FORBIDDEN,
    })
}

fn extract_branch_op(params: &Value) -> Result<(&str, &str, &Value), RpcError> {
    let branch = params
        .get("branch")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'branch'"))?;
    let operation = params
        .get("operation")
        .or_else(|| params.get("op"))
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'operation'"))?;
    let args = params.get("args").unwrap_or(&Value::Null);
    Ok((branch, operation, args))
}

fn handle_query(params: &Value) -> Result<Value, RpcError> {
    let (branch, operation, args) = extract_branch_op(params)?;
    if branch == "omni_rust_upstream" && is_submit_operation(operation) {
        return Err(policy_denied_upstream_submit());
    }

    match (branch, operation) {
        ("omni_rustc", "cal.check") => op_cal_check(args),
        ("omni_rustc", "borrow.explain") => op_borrow_explain(args),
        ("omni_rustc", "layout.inspect") => op_layout_inspect(args),
        ("omni_rustc", "impact.plan") => op_impact_plan(args),
        ("omni_rustc", "mir.inspect") => op_mir_inspect(args),
        ("omni_rustc", "hole.query") => op_hole_query(args),

        ("omni_rust_verify", "lint.workspace") => op_lint_workspace(args),
        ("omni_rust_verify", "verify.ladder") => op_verify_ladder(args),
        ("omni_rust_verify", "port.selftest") => op_port_selftest(args),
        ("omni_rust_verify", "port.branches") => op_port_branches(args),
        ("omni_rust_verify", "receipt.verify") => op_receipt_verify(args),

        ("omni_rust_silicon", "hardware.detect") => op_hardware_detect(),
        ("omni_rust_silicon", "mca.inspect") => op_mca_inspect(args),

        ("omni_rust_upstream", "doctor") => op_upstream_doctor(args),
        ("omni_rust_upstream", "matrix") => op_upstream_matrix(args),
        ("omni_rust_upstream", "delta") => op_upstream_delta(args),
        ("omni_rust_upstream", "draft") => Err(RpcError::new(
            -32600,
            "omni_rust_upstream.draft writes to the local inbox directory; invoke via Mutate",
        )),

        _ => Err(RpcError::new(
            -32601,
            format!("unknown query operation '{branch}.{operation}'"),
        )),
    }
}

fn handle_mutate(params: &Value) -> Result<Value, RpcError> {
    let (branch, operation, args) = extract_branch_op(params)?;
    if is_submit_operation(operation) {
        return Err(policy_denied_upstream_submit());
    }

    match (branch, operation) {
        ("omni_rust_upstream", "draft") => op_upstream_draft(args),
        _ => Err(RpcError::with_data(
            ERR_POLICY_DENIED,
            format!(
                "mutation '{branch}.{operation}' denied by policy: only local-inbox 'omni_rust_upstream.draft' is permitted"
            ),
            json!({
                "branch": branch,
                "operation": operation,
                "auto_submit_allowed": !AUTO_SUBMIT_FORBIDDEN,
            }),
        )),
    }
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn parse_opt_msrv(args: &Value) -> Result<Option<RustVersion>, RpcError> {
    match opt_str(args, "msrv") {
        Some(raw) => RustVersion::from_str(raw)
            .map(Some)
            .map_err(|err| RpcError::new(-32602, err.to_string())),
        None => Ok(None),
    }
}

fn parse_opt_edition(args: &Value, default: Edition) -> Result<Edition, RpcError> {
    match opt_str(args, "edition") {
        Some(raw) => Edition::from_str(raw).map_err(|err| RpcError::new(-32602, err.to_string())),
        None => Ok(default),
    }
}

fn op_cal_check(args: &Value) -> Result<Value, RpcError> {
    let path = Path::new(opt_str(args, "path").unwrap_or("."));
    let msrv = parse_opt_msrv(args)?;
    let mut report =
        check_workspace(path, msrv).map_err(|err| RpcError::new(-32603, err.to_string()))?;
    for diag in &mut report.diagnostics {
        if let Some(rendered) = diag.rendered.take() {
            diag.rendered = Some(wrap_untrusted(&rendered));
        }
    }
    serde_json::to_value(report).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_borrow_explain(args: &Value) -> Result<Value, RpcError> {
    let json_text = if let Some(inline) = opt_str(args, "diagnostics_json") {
        inline.to_owned()
    } else if let Some(file) = opt_str(args, "file") {
        fs::read_to_string(file).map_err(|err| RpcError::new(-32603, err.to_string()))?
    } else {
        return Err(RpcError::new(
            -32602,
            "provide 'diagnostics_json' or 'file'",
        ));
    };

    let source_text = match opt_str(args, "source_file") {
        Some(p) => {
            Some(fs::read_to_string(p).map_err(|err| RpcError::new(-32603, err.to_string()))?)
        }
        None => opt_str(args, "source").map(str::to_owned),
    };

    let diags = parse_rustc_json_diagnostics(&json_text);
    let graphs = extract_borrow_loan_graphs(&diags);
    let repairs: Vec<Value> = graphs
        .iter()
        .map(|g| {
            json!({
                "error_code": g.error_code,
                "graph": g,
                "repairs": rank_repairs(g, source_text.as_deref()),
            })
        })
        .collect();
    Ok(json!({
        "diagnostics_count": diags.len(),
        "loan_graphs": graphs,
        "repairs": repairs,
    }))
}

fn op_layout_inspect(args: &Value) -> Result<Value, RpcError> {
    let source = if let Some(s) = opt_str(args, "source") {
        s.to_owned()
    } else if let Some(file) = opt_str(args, "file") {
        fs::read_to_string(file).map_err(|err| RpcError::new(-32603, err.to_string()))?
    } else {
        return Err(RpcError::new(-32602, "provide 'source' or 'file'"));
    };

    let type_names: Vec<String> = args
        .get("types")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if type_names.is_empty() {
        return Err(RpcError::new(-32602, "missing non-empty 'types' array"));
    }
    let refs: Vec<&str> = type_names.iter().map(String::as_str).collect();
    let edition = parse_opt_edition(args, Edition::E2024)?;
    let layouts = inspect_type_layouts(&source, &refs, edition)
        .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(layouts).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_impact_plan(args: &Value) -> Result<Value, RpcError> {
    let workspace = Path::new(opt_str(args, "workspace").unwrap_or("."));
    let files: Vec<String> = args
        .get("files")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if files.is_empty() {
        return Err(RpcError::new(-32602, "missing non-empty 'files' array"));
    }
    let plan =
        plan_impact(workspace, &files).map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(plan).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_mir_inspect(args: &Value) -> Result<Value, RpcError> {
    if let Some(mir_text) = opt_str(args, "mir_text") {
        let summaries = parse_textual_mir(mir_text);
        return serde_json::to_value(summaries)
            .map_err(|err| RpcError::new(-32603, err.to_string()));
    }
    let file = opt_str(args, "file")
        .ok_or_else(|| RpcError::new(-32602, "provide 'file' or 'mir_text'"))?;
    let edition = parse_opt_edition(args, Edition::E2024)?;
    let msrv = parse_opt_msrv(args)?;
    let summaries = inspect_mir_file(Path::new(file), edition, msrv)
        .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(summaries).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_hole_query(args: &Value) -> Result<Value, RpcError> {
    let file = opt_str(args, "file")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'file'"))?;
    let workspace = Path::new(opt_str(args, "workspace").unwrap_or("."));
    let (line_0, col_0) = if let (Some(l0), Some(c0)) = (
        args.get("line_0").and_then(Value::as_u64),
        args.get("col_0").and_then(Value::as_u64),
    ) {
        (
            u32::try_from(l0).map_err(|_| RpcError::new(-32602, "line_0 out of range"))?,
            u32::try_from(c0).map_err(|_| RpcError::new(-32602, "col_0 out of range"))?,
        )
    } else {
        let line = args
            .get("line")
            .and_then(Value::as_u64)
            .ok_or_else(|| RpcError::new(-32602, "missing integer parameter 'line'"))?;
        let col = args
            .get("col")
            .and_then(Value::as_u64)
            .ok_or_else(|| RpcError::new(-32602, "missing integer parameter 'col'"))?;
        (
            u32::try_from(line.saturating_sub(1))
                .map_err(|_| RpcError::new(-32602, "line out of range"))?,
            u32::try_from(col.saturating_sub(1))
                .map_err(|_| RpcError::new(-32602, "col out of range"))?,
        )
    };

    let mut session =
        LspSession::start(workspace).map_err(|err| RpcError::new(-32603, err.to_string()))?;
    let result = session.query_typed_hole(Path::new(file), line_0, col_0);
    session.shutdown();
    let mut hole = result.map_err(|err| RpcError::new(-32603, err.to_string()))?;
    if let Some(hover) = hole.hover_markdown.take() {
        hole.hover_markdown = Some(wrap_untrusted(&hover));
    }
    serde_json::to_value(hole).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_lint_workspace(args: &Value) -> Result<Value, RpcError> {
    let path = Path::new(opt_str(args, "path").unwrap_or("."));
    let findings = lint_workspace(path).map_err(|err| RpcError::new(-32603, err.to_string()))?;
    let summary = summarize_findings(&findings);
    Ok(json!({
        "summary": summary,
        "findings": findings,
    }))
}

fn op_verify_ladder(args: &Value) -> Result<Value, RpcError> {
    let path = Path::new(opt_str(args, "path").unwrap_or("."));
    let tier = parse_tier(opt_str(args, "tier").unwrap_or("L1"))?;
    let skip_cargo_check = args
        .get("skip_cargo_check")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let report = run_verification_ladder(path, tier, skip_cargo_check)
        .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(report).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn parse_tier(raw: &str) -> Result<VerificationTier, RpcError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "L0" => Ok(VerificationTier::L0),
        "L1" => Ok(VerificationTier::L1),
        "L2" => Ok(VerificationTier::L2),
        "L3" => Ok(VerificationTier::L3),
        other => Err(RpcError::new(
            -32602,
            format!("invalid tier '{other}': expected L0, L1, L2, or L3"),
        )),
    }
}

fn op_port_selftest(args: &Value) -> Result<Value, RpcError> {
    let lang = opt_str(args, "lang");
    let only_owned: Vec<String> = args
        .get("only")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let only_refs: Vec<&str> = only_owned.iter().map(String::as_str).collect();
    let only_arg = if only_refs.is_empty() {
        None
    } else {
        Some(only_refs.as_slice())
    };
    let report = run_rust_anything_selftest_with_only(lang, only_arg)
        .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(report).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_port_branches(args: &Value) -> Result<Value, RpcError> {
    let path = opt_str(args, "path")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'path'"))?;
    let map = extract_static_branches(Path::new(path))
        .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(map).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_receipt_verify(args: &Value) -> Result<Value, RpcError> {
    let receipt: VerificationReceiptV1 = if let Some(obj) = args.get("receipt") {
        if let Some(path) = obj.as_str() {
            let text =
                fs::read_to_string(path).map_err(|err| RpcError::new(-32603, err.to_string()))?;
            serde_json::from_str(&text).map_err(|err| RpcError::new(-32602, err.to_string()))?
        } else {
            serde_json::from_value(obj.clone())
                .map_err(|err| RpcError::new(-32602, err.to_string()))?
        }
    } else if let Some(path) = opt_str(args, "receipt_path") {
        let text =
            fs::read_to_string(path).map_err(|err| RpcError::new(-32603, err.to_string()))?;
        serde_json::from_str(&text).map_err(|err| RpcError::new(-32602, err.to_string()))?
    } else {
        return Err(RpcError::new(
            -32602,
            "provide 'receipt' (JSON object or file path) or 'receipt_path'",
        ));
    };

    let pubkey_text = if let Some(inline) = opt_str(args, "pubkey") {
        if Path::new(inline).is_file() {
            fs::read_to_string(inline).map_err(|err| RpcError::new(-32603, err.to_string()))?
        } else {
            inline.to_owned()
        }
    } else if let Some(path) = opt_str(args, "pubkey_path") {
        fs::read_to_string(path).map_err(|err| RpcError::new(-32603, err.to_string()))?
    } else {
        return Err(RpcError::new(-32602, "provide 'pubkey' or 'pubkey_path'"));
    };

    match verify_receipt_offline(&receipt, &pubkey_text) {
        Ok(()) => Ok(json!({
            "valid": true,
            "id": receipt.id,
            "issuer": receipt.issuer,
            "blake3_digest": receipt.proof.blake3_digest,
        })),
        Err(err) => Ok(json!({
            "valid": false,
            "id": receipt.id,
            "error": err.to_string(),
        })),
    }
}

fn op_hardware_detect() -> Result<Value, RpcError> {
    Ok(json!({
        "host": HardwareProfile::detect(),
        "catalog": HardwareProfile::catalog(),
    }))
}

fn op_mca_inspect(args: &Value) -> Result<Value, RpcError> {
    let source = if let Some(s) = opt_str(args, "source") {
        s.to_owned()
    } else if let Some(file) = opt_str(args, "file") {
        fs::read_to_string(file).map_err(|err| RpcError::new(-32603, err.to_string()))?
    } else {
        return Err(RpcError::new(-32602, "provide 'source' or 'file'"));
    };
    let symbol = opt_str(args, "symbol")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'symbol'"))?;

    let target_pairs: Vec<(String, String)> = match args.get("targets").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() => arr
            .iter()
            .filter_map(|item| {
                let triple = item.get("triple")?.as_str()?.to_owned();
                let mcpu = item.get("mcpu")?.as_str()?.to_owned();
                Some((triple, mcpu))
            })
            .collect(),
        _ => {
            let host = HardwareProfile::detect();
            let triple = if host.host_arch == "aarch64" && host.host_os == "macos" {
                "aarch64-apple-darwin"
            } else if host.host_arch == "x86_64" && host.host_os == "macos" {
                "x86_64-apple-darwin"
            } else if host.host_arch == "aarch64" {
                "aarch64-unknown-linux-gnu"
            } else {
                "x86_64-unknown-linux-gnu"
            };
            vec![(triple.to_owned(), host.host_mcpu_hint)]
        }
    };
    let target_refs: Vec<(&str, &str)> = target_pairs
        .iter()
        .map(|(t, m)| (t.as_str(), m.as_str()))
        .collect();

    let mut report = inspect_multi_arch(&source, symbol, &target_refs)
        .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    for target in &mut report.target_reports {
        target.raw_summary_lines = target
            .raw_summary_lines
            .iter()
            .map(|line| wrap_untrusted(line))
            .collect();
    }
    serde_json::to_value(report).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_upstream_doctor(args: &Value) -> Result<Value, RpcError> {
    let path = Path::new(opt_str(args, "path").unwrap_or("."));
    let report = run_doctor(path).map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(report).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_upstream_matrix(args: &Value) -> Result<Value, RpcError> {
    let path = Path::new(opt_str(args, "path").unwrap_or("."));
    let extra_args: Vec<String> = args
        .get("extra_args")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mut report =
        run_matrix(path, &extra_args).map_err(|err| RpcError::new(-32603, err.to_string()))?;
    for entry in &mut report.entries {
        entry.diagnostic_summary = entry
            .diagnostic_summary
            .iter()
            .map(|s| wrap_untrusted(s))
            .collect();
    }
    serde_json::to_value(report).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_upstream_delta(args: &Value) -> Result<Value, RpcError> {
    let from_raw = opt_str(args, "from")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'from'"))?;
    let to_raw = opt_str(args, "to")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'to'"))?;
    let from =
        RustVersion::from_str(from_raw).map_err(|err| RpcError::new(-32602, err.to_string()))?;
    let to = RustVersion::from_str(to_raw).map_err(|err| RpcError::new(-32602, err.to_string()))?;
    let edition = parse_opt_edition(args, Edition::E2024)?;
    let delta = watch_version_delta_for_edition(from, to, edition);
    serde_json::to_value(delta).map_err(|err| RpcError::new(-32603, err.to_string()))
}

fn op_upstream_draft(args: &Value) -> Result<Value, RpcError> {
    let kind = opt_str(args, "kind").unwrap_or("diagnostic");
    let title = opt_str(args, "title")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'title'"))?;
    let summary = opt_str(args, "summary")
        .ok_or_else(|| RpcError::new(-32602, "missing string parameter 'summary'"))?;
    let mcve = if let Some(src) = opt_str(args, "mcve") {
        src.to_owned()
    } else if let Some(path) = opt_str(args, "mcve_file") {
        fs::read_to_string(path).map_err(|err| RpcError::new(-32603, err.to_string()))?
    } else {
        return Err(RpcError::new(-32602, "provide 'mcve' or 'mcve_file'"));
    };
    let inbox_dir = Path::new(opt_str(args, "inbox_dir").unwrap_or(DEFAULT_INBOX_DIR));
    let original_lines = args
        .get("original_lines")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or_else(|| mcve.lines().count());
    let rustc_version = opt_str(args, "rustc_version").map(str::to_owned);
    let bisect_commit = opt_str(args, "bisect_commit").map(str::to_owned);

    let draft = package_upstream_draft(
        kind,
        title,
        summary,
        &mcve,
        original_lines,
        rustc_version,
        bisect_commit,
        inbox_dir,
    )
    .map_err(|err| RpcError::new(-32603, err.to_string()))?;
    serde_json::to_value(draft).map_err(|err| RpcError::new(-32603, err.to_string()))
}

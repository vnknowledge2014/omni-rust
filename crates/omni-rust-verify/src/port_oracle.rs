//! Differential port oracle integrating `rust-anything` selftests, REA-compatible
//! static branch & binary-symbol extraction, and JS/Python-vs-Rust JSON parity checks.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use omni_rust_core::receipt::canonicalize_json;
use omni_rust_ports::{CommandOutput, CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::find_llvm_tool;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::VerifyError;

const SELFTEST_TIMEOUT_MS: u64 = 600_000;
const PARITY_CASE_TIMEOUT_MS: u64 = 15_000;
const OBJDUMP_TIMEOUT_MS: u64 = 30_000;
const MAX_SYMBOL_SAMPLES: usize = 100;

/// Single planted-bug outcome reported by `rust-anything selftest --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelftestBugResultV1 {
    /// Stable planted-bug identifier (e.g., `"no-op"`, `"hard-coded-table"`).
    pub id: String,
    /// Human-readable description of the planted defect.
    pub description: String,
    /// Language harness where the bug was planted (e.g., `"python"`, `"ts"`).
    pub language: String,
    /// `true` if `rust-anything diff` or `gate` caught and rejected the planted bug.
    pub caught: bool,
    /// `true` if the upstream report marks this entry as a documented known gap.
    pub known_gap: bool,
    /// Optional reason or diagnostic message emitted by `rust-anything`.
    pub detail: Option<String>,
}

/// Parsed summary returned by [`run_rust_anything_selftest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelftestReportV1 {
    /// Optional `--lang` filter passed to `rust-anything selftest`.
    pub lang_filter: Option<String>,
    /// Resolved path to the `rust-anything` executable.
    pub tool_path: String,
    /// Reported `rust-anything --version` output, when available.
    pub tool_version: Option<String>,
    /// `true` when `rust-anything` exited cleanly with zero uncaught non-gap bugs.
    pub passed: bool,
    /// Count of planted bugs rejected by the oracle.
    pub caught_bugs: usize,
    /// Total count of non-gap planted bugs evaluated.
    pub total_bugs: usize,
    /// Count of documented known gaps reported by `rust-anything`.
    pub known_gaps: usize,
    /// Whether the reference valid port passed, if explicitly reported.
    pub valid_port_passed: Option<bool>,
    /// Per-bug outcomes extracted from JSON output.
    pub bugs: Vec<SelftestBugResultV1>,
    /// Elapsed wall-clock execution time in milliseconds.
    pub duration_ms: u64,
    /// Raw JSON document emitted by `rust-anything selftest --json`.
    pub raw_json: Value,
}

/// Runs the installed `rust-anything selftest --json` integrity oracle via direct
/// `argv` execution (no shell) and parses the planted-bug catch report.
///
/// # Errors
///
/// Returns [`VerifyError::ToolMissing`] if `rust-anything` is absent,
/// [`VerifyError::CommandFailed`] on timeout or empty failure, or
/// [`VerifyError::ParseOutput`] if stdout is not valid JSON.
pub fn run_rust_anything_selftest(lang: Option<&str>) -> Result<SelftestReportV1, VerifyError> {
    run_rust_anything_selftest_with_only(lang, None)
}

/// Variant of [`run_rust_anything_selftest`] accepting an optional `--only` bug ID list.
///
/// # Errors
///
/// Returns [`VerifyError::ToolMissing`] if `rust-anything` is absent,
/// [`VerifyError::CommandFailed`] on timeout or spawn failure, or
/// [`VerifyError::ParseOutput`] if stdout is not valid JSON.
pub fn run_rust_anything_selftest_with_only(
    lang: Option<&str>,
    only: Option<&[&str]>,
) -> Result<SelftestReportV1, VerifyError> {
    let tool_path = find_executable("rust-anything").ok_or_else(|| VerifyError::ToolMissing {
        tool: "rust-anything".to_owned(),
        hint: "Install rust-anything via cargo or place it in ~/.cargo/bin.".to_owned(),
    })?;

    let runner = OsProcessRunner::new();
    let tool_version = probe_version(&runner, &tool_path);

    let mut args = vec!["selftest".to_owned()];
    let lang_filter = lang
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(ref l) = lang_filter {
        args.push("--lang".to_owned());
        args.push(l.clone());
    }
    if let Some(ids) = only {
        for id in ids {
            let trimmed = id.trim();
            if !trimmed.is_empty() {
                args.push("--only".to_owned());
                args.push(trimmed.to_owned());
            }
        }
    }
    args.push("--json".to_owned());

    let mut spec = CommandSpec::new(tool_path.to_string_lossy().into_owned(), args);
    spec.timeout_ms = SELFTEST_TIMEOUT_MS;
    spec.max_output_bytes = 16 * 1024 * 1024;
    // Strip CARGO_TARGET_DIR so rust-anything uses its own cache rather than
    // creating stray relative `target/` directories inside a caller's crate root.
    spec.env_clear = true;
    spec.env_allowlist = std::env::vars_os()
        .filter_map(|(k, _)| {
            let name = k.into_string().ok()?;
            (name != "CARGO_TARGET_DIR").then_some(name)
        })
        .collect();

    let start = Instant::now();
    let out = runner.run(&spec)?;
    let duration_ms = elapsed_ms(start);

    if out.timed_out {
        return Err(VerifyError::CommandFailed {
            program: tool_path.display().to_string(),
            exit_code: None,
            timed_out: true,
            stderr: format!("timed out after {} ms", spec.timeout_ms),
        });
    }

    let stdout_str = out.stdout_lossy();
    let trimmed = stdout_str.trim();
    if trimmed.is_empty() {
        return Err(VerifyError::CommandFailed {
            program: tool_path.display().to_string(),
            exit_code: out.exit_code,
            timed_out: false,
            stderr: out.stderr_lossy().trim().to_owned(),
        });
    }

    let raw_json: Value =
        serde_json::from_str(trimmed).map_err(|err| VerifyError::ParseOutput {
            kind: "rust-anything selftest",
            message: err.to_string(),
        })?;

    Ok(parse_selftest_json(
        lang_filter,
        tool_path.display().to_string(),
        tool_version,
        out.success(),
        duration_ms,
        raw_json,
    ))
}

fn parse_selftest_json(
    lang_filter: Option<String>,
    tool_path: String,
    tool_version: Option<String>,
    exit_ok: bool,
    duration_ms: u64,
    raw_json: Value,
) -> SelftestReportV1 {
    let mut bugs = Vec::new();
    let mut valid_port_passed: Option<bool> = None;

    // Primary schema: `rust-anything/selftest@1` uses `rows: [{ language, id, bug, status, by, detail }]`.
    // Also support flat (`bugs`/`results`/`checks`/`cases`) and language-keyed variants.
    if let Some(items) = raw_json
        .get("rows")
        .or_else(|| raw_json.get("bugs"))
        .or_else(|| raw_json.get("results"))
        .or_else(|| raw_json.get("checks"))
        .or_else(|| raw_json.get("cases"))
        .and_then(Value::as_array)
    {
        for item in items {
            collect_selftest_item(
                item,
                lang_filter.as_deref().unwrap_or("unknown"),
                &mut bugs,
                &mut valid_port_passed,
            );
        }
    } else if let Some(langs) = raw_json
        .get("languages")
        .or_else(|| raw_json.get("reports"))
        .and_then(Value::as_array)
    {
        for entry in langs {
            let entry_lang = entry
                .get("lang")
                .or_else(|| entry.get("language"))
                .and_then(Value::as_str)
                .unwrap_or(lang_filter.as_deref().unwrap_or("unknown"));
            if let Some(vp) = entry
                .get("valid_port_passed")
                .or_else(|| entry.get("clean_passed"))
                .and_then(Value::as_bool)
            {
                valid_port_passed = Some(valid_port_passed.unwrap_or(true) && vp);
            }
            if let Some(items) = entry
                .get("bugs")
                .or_else(|| entry.get("results"))
                .or_else(|| entry.get("checks"))
                .or_else(|| entry.get("cases"))
                .and_then(Value::as_array)
            {
                for item in items {
                    collect_selftest_item(item, entry_lang, &mut bugs, &mut valid_port_passed);
                }
            }
        }
    } else if let Some(arr) = raw_json.as_array() {
        for item in arr {
            collect_selftest_item(
                item,
                lang_filter.as_deref().unwrap_or("unknown"),
                &mut bugs,
                &mut valid_port_passed,
            );
        }
    }

    if valid_port_passed.is_none() {
        valid_port_passed = raw_json
            .get("valid_port_passed")
            .or_else(|| raw_json.get("correct_port_passed"))
            .or_else(|| raw_json.get("clean_passed"))
            .and_then(Value::as_bool);
    }

    let summary = raw_json.get("summary");
    let parsed_caught = bugs.iter().filter(|b| !b.known_gap && b.caught).count();
    let parsed_total = bugs.iter().filter(|b| !b.known_gap).count();
    let parsed_gaps = bugs.iter().filter(|b| b.known_gap).count();

    let caught_bugs = summary
        .and_then(|s| s.get("caught").or_else(|| s.get("caught_bugs")))
        .or_else(|| {
            raw_json
                .get("caught")
                .or_else(|| raw_json.get("caught_bugs"))
        })
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(parsed_caught);

    let total_bugs = summary
        .and_then(|s| s.get("total").or_else(|| s.get("total_bugs")))
        .or_else(|| raw_json.get("total").or_else(|| raw_json.get("total_bugs")))
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(parsed_total);

    let known_gaps = summary
        .and_then(|s| s.get("known_gaps").or_else(|| s.get("gaps")))
        .or_else(|| raw_json.get("known_gaps").or_else(|| raw_json.get("gaps")))
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(parsed_gaps);

    let explicit_ok = raw_json
        .get("ok")
        .or_else(|| raw_json.get("passed"))
        .or_else(|| summary.and_then(|s| s.get("ok").or_else(|| s.get("passed"))))
        .and_then(Value::as_bool);

    let passed = explicit_ok.unwrap_or(exit_ok)
        && (total_bugs == 0 || caught_bugs == total_bugs)
        && valid_port_passed.unwrap_or(true);

    SelftestReportV1 {
        lang_filter,
        tool_path,
        tool_version,
        passed,
        caught_bugs,
        total_bugs,
        known_gaps,
        valid_port_passed,
        bugs,
        duration_ms,
        raw_json,
    }
}

fn collect_selftest_item(
    item: &Value,
    default_lang: &str,
    bugs: &mut Vec<SelftestBugResultV1>,
    valid_port_passed: &mut Option<bool>,
) {
    let id = item
        .get("id")
        .or_else(|| item.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned();
    let description = item
        .get("bug")
        .or_else(|| item.get("description"))
        .or_else(|| item.get("label"))
        .or_else(|| item.get("title"))
        .and_then(Value::as_str)
        .unwrap_or(&id)
        .to_owned();
    let language = item
        .get("lang")
        .or_else(|| item.get("language"))
        .and_then(Value::as_str)
        .unwrap_or(default_lang)
        .to_owned();
    let by_field = item.get("by").and_then(Value::as_str);
    let raw_detail = item
        .get("detail")
        .or_else(|| item.get("reason"))
        .or_else(|| item.get("message"))
        .or_else(|| item.get("note"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let detail = match (by_field, raw_detail) {
        (Some(by), Some(d)) if !by.is_empty() => Some(format!("[{by}] {d}")),
        (Some(by), None) if !by.is_empty() => Some(format!("[{by}]")),
        (_, d) => d.map(str::to_owned),
    };

    let outcome_str = item
        .get("outcome")
        .or_else(|| item.get("status"))
        .or_else(|| item.get("verdict"))
        .and_then(Value::as_str)
        .map(|s| s.to_ascii_lowercase());

    let is_known_gap = item
        .get("known_gap")
        .or_else(|| item.get("knownGap"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || outcome_str
            .as_deref()
            .is_some_and(|s| s.contains("gap") || s.contains("known"));

    if id == "good-port"
        || id.contains("valid")
        || id.contains("correct")
        || description.to_ascii_lowercase().contains("correct port")
    {
        let passed = item
            .get("passed")
            .or_else(|| item.get("ok"))
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                outcome_str
                    .as_deref()
                    .is_some_and(|s| s.contains("pass") || s.contains("ok"))
            });
        *valid_port_passed = Some(valid_port_passed.unwrap_or(true) && passed);
        return;
    }

    let caught = item
        .get("caught")
        .or_else(|| item.get("rejected"))
        .or_else(|| item.get("refused"))
        .or_else(|| item.get("ok"))
        .and_then(Value::as_bool)
        .unwrap_or_else(|| {
            outcome_str.as_deref().is_some_and(|s| {
                s.contains("caught") || s.contains("refused") || s.contains("pass")
            })
        });

    bugs.push(SelftestBugResultV1 {
        id,
        description,
        language,
        caught,
        known_gap: is_known_gap,
        detail,
    });
}

/// Control-flow branch kind extracted by [`extract_static_branches`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BranchKind {
    /// `if` branch condition.
    If,
    /// `else if` / `elif` chained condition.
    ElseIf,
    /// `match` expression.
    Match,
    /// `switch` statement.
    Switch,
    /// `catch` or `except` exception handler.
    Catch,
    /// `throw` or `raise` error exit.
    Throw,
    /// `return` exit point.
    Return,
}

/// One static branch point and suggested boundary test vectors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchPointV1 {
    /// 1-based line number in the source file.
    pub line: usize,
    /// 1-based column number where the branch keyword starts.
    pub col: usize,
    /// Classified control-flow construct.
    pub kind: BranchKind,
    /// Extracted condition or subject expression, if present.
    pub condition: Option<String>,
    /// Trimmed source line snippet.
    pub snippet: String,
    /// Concrete boundary inputs recommended for differential parity testing.
    pub boundary_suggestions: Vec<String>,
}

/// Optional symbol and call-count summary inspected via `llvm-objdump` on compiled binaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinarySymbolSummaryV1 {
    /// `true` if `llvm-objdump` was found via `omni_rust_up::find_llvm_tool`.
    pub objdump_available: bool,
    /// Resolved path to `llvm-objdump`, when present.
    pub objdump_path: Option<String>,
    /// Number of text/exported symbols discovered.
    pub exported_symbol_count: usize,
    /// Sample exported symbol names (capped at 100).
    pub exported_symbols: Vec<String>,
    /// Number of `call`/`callq`/`bl` instructions observed in disassembly.
    pub call_instruction_count: usize,
    /// Optional note explaining skipped or failed inspection.
    pub note: Option<String>,
}

/// REA-compatible static branch map and optional binary-symbol report for a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchMapV1 {
    /// Inspected file path.
    pub path: String,
    /// Detected language (`"python"`, `"javascript"`, `"typescript"`, `"rust"`, `"c"`, `"binary"`).
    pub language: String,
    /// Total lines scanned (0 for binaries).
    pub line_count: usize,
    /// Extracted branch points in source order.
    pub branches: Vec<BranchPointV1>,
    /// Deduplicated boundary suggestions collected across all branches.
    pub unique_boundary_suggestions: Vec<String>,
    /// Optional `llvm-objdump` inspection for compiled binaries.
    pub binary_summary: Option<BinarySymbolSummaryV1>,
}

/// Inspects a source file (JS/TS/Python/Rust/C) for control-flow branches and boundary
/// test suggestions, or a compiled binary via `llvm-objdump` when resolved by
/// [`omni_rust_up::resolver::find_llvm_tool`].
///
/// # Errors
///
/// Returns [`VerifyError::InvalidInput`] if `path` is not a regular file, or
/// [`VerifyError::Io`] if reading the file fails.
pub fn extract_static_branches(path: &Path) -> Result<BranchMapV1, VerifyError> {
    if !path.is_file() {
        return Err(VerifyError::InvalidInput(format!(
            "target path '{}' does not exist or is not a file",
            path.display()
        )));
    }

    let bytes = fs::read(path).map_err(|err| VerifyError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })?;

    if is_compiled_binary(&bytes, path) {
        let binary_summary = inspect_binary_with_objdump(path);
        return Ok(BranchMapV1 {
            path: path.display().to_string(),
            language: "binary".to_owned(),
            line_count: 0,
            branches: Vec::new(),
            unique_boundary_suggestions: Vec::new(),
            binary_summary: Some(binary_summary),
        });
    }

    let text = String::from_utf8_lossy(&bytes);
    let language = detect_source_language(path);
    let is_python = language == "python";
    let mut branches = Vec::new();
    let mut unique_suggestions = Vec::new();

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let code = strip_line_comment(raw_line, is_python);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        let leading_ws = code.len().saturating_sub(code.trim_start().len());
        if let Some((kind, condition)) = classify_branch_line(trimmed, is_python) {
            let suggestions = suggest_boundaries(kind, condition.as_deref());
            for s in &suggestions {
                if !unique_suggestions.contains(s) {
                    unique_suggestions.push(s.clone());
                }
            }
            branches.push(BranchPointV1 {
                line: line_no,
                col: leading_ws + 1,
                kind,
                condition,
                snippet: trimmed.to_owned(),
                boundary_suggestions: suggestions,
            });
        }
    }

    Ok(BranchMapV1 {
        path: path.display().to_string(),
        language: language.to_owned(),
        line_count: text.lines().count(),
        branches,
        unique_boundary_suggestions: unique_suggestions,
        binary_summary: None,
    })
}

fn detect_source_language(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("py" | "pyi") => "python",
        Some("ts" | "tsx" | "mts" | "cts") => "typescript",
        Some("js" | "jsx" | "mjs" | "cjs") => "javascript",
        Some("rs") => "rust",
        Some("c" | "h" | "cc" | "cpp" | "cxx" | "hpp") => "c",
        _ => "text",
    }
}

fn is_compiled_binary(bytes: &[u8], path: &Path) -> bool {
    if bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(b"MZ")
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xce])
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xcf])
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xce, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
    {
        return true;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    matches!(
        ext.as_deref(),
        Some("exe" | "dylib" | "so" | "a" | "o" | "dll")
    ) || bytes.iter().take(512).any(|&b| b == 0)
}

fn strip_line_comment(line: &str, is_python: bool) -> &str {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if b == b'\\' && (in_single || in_double) {
            escaped = true;
            i += 1;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
            i += 1;
            continue;
        }
        if b == b'"' && !in_single {
            in_double = !in_double;
            i += 1;
            continue;
        }
        if !in_single && !in_double {
            if is_python && b == b'#' {
                return &line[..i];
            }
            if !is_python && b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                return &line[..i];
            }
        }
        i += 1;
    }
    line
}

fn classify_branch_line(trimmed: &str, is_python: bool) -> Option<(BranchKind, Option<String>)> {
    if let Some(rest) = strip_keyword(trimmed, "else if")
        .or_else(|| trimmed.strip_prefix("} else if").map(str::trim_start))
    {
        return Some((BranchKind::ElseIf, extract_condition(rest)));
    }
    if is_python && let Some(rest) = strip_keyword(trimmed, "elif") {
        return Some((BranchKind::ElseIf, extract_condition(rest)));
    }
    if let Some(rest) = strip_keyword(trimmed, "if") {
        return Some((BranchKind::If, extract_condition(rest)));
    }
    if let Some(rest) = strip_keyword(trimmed, "match") {
        return Some((BranchKind::Match, extract_condition(rest)));
    }
    if let Some(rest) = strip_keyword(trimmed, "switch") {
        return Some((BranchKind::Switch, extract_condition(rest)));
    }
    if let Some(rest) = strip_keyword(trimmed, "catch")
        .or_else(|| trimmed.strip_prefix("} catch").map(str::trim_start))
    {
        return Some((BranchKind::Catch, extract_condition(rest)));
    }
    if is_python && let Some(rest) = strip_keyword(trimmed, "except") {
        return Some((BranchKind::Catch, extract_condition(rest)));
    }
    if let Some(rest) = strip_keyword(trimmed, "throw") {
        return Some((BranchKind::Throw, extract_condition(rest)));
    }
    if is_python && let Some(rest) = strip_keyword(trimmed, "raise") {
        return Some((BranchKind::Throw, extract_condition(rest)));
    }
    if let Some(rest) = strip_keyword(trimmed, "return") {
        return Some((BranchKind::Return, extract_condition(rest)));
    }
    None
}

fn strip_keyword<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(kw)?;
    match rest.chars().next() {
        None => Some(""),
        Some(c) if c.is_whitespace() || matches!(c, '(' | '{' | ':' | ';') => Some(rest),
        Some(_) => None,
    }
}

fn extract_condition(rest: &str) -> Option<String> {
    let cleaned = rest
        .trim()
        .trim_end_matches('{')
        .trim_end_matches(':')
        .trim_end_matches(';')
        .trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_owned())
    }
}

fn suggest_boundaries(kind: BranchKind, condition: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    match kind {
        BranchKind::Catch | BranchKind::Throw => {
            out.push("error/exception path".to_owned());
        }
        BranchKind::Match | BranchKind::Switch => {
            out.push("each explicit case arm".to_owned());
            out.push("default/wildcard fallback".to_owned());
        }
        BranchKind::Return => {
            if let Some(cond) = condition
                && (cond.contains("None") || cond.contains("null") || cond.contains("undefined"))
            {
                out.push("null/None return value".to_owned());
            }
        }
        BranchKind::If | BranchKind::ElseIf => {
            if let Some(cond) = condition {
                if cond.contains("<=")
                    || cond.contains(">=")
                    || cond.contains('<')
                    || cond.contains('>')
                {
                    out.push("threshold - 1, threshold, threshold + 1".to_owned());
                    if let Some(num) = extract_first_number(cond) {
                        out.push(format!("around numeric literal {num}"));
                    }
                    out.push("zero and negative boundary (0, -1)".to_owned());
                }
                if cond.contains("==")
                    || cond.contains("!=")
                    || cond.contains("is None")
                    || cond.contains("null")
                    || cond.contains("undefined")
                {
                    out.push("equal vs unequal / null-None sentinel".to_owned());
                }
                if cond.contains("len(") || cond.contains(".len()") || cond.contains(".length") {
                    out.push("empty (len=0), singleton (len=1), multi-item".to_owned());
                }
                if cond.contains("&&")
                    || cond.contains("||")
                    || cond.contains(" and ")
                    || cond.contains(" or ")
                {
                    out.push("short-circuit compound predicate combinations".to_owned());
                }
            }
        }
    }
    out
}

fn extract_first_number(expr: &str) -> Option<String> {
    let bytes = expr.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let is_neg_num = bytes[i] == b'-'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric());
        let start = if is_neg_num || bytes[i].is_ascii_digit() {
            i
        } else {
            i += 1;
            continue;
        };
        let mut end = start + 1;
        while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
            end += 1;
        }
        return Some(expr[start..end].to_owned());
    }
    None
}

fn inspect_binary_with_objdump(path: &Path) -> BinarySymbolSummaryV1 {
    let Some(objdump) = find_llvm_tool("llvm-objdump") else {
        return BinarySymbolSummaryV1 {
            objdump_available: false,
            objdump_path: None,
            exported_symbol_count: 0,
            exported_symbols: Vec::new(),
            call_instruction_count: 0,
            note: Some("llvm-objdump not found via omni_rust_up::find_llvm_tool".to_owned()),
        };
    };

    let runner = OsProcessRunner::new();
    let target = path.to_string_lossy().into_owned();

    let mut sym_spec = CommandSpec::new(objdump.to_string_lossy().into_owned(), ["-t", &target]);
    sym_spec.timeout_ms = OBJDUMP_TIMEOUT_MS;
    sym_spec.max_output_bytes = 8 * 1024 * 1024;
    let sym_out = runner.run(&sym_spec);

    let mut symbols = Vec::new();
    let mut total_symbols = 0usize;
    let mut note = None;

    match sym_out {
        Ok(out) if out.success() => {
            for line in out.stdout_lossy().lines() {
                if let Some(sym) = parse_objdump_symbol_line(line) {
                    total_symbols += 1;
                    if symbols.len() < MAX_SYMBOL_SAMPLES {
                        symbols.push(sym);
                    }
                }
            }
        }
        Ok(out) => {
            note = Some(format!(
                "llvm-objdump -t exited {:?}: {}",
                out.exit_code,
                out.stderr_lossy().trim()
            ));
        }
        Err(err) => {
            note = Some(format!("llvm-objdump -t error: {err}"));
        }
    }

    let mut dis_spec = CommandSpec::new(objdump.to_string_lossy().into_owned(), ["-d", &target]);
    dis_spec.timeout_ms = OBJDUMP_TIMEOUT_MS;
    dis_spec.max_output_bytes = 16 * 1024 * 1024;
    let call_count = match runner.run(&dis_spec) {
        Ok(out) if out.success() => out
            .stdout_lossy()
            .lines()
            .filter(|line| is_call_instruction_line(line))
            .count(),
        _ => 0,
    };

    BinarySymbolSummaryV1 {
        objdump_available: true,
        objdump_path: Some(objdump.display().to_string()),
        exported_symbol_count: total_symbols,
        exported_symbols: symbols,
        call_instruction_count: call_count,
        note,
    }
}

fn parse_objdump_symbol_line(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("SYMBOL TABLE")
        || trimmed.contains(":\tfile format")
    {
        return None;
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() < 4 {
        return None;
    }
    // Only count defined global/text symbols rather than debug/file entries.
    if !tokens[0].bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    if tokens
        .iter()
        .any(|&t| t == "g" || t == "F" || t == "__text" || t == ".text")
    {
        let name = tokens.last()?;
        if !name.is_empty() && *name != "*UND*" {
            return Some((*name).to_owned());
        }
    }
    None
}

fn is_call_instruction_line(line: &str) -> bool {
    let mut fields = line.split('\t');
    let Some(first) = fields.next() else {
        return false;
    };
    if !first.contains(':') {
        return false;
    }
    for field in fields {
        let trimmed = field.trim();
        if trimmed.is_empty() {
            continue;
        }
        let is_hex_bytes = trimmed
            .split_whitespace()
            .all(|tok| matches!(tok.len(), 2 | 8) && tok.bytes().all(|b| b.is_ascii_hexdigit()));
        if is_hex_bytes {
            continue;
        }
        let op = trimmed.split_whitespace().next().unwrap_or("");
        return matches!(op, "call" | "callq" | "bl" | "blr");
    }
    false
}

/// Per-vector result emitted by [`run_js_or_python_parity_check`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DifferentialCaseResultV1 {
    /// Zero-based index of the input vector.
    pub case_index: usize,
    /// Input JSON payload sent over `stdin` to both implementations.
    pub input: Value,
    /// Exit code of the reference script process.
    pub ref_exit_code: Option<i32>,
    /// Exit code of the compiled Rust port binary.
    pub rust_exit_code: Option<i32>,
    /// Canonicalized JSON or trimmed stdout emitted by the reference implementation.
    pub ref_output: String,
    /// Canonicalized JSON or trimmed stdout emitted by the Rust port binary.
    pub rust_output: String,
    /// `true` when exit status, timeout state, and output matched exactly.
    pub matched: bool,
    /// Human-readable mismatch explanation when `matched == false`.
    pub mismatch_reason: Option<String>,
}

/// Aggregated differential parity report comparing a JS/Python reference script
/// against a compiled Rust binary across identical JSON input vectors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferentialParityReportV1 {
    /// Normalized reference language (`"python"` or `"javascript"`).
    pub script_lang: String,
    /// Resolved path of the reference runtime (`python3` or `node`).
    pub reference_runtime: String,
    /// Path to the compiled Rust port binary.
    pub rust_bin_path: String,
    /// Total number of test vectors executed.
    pub total_cases: usize,
    /// Count of vectors whose outputs matched canonically/byte-for-byte.
    pub matched: usize,
    /// Count of vectors that diverged.
    pub mismatched: usize,
    /// Fraction of matched vectors (`matched / total_cases`, or `0.0` if empty).
    pub parity_ratio: f64,
    /// `true` when `total_cases > 0 && mismatched == 0`.
    pub passed: bool,
    /// Exact first diverging test vector, if any.
    pub first_counterexample: Option<DifferentialCaseResultV1>,
    /// Full ordered per-vector outcomes.
    pub cases: Vec<DifferentialCaseResultV1>,
    /// Total elapsed runtime in milliseconds.
    pub duration_ms: u64,
}

/// Executes `reference_src` (via `python3` or `node`) and `rust_bin_path` on every
/// vector in `inputs_json` (piped over `stdin`), comparing outputs JSON-canonically
/// (falling back to exact byte-trimmed UTF-8 equality for non-JSON output).
///
/// # Errors
///
/// Returns [`VerifyError::InvalidInput`] for unsupported languages, empty inputs, or
/// missing `rust_bin_path`; [`VerifyError::ToolMissing`] if `python3`/`node` is absent;
/// or [`VerifyError::Io`] / [`VerifyError::Port`] if staging temp scripts or spawning fails.
pub fn run_js_or_python_parity_check(
    script_lang: &str,
    reference_src: &str,
    rust_bin_path: &Path,
    inputs_json: &[Value],
) -> Result<DifferentialParityReportV1, VerifyError> {
    if inputs_json.is_empty() {
        return Err(VerifyError::InvalidInput(
            "inputs_json must contain at least one test vector".to_owned(),
        ));
    }
    if !rust_bin_path.is_file() {
        return Err(VerifyError::InvalidInput(format!(
            "Rust port binary '{}' does not exist or is not a file",
            rust_bin_path.display()
        )));
    }

    let (norm_lang, runtime_name, file_ext) = match script_lang.trim().to_ascii_lowercase().as_str()
    {
        "python" | "py" => ("python", "python3", "py"),
        "js" | "javascript" | "node" => ("javascript", "node", "mjs"),
        other => {
            return Err(VerifyError::InvalidInput(format!(
                "unsupported script_lang '{other}': expected 'python' or 'javascript'/'js'/'node'"
            )));
        }
    };

    let runtime_path = find_executable(runtime_name).ok_or_else(|| VerifyError::ToolMissing {
        tool: runtime_name.to_owned(),
        hint: format!("Install {runtime_name} and ensure it is available on PATH."),
    })?;

    let tmp_dir = tempfile::tempdir().map_err(|err| VerifyError::Io {
        path: "tempdir".to_owned(),
        message: err.to_string(),
    })?;
    let script_path = tmp_dir.path().join(format!("reference.{file_ext}"));
    fs::write(&script_path, reference_src).map_err(|err| VerifyError::Io {
        path: script_path.display().to_string(),
        message: err.to_string(),
    })?;

    let runner = OsProcessRunner::new();
    let start = Instant::now();
    let mut cases = Vec::with_capacity(inputs_json.len());
    let mut matched = 0usize;
    let mut mismatched = 0usize;
    let mut first_counterexample = None;

    for (idx, input) in inputs_json.iter().enumerate() {
        let payload = serde_json::to_vec(input)?;

        let mut ref_spec = CommandSpec::new(
            runtime_path.to_string_lossy().into_owned(),
            [script_path.to_string_lossy().into_owned()],
        );
        ref_spec.stdin = Some(payload.clone());
        ref_spec.timeout_ms = PARITY_CASE_TIMEOUT_MS;

        let mut rust_spec = CommandSpec::new(
            rust_bin_path.to_string_lossy().into_owned(),
            std::iter::empty::<&str>(),
        );
        rust_spec.stdin = Some(payload);
        rust_spec.timeout_ms = PARITY_CASE_TIMEOUT_MS;

        let ref_out = runner.run(&ref_spec)?;
        let rust_out = runner.run(&rust_spec)?;

        let result = compare_case(idx, input.clone(), &ref_out, &rust_out);
        if result.matched {
            matched += 1;
        } else {
            mismatched += 1;
            if first_counterexample.is_none() {
                first_counterexample = Some(result.clone());
            }
        }
        cases.push(result);
    }

    let total_cases = cases.len();
    let parity_ratio = if total_cases == 0 {
        0.0
    } else {
        (matched as f64) / (total_cases as f64)
    };

    Ok(DifferentialParityReportV1 {
        script_lang: norm_lang.to_owned(),
        reference_runtime: runtime_path.display().to_string(),
        rust_bin_path: rust_bin_path.display().to_string(),
        total_cases,
        matched,
        mismatched,
        parity_ratio,
        passed: total_cases > 0 && mismatched == 0,
        first_counterexample,
        cases,
        duration_ms: elapsed_ms(start),
    })
}

fn compare_case(
    case_index: usize,
    input: Value,
    ref_out: &CommandOutput,
    rust_out: &CommandOutput,
) -> DifferentialCaseResultV1 {
    let ref_norm = normalize_output(&ref_out.stdout_lossy());
    let rust_norm = normalize_output(&rust_out.stdout_lossy());

    let mismatch_reason = if ref_out.timed_out || rust_out.timed_out {
        Some(format!(
            "timeout mismatch (ref_timed_out={}, rust_timed_out={})",
            ref_out.timed_out, rust_out.timed_out
        ))
    } else if ref_out.exit_code != rust_out.exit_code {
        Some(format!(
            "exit code mismatch (ref={:?}, rust={:?})",
            ref_out.exit_code, rust_out.exit_code
        ))
    } else if ref_norm != rust_norm {
        Some(format!(
            "output mismatch (ref='{ref_norm}', rust='{rust_norm}')"
        ))
    } else {
        None
    };

    DifferentialCaseResultV1 {
        case_index,
        input,
        ref_exit_code: ref_out.exit_code,
        rust_exit_code: rust_out.exit_code,
        ref_output: ref_norm,
        rust_output: rust_norm,
        matched: mismatch_reason.is_none(),
        mismatch_reason,
    }
}

fn normalize_output(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(val) = serde_json::from_str::<Value>(trimmed)
        && let Ok(canon) = canonicalize_json(&val)
    {
        return canon;
    }
    trimmed.to_owned()
}

fn find_executable(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&exe);
            if is_exec_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let candidate = PathBuf::from(home).join(".cargo").join("bin").join(&exe);
        if is_exec_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_exec_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_exec_file(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
}

fn probe_version(runner: &OsProcessRunner, path: &Path) -> Option<String> {
    let mut spec = CommandSpec::new(path.to_string_lossy().into_owned(), ["--version"]);
    spec.timeout_ms = 5_000;
    let out = runner.run(&spec).ok()?;
    if !out.success() {
        return None;
    }
    out.stdout_lossy()
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_owned)
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_python_branches_and_boundaries() {
        let dir = tempfile::tempdir().unwrap();
        let py_file = dir.path().join("pricing.py");
        fs::write(
            &py_file,
            "def price(amount, items):\n    # if commented out\n    if amount <= 0:\n        raise ValueError('bad')\n    elif len(items) == 0 and amount > 10:\n        return 0\n    try:\n        return amount // len(items)\n    except ZeroDivisionError:\n        return 0\n",
        )
        .unwrap();

        let map = extract_static_branches(&py_file).unwrap();
        assert_eq!(map.language, "python");
        assert!(map.binary_summary.is_none());
        let kinds: Vec<BranchKind> = map.branches.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            vec![
                BranchKind::If,
                BranchKind::Throw,
                BranchKind::ElseIf,
                BranchKind::Return,
                BranchKind::Return,
                BranchKind::Catch,
                BranchKind::Return,
            ]
        );
        assert!(
            map.unique_boundary_suggestions
                .iter()
                .any(|s| s.contains("threshold"))
        );
        assert!(
            map.unique_boundary_suggestions
                .iter()
                .any(|s| s.contains("empty (len=0)"))
        );
    }

    #[test]
    fn extracts_rust_match_and_js_switch_branches() {
        let dir = tempfile::tempdir().unwrap();
        let rs_file = dir.path().join("logic.rs");
        fs::write(
            &rs_file,
            "fn f(x: i32) -> i32 {\n    match x {\n        0 => 1,\n        _ => x,\n    }\n}\n",
        )
        .unwrap();
        let rs_map = extract_static_branches(&rs_file).unwrap();
        assert_eq!(rs_map.language, "rust");
        assert_eq!(rs_map.branches.len(), 1);
        assert_eq!(rs_map.branches[0].kind, BranchKind::Match);

        let js_file = dir.path().join("logic.js");
        fs::write(
            &js_file,
            "function g(x) {\n  switch (x) {\n    default: return x;\n  }\n}\n",
        )
        .unwrap();
        let js_map = extract_static_branches(&js_file).unwrap();
        assert_eq!(js_map.language, "javascript");
        assert_eq!(js_map.branches.len(), 1);
        assert_eq!(js_map.branches[0].kind, BranchKind::Switch);
    }

    #[test]
    fn parses_selftest_json_variants() {
        let sample = serde_json::json!({
            "ok": true,
            "languages": [
                {
                    "lang": "python",
                    "valid_port_passed": true,
                    "bugs": [
                        { "id": "no-op", "caught": true },
                        { "id": "hard-coded-table", "outcome": "caught" },
                        { "id": "doc-gap", "known_gap": true, "caught": false }
                    ]
                }
            ]
        });
        let report = parse_selftest_json(
            Some("python".to_owned()),
            "/usr/bin/rust-anything".to_owned(),
            Some("5.1.1".to_owned()),
            true,
            120,
            sample,
        );
        assert!(report.passed);
        assert_eq!(report.caught_bugs, 2);
        assert_eq!(report.total_bugs, 2);
        assert_eq!(report.known_gaps, 1);
        assert_eq!(report.valid_port_passed, Some(true));

        let v1_rows = serde_json::json!({
            "schema": "rust-anything/selftest@1",
            "passed": true,
            "strict": false,
            "rows": [
                { "language": "Python", "id": "no-op-port", "bug": "no-op", "status": "caught", "by": "diff", "detail": "74 of 76" },
                { "language": "Python", "id": "hard-coded-table", "bug": "table", "status": "caught", "by": "gate: literals", "detail": "35 vals" },
                { "language": "Python", "id": "prints-extra-output", "bug": "extra", "status": "known-gap", "by": "nothing", "detail": "stdout" },
                { "language": "Python", "id": "good-port", "bug": "correct port (must pass)", "status": "passed", "by": "gate passed", "detail": "" }
            ],
            "not_run": []
        });
        let r2 = parse_selftest_json(
            Some("python".to_owned()),
            "/usr/bin/rust-anything".to_owned(),
            Some("5.1.1".to_owned()),
            true,
            50,
            v1_rows,
        );
        assert!(r2.passed);
        assert_eq!(r2.caught_bugs, 2);
        assert_eq!(r2.total_bugs, 2);
        assert_eq!(r2.known_gaps, 1);
        assert_eq!(r2.valid_port_passed, Some(true));
        assert_eq!(r2.bugs[0].detail.as_deref(), Some("[diff] 74 of 76"));
    }

    #[test]
    fn detects_output_mismatch_in_compare_case() {
        let ok = CommandOutput {
            exit_code: Some(0),
            stdout: b"{\"b\":2,\"a\":1}\n".to_vec(),
            stderr: Vec::new(),
            stdout_truncated: false,
            stderr_truncated: false,
            timed_out: false,
            duration_ms: 1,
        };
        let reordered = CommandOutput {
            stdout: b"{\"a\": 1, \"b\": 2}".to_vec(),
            ..ok.clone()
        };
        let matched = compare_case(0, Value::Null, &ok, &reordered);
        assert!(matched.matched);

        let mutated = CommandOutput {
            stdout: b"{\"a\": 1, \"b\": 3}".to_vec(),
            ..ok.clone()
        };
        let mismatched = compare_case(1, Value::Null, &ok, &mutated);
        assert!(!mismatched.matched);
        assert!(mismatched.mismatch_reason.is_some());
    }

    #[test]
    fn recognizes_objdump_call_instructions_across_formats() {
        assert!(is_call_instruction_line(
            "100000388:\te8 00 00 00 00\tcallq\t0x100000400 <_foo>"
        ));
        assert!(is_call_instruction_line(
            "      1c: e8 00 00 00 00               \tcallq\t0x21 <__RNv_foo>"
        ));
        assert!(is_call_instruction_line(
            "  401000:\te8 1b 00 00 00       \tcall   401020"
        ));
        assert!(is_call_instruction_line(
            "10000120:\t94000010\tbl\t0x10000160"
        ));
        assert!(!is_call_instruction_line("100000388:\t55\tpushq\t%rbp"));
    }
}

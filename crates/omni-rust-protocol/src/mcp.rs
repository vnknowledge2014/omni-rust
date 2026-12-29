//! Compact static Model Context Protocol (MCP) JSON-RPC 2.0 server over NDJSON stdio.
//!
//! Exposes exactly 6 composite tools to minimize agent context overhead:
//! `omni_rust_toolchain`, `omni_rust_architect`, `omni_rust_compiler`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`.

use std::fs;
use std::path::Path;
use std::str::FromStr;

use omni_rust_architect::linter::{lint_workspace, summarize_findings};
use omni_rust_architect::playbooks::lookup_playbook;
use omni_rust_architect::router::evaluate;
use omni_rust_borrow::{
    extract_borrow_loan_graphs, parse_rustc_json_diagnostics, parse_textual_mir, rank_repairs,
};
use omni_rust_compiler::cal::{check_workspace, inspect_mir_file};
use omni_rust_compiler::impact::plan_impact;
use omni_rust_compiler::layout::inspect_type_layouts;
use omni_rust_compiler::lsp_daemon::LspSession;
use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::schema::{
    ConstraintVector8, Edition, ExecutionMode, ExtensionAxis, Hotness, LifecycleComplexity,
    OwnershipGraph, RepetitionCost, RustVersion, SharingPattern, TrustBoundary,
    VerificationReceiptV1, VerificationTier,
};
use omni_rust_dst::{WalFaultFlags, run_dst_suite, run_wal_scenario};
use omni_rust_silicon::mca::inspect_multi_arch;
use omni_rust_up::doctor::run_doctor;
use omni_rust_up::resolver::resolve_for_workspace;
use omni_rust_up::upstream::{AI_POLICY_REFERENCE, AUTO_SUBMIT_FORBIDDEN, package_upstream_draft};
use omni_rust_up::watchdog::{run_matrix, watch_version_delta_for_edition};
use omni_rust_verify::ladder::run_verification_ladder;
use omni_rust_verify::port_oracle::{
    extract_static_branches, run_rust_anything_selftest_with_only,
};
use omni_rust_verify::receipt_builder::verify_receipt_offline;
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader};

use crate::{BoundedLine, MAX_LINE_BYTES, ProtocolError, read_bounded_line, wrap_untrusted};

/// MCP protocol revision advertised during `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

const DEFAULT_INBOX_DIR: &str = ".omni-rust/upstream-inbox";

/// Returns the static `tools/list` JSON result payload containing exactly 6 composite tools.
#[must_use]
pub fn mcp_tool_definitions() -> Value {
    json!({
        "tools": [
            {
                "name": "omni_rust_toolchain",
                "description": "Rustup doctor, MSRV resolver, compat matrix, and version delta.",
                "inputSchema": {
                    "type": "object",
                    "required": ["op"],
                    "properties": {
                        "op": { "type": "string", "enum": ["doctor", "resolve", "matrix", "delta"] },
                        "path": { "type": "string" },
                        "msrv": { "type": "string" },
                        "from": { "type": "string" },
                        "to": { "type": "string" },
                        "edition": { "type": "string" }
                    }
                }
            },
            {
                "name": "omni_rust_architect",
                "description": "8-axis ADR router, OR001-OR010 AST linter, and playbooks.",
                "inputSchema": {
                    "type": "object",
                    "required": ["op"],
                    "properties": {
                        "op": { "type": "string", "enum": ["eval", "lint", "playbook"] },
                        "path": { "type": "string" },
                        "preset": { "type": "string" },
                        "topic": { "type": "string" },
                        "msrv": { "type": "string" },
                        "edition": { "type": "string" }
                    }
                }
            },
            {
                "name": "omni_rust_compiler",
                "description": "CAL check, borrow graphs, LSP holes, MIR, layout, and impact.",
                "inputSchema": {
                    "type": "object",
                    "required": ["op"],
                    "properties": {
                        "op": { "type": "string", "enum": ["check", "borrow", "hole", "mir", "layout", "impact"] },
                        "path": { "type": "string" },
                        "file": { "type": "string" },
                        "line": { "type": "integer" },
                        "col": { "type": "integer" },
                        "source": { "type": "string" },
                        "types": { "type": "array", "items": { "type": "string" } },
                        "files": { "type": "array", "items": { "type": "string" } }
                    }
                }
            },
            {
                "name": "omni_rust_verify",
                "description": "L0-L3 ladder, DST suite, port oracle, and VC receipt verify.",
                "inputSchema": {
                    "type": "object",
                    "required": ["op"],
                    "properties": {
                        "op": { "type": "string", "enum": ["ladder", "dst", "port_selftest", "port_branches", "receipt_verify"] },
                        "path": { "type": "string" },
                        "tier": { "type": "string", "enum": ["L0", "L1", "L2", "L3"] },
                        "skip_cargo_check": { "type": "boolean" },
                        "seeds": { "type": "integer" },
                        "buggy": { "type": "boolean" },
                        "receipt_path": { "type": "string" },
                        "pubkey_path": { "type": "string" }
                    }
                }
            },
            {
                "name": "omni_rust_silicon",
                "description": "Host SIMD profile and multi-arch llvm-mca modeling.",
                "inputSchema": {
                    "type": "object",
                    "required": ["op"],
                    "properties": {
                        "op": { "type": "string", "enum": ["inspect", "mca"] },
                        "source": { "type": "string" },
                        "symbol": { "type": "string" },
                        "targets": { "type": "array", "items": { "type": "object" } }
                    }
                }
            },
            {
                "name": "omni_rust_upstream",
                "description": "Local-only Upstream Inbox draft packager; submit is always denied.",
                "inputSchema": {
                    "type": "object",
                    "required": ["op"],
                    "properties": {
                        "op": { "type": "string", "enum": ["draft", "submit"] },
                        "kind": { "type": "string" },
                        "title": { "type": "string" },
                        "summary": { "type": "string" },
                        "mcve": { "type": "string" },
                        "inbox_dir": { "type": "string" }
                    }
                }
            }
        ]
    })
}

/// Measures the exact serialized `tools/list` byte footprint and `bytes / 4` token estimate.
#[must_use]
pub fn mcp_tools_list_footprint() -> (usize, usize) {
    let payload = mcp_tool_definitions();
    let bytes = serde_json::to_string(&payload).map_or(0, |s| s.len());
    (bytes, bytes / 4)
}

/// Processes a single MCP NDJSON-RPC 2.0 request line.
///
/// Returns `None` for valid notifications such as `notifications/initialized`.
#[must_use]
pub fn handle_mcp_line(raw_line: &str) -> Option<String> {
    if raw_line.len() > MAX_LINE_BYTES {
        let resp = json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": {
                "code": -32600,
                "message": format!("request line exceeds {MAX_LINE_BYTES} bytes"),
            }
        });
        return serde_json::to_string(&resp).ok();
    }

    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let parsed: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(err) => {
            let resp = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {
                    "code": -32700,
                    "message": format!("parse error: {err}"),
                }
            });
            return serde_json::to_string(&resp).ok();
        }
    };

    dispatch_mcp_value(&parsed).and_then(|v| serde_json::to_string(&v).ok())
}

/// Dispatches a parsed MCP JSON-RPC 2.0 message.
///
/// Returns `None` for notifications that carry no response (including `notifications/initialized`).
#[must_use]
pub fn dispatch_mcp_value(req: &Value) -> Option<Value> {
    let Some(obj) = req.as_object() else {
        return Some(mcp_error(
            Value::Null,
            -32600,
            "invalid request: expected object",
        ));
    };

    let has_id = obj.contains_key("id");
    let id = obj.get("id").cloned().unwrap_or(Value::Null);

    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(mcp_error(
            id,
            -32600,
            "invalid request: jsonrpc must be '2.0'",
        ));
    }

    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(mcp_error(
            id,
            -32600,
            "invalid request: missing string 'method'",
        ));
    };

    if method == "notifications/initialized" || method.starts_with("notifications/") {
        return None;
    }

    let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {
                "tools": {
                    "listChanged": false
                }
            },
            "serverInfo": {
                "name": "omni-rust",
                "version": env!("CARGO_PKG_VERSION"),
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(mcp_tool_definitions()),
        "tools/call" => Ok(handle_tool_call(&params)),
        other => Err((-32601, format!("method not found: {other}"))),
    };

    if !has_id {
        return None;
    }

    Some(match result {
        Ok(res) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": res,
        }),
        Err((code, msg)) => mcp_error(id, code, &msg),
    })
}

/// Runs the compact static MCP JSON-RPC 2.0 server over `stdin`/`stdout` (NDJSON).
///
/// # Errors
///
/// Returns [`ProtocolError::Io`] on unrecoverable stream I/O failure.
pub async fn serve_mcp_stdio() -> Result<(), ProtocolError> {
    let mut reader = BufReader::new(tokio::io::stdin());
    let mut writer = tokio::io::stdout();

    loop {
        let line = match read_bounded_line(&mut reader, MAX_LINE_BYTES).await {
            Ok(BoundedLine::Eof) => break,
            Ok(BoundedLine::Line(l)) => l,
            Ok(BoundedLine::TooLarge) => {
                let err = mcp_error(
                    Value::Null,
                    -32600,
                    &format!("request line exceeds {MAX_LINE_BYTES} bytes"),
                );
                if let Ok(encoded) = serde_json::to_string(&err) {
                    write_line(&mut writer, &encoded).await?;
                }
                continue;
            }
            Ok(BoundedLine::InvalidUtf8) => {
                let err = mcp_error(Value::Null, -32700, "parse error: invalid UTF-8");
                if let Ok(encoded) = serde_json::to_string(&err) {
                    write_line(&mut writer, &encoded).await?;
                }
                continue;
            }
            Err(err) => {
                return Err(ProtocolError::Io {
                    context: "read MCP line".to_owned(),
                    message: err.to_string(),
                });
            }
        };

        let response = tokio::task::spawn_blocking(move || handle_mcp_line(&line))
            .await
            .map_err(|err| ProtocolError::Io {
                context: "MCP handler join".to_owned(),
                message: err.to_string(),
            })?;

        if let Some(encoded) = response {
            write_line(&mut writer, &encoded).await?;
        }
    }
    Ok(())
}

async fn write_line<W>(writer: &mut W, line: &str) -> Result<(), ProtocolError>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    writer
        .write_all(line.as_bytes())
        .await
        .map_err(|err| ProtocolError::Io {
            context: "write MCP response".to_owned(),
            message: err.to_string(),
        })?;
    writer
        .write_all(b"\n")
        .await
        .map_err(|err| ProtocolError::Io {
            context: "write MCP newline".to_owned(),
            message: err.to_string(),
        })?;
    writer.flush().await.map_err(|err| ProtocolError::Io {
        context: "flush MCP response".to_owned(),
        message: err.to_string(),
    })?;
    Ok(())
}

fn mcp_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message,
        }
    })
}

fn tool_ok(payload: Value) -> Value {
    let text = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false,
    })
}

fn tool_err(message: impl Into<String>, extra: Option<Value>) -> Value {
    let payload = match extra {
        Some(data) => json!({ "error": message.into(), "details": data }),
        None => json!({ "error": message.into() }),
    };
    let text = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": true,
    })
}

fn handle_tool_call(params: &Value) -> Value {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return tool_err("missing string parameter 'name'", None);
    };
    let args = params.get("arguments").unwrap_or(&Value::Null);
    let op = args.get("op").and_then(Value::as_str).unwrap_or("");

    let result = match name {
        "omni_rust_toolchain" => call_toolchain(op, args),
        "omni_rust_architect" => call_architect(op, args),
        "omni_rust_compiler" => call_compiler(op, args),
        "omni_rust_verify" => call_verify(op, args),
        "omni_rust_silicon" => call_silicon(op, args),
        "omni_rust_upstream" => call_upstream(op, args),
        other => Err((format!("unknown tool '{other}'"), None)),
    };

    match result {
        Ok(val) => tool_ok(val),
        Err((msg, extra)) => tool_err(msg, extra),
    }
}

type ToolResult = Result<Value, (String, Option<Value>)>;

fn err_str(msg: impl Into<String>) -> (String, Option<Value>) {
    (msg.into(), None)
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn parse_msrv_or(
    args: &Value,
    default: RustVersion,
) -> Result<RustVersion, (String, Option<Value>)> {
    match opt_str(args, "msrv") {
        Some(raw) => RustVersion::from_str(raw).map_err(|e| err_str(e.to_string())),
        None => Ok(default),
    }
}

fn parse_edition_or(args: &Value, default: Edition) -> Result<Edition, (String, Option<Value>)> {
    match opt_str(args, "edition") {
        Some(raw) => Edition::from_str(raw).map_err(|e| err_str(e.to_string())),
        None => Ok(default),
    }
}

fn call_toolchain(op: &str, args: &Value) -> ToolResult {
    let path = Path::new(opt_str(args, "path").unwrap_or("."));
    match op {
        "doctor" => {
            let report = run_doctor(path).map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(report).map_err(|e| err_str(e.to_string()))
        }
        "resolve" => {
            let msrv = opt_str(args, "msrv")
                .map(RustVersion::from_str)
                .transpose()
                .map_err(|e| err_str(e.to_string()))?;
            let resolved = resolve_for_workspace(path, msrv).map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(resolved).map_err(|e| err_str(e.to_string()))
        }
        "matrix" => {
            let mut report = run_matrix(path, &[]).map_err(|e| err_str(e.to_string()))?;
            for entry in &mut report.entries {
                entry.diagnostic_summary = entry
                    .diagnostic_summary
                    .iter()
                    .map(|s| wrap_untrusted(s))
                    .collect();
            }
            serde_json::to_value(report).map_err(|e| err_str(e.to_string()))
        }
        "delta" => {
            let from_raw = opt_str(args, "from").ok_or_else(|| err_str("missing 'from'"))?;
            let to_raw = opt_str(args, "to").ok_or_else(|| err_str("missing 'to'"))?;
            let from = RustVersion::from_str(from_raw).map_err(|e| err_str(e.to_string()))?;
            let to = RustVersion::from_str(to_raw).map_err(|e| err_str(e.to_string()))?;
            let edition = parse_edition_or(args, Edition::E2024)?;
            let delta = watch_version_delta_for_edition(from, to, edition);
            serde_json::to_value(delta).map_err(|e| err_str(e.to_string()))
        }
        other => Err(err_str(format!("unknown omni_rust_toolchain op '{other}'"))),
    }
}

fn preset_constraints(preset: &str) -> Result<ConstraintVector8, (String, Option<Value>)> {
    match preset.trim().to_ascii_lowercase().as_str() {
        "security" => Ok(ConstraintVector8 {
            extension_axis: ExtensionAxis::FixedVariantsManyOps,
            ownership_graph: OwnershipGraph::TreeOrDag,
            hotness: Hotness::ColdPath,
            sharing_pattern: SharingPattern::PureTransform,
            trust_boundary: TrustBoundary::UntrustedExternal,
            execution_mode: ExecutionMode::IoBound,
            lifecycle: LifecycleComplexity::CompileTimeOrder,
            repetition: RepetitionCost::BehaviorAbstraction,
        }),
        "performance" => Ok(ConstraintVector8 {
            extension_axis: ExtensionAxis::FixedVariantsManyOps,
            ownership_graph: OwnershipGraph::TreeOrDag,
            hotness: Hotness::HotPath,
            sharing_pattern: SharingPattern::PureTransform,
            trust_boundary: TrustBoundary::ValidatedInternal,
            execution_mode: ExecutionMode::CpuBound,
            lifecycle: LifecycleComplexity::RuntimeProtocolEvents,
            repetition: RepetitionCost::BehaviorAbstraction,
        }),
        "distributed" => Ok(ConstraintVector8 {
            extension_axis: ExtensionAxis::FixedVariantsManyOps,
            ownership_graph: OwnershipGraph::CyclicOrSharedGraph,
            hotness: Hotness::HotPath,
            sharing_pattern: SharingPattern::MultiWriter,
            trust_boundary: TrustBoundary::UntrustedExternal,
            execution_mode: ExecutionMode::IoBound,
            lifecycle: LifecycleComplexity::RuntimeProtocolEvents,
            repetition: RepetitionCost::SyntaxOrSchemaBoilerplate,
        }),
        "legacy-migration" => Ok(ConstraintVector8 {
            extension_axis: ExtensionAxis::OpenTypesFixedOps,
            ownership_graph: OwnershipGraph::TreeOrDag,
            hotness: Hotness::ColdPath,
            sharing_pattern: SharingPattern::ReadMostly,
            trust_boundary: TrustBoundary::UntrustedExternal,
            execution_mode: ExecutionMode::IoBound,
            lifecycle: LifecycleComplexity::CompileTimeOrder,
            repetition: RepetitionCost::SyntaxOrSchemaBoilerplate,
        }),
        "mega-repo" => Ok(ConstraintVector8 {
            extension_axis: ExtensionAxis::OpenTypesFixedOps,
            ownership_graph: OwnershipGraph::CyclicOrSharedGraph,
            hotness: Hotness::HotPath,
            sharing_pattern: SharingPattern::ReadMostly,
            trust_boundary: TrustBoundary::ValidatedInternal,
            execution_mode: ExecutionMode::CpuBound,
            lifecycle: LifecycleComplexity::CompileTimeOrder,
            repetition: RepetitionCost::BehaviorAbstraction,
        }),
        other => Err(err_str(format!("unknown preset '{other}'"))),
    }
}

fn call_architect(op: &str, args: &Value) -> ToolResult {
    let msrv = parse_msrv_or(args, RustVersion::new(1, 88, 0))?;
    let edition = parse_edition_or(args, Edition::E2024)?;
    match op {
        "eval" => {
            let preset = opt_str(args, "preset").unwrap_or("security");
            let constraints = preset_constraints(preset)?;
            let decision = evaluate(&constraints, msrv, edition);
            serde_json::to_value(decision).map_err(|e| err_str(e.to_string()))
        }
        "lint" => {
            let path = Path::new(opt_str(args, "path").unwrap_or("."));
            let findings = lint_workspace(path).map_err(|e| err_str(e.to_string()))?;
            let summary = summarize_findings(&findings);
            Ok(json!({ "summary": summary, "findings": findings }))
        }
        "playbook" => {
            let topic = opt_str(args, "topic").unwrap_or("");
            let entries = lookup_playbook(topic, msrv, edition);
            serde_json::to_value(entries).map_err(|e| err_str(e.to_string()))
        }
        other => Err(err_str(format!("unknown omni_rust_architect op '{other}'"))),
    }
}

fn call_compiler(op: &str, args: &Value) -> ToolResult {
    match op {
        "check" => {
            let path = Path::new(opt_str(args, "path").unwrap_or("."));
            let msrv = opt_str(args, "msrv")
                .map(RustVersion::from_str)
                .transpose()
                .map_err(|e| err_str(e.to_string()))?;
            let mut report = check_workspace(path, msrv).map_err(|e| err_str(e.to_string()))?;
            for diag in &mut report.diagnostics {
                if let Some(rendered) = diag.rendered.take() {
                    diag.rendered = Some(wrap_untrusted(&rendered));
                }
            }
            serde_json::to_value(report).map_err(|e| err_str(e.to_string()))
        }
        "borrow" => {
            let text = if let Some(src) = opt_str(args, "source") {
                src.to_owned()
            } else if let Some(file) = opt_str(args, "file") {
                fs::read_to_string(file).map_err(|e| err_str(e.to_string()))?
            } else {
                return Err(err_str("provide 'source' or 'file' containing rustc JSON"));
            };
            let diags = parse_rustc_json_diagnostics(&text);
            let graphs = extract_borrow_loan_graphs(&diags);
            let repairs: Vec<Value> = graphs
                .iter()
                .map(|g| json!({ "error_code": g.error_code, "repairs": rank_repairs(g, None) }))
                .collect();
            Ok(json!({ "loan_graphs": graphs, "repairs": repairs }))
        }
        "hole" => {
            let file = opt_str(args, "file").ok_or_else(|| err_str("missing 'file'"))?;
            let line = args
                .get("line")
                .and_then(Value::as_u64)
                .ok_or_else(|| err_str("missing 'line'"))?;
            let col = args
                .get("col")
                .and_then(Value::as_u64)
                .ok_or_else(|| err_str("missing 'col'"))?;
            let line_0 =
                u32::try_from(line.saturating_sub(1)).map_err(|_| err_str("line out of range"))?;
            let col_0 =
                u32::try_from(col.saturating_sub(1)).map_err(|_| err_str("col out of range"))?;
            let workspace = Path::new(opt_str(args, "path").unwrap_or("."));
            let mut session = LspSession::start(workspace).map_err(|e| err_str(e.to_string()))?;
            let res = session.query_typed_hole(Path::new(file), line_0, col_0);
            session.shutdown();
            let mut hole = res.map_err(|e| err_str(e.to_string()))?;
            if let Some(hover) = hole.hover_markdown.take() {
                hole.hover_markdown = Some(wrap_untrusted(&hover));
            }
            serde_json::to_value(hole).map_err(|e| err_str(e.to_string()))
        }
        "mir" => {
            if let Some(mir_src) = opt_str(args, "source") {
                let summaries = parse_textual_mir(mir_src);
                return serde_json::to_value(summaries).map_err(|e| err_str(e.to_string()));
            }
            let file =
                opt_str(args, "file").ok_or_else(|| err_str("provide 'file' or 'source'"))?;
            let summaries = inspect_mir_file(Path::new(file), Edition::E2024, None)
                .map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(summaries).map_err(|e| err_str(e.to_string()))
        }
        "layout" => {
            let source = if let Some(s) = opt_str(args, "source") {
                s.to_owned()
            } else if let Some(f) = opt_str(args, "file") {
                fs::read_to_string(f).map_err(|e| err_str(e.to_string()))?
            } else {
                return Err(err_str("provide 'source' or 'file'"));
            };
            let types: Vec<String> = args
                .get("types")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            if types.is_empty() {
                return Err(err_str("missing non-empty 'types' array"));
            }
            let refs: Vec<&str> = types.iter().map(String::as_str).collect();
            let reports = inspect_type_layouts(&source, &refs, Edition::E2024)
                .map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(reports).map_err(|e| err_str(e.to_string()))
        }
        "impact" => {
            let path = Path::new(opt_str(args, "path").unwrap_or("."));
            let files: Vec<String> = args
                .get("files")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            if files.is_empty() {
                return Err(err_str("missing non-empty 'files' array"));
            }
            let plan = plan_impact(path, &files).map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(plan).map_err(|e| err_str(e.to_string()))
        }
        other => Err(err_str(format!("unknown omni_rust_compiler op '{other}'"))),
    }
}

fn call_verify(op: &str, args: &Value) -> ToolResult {
    match op {
        "ladder" => {
            let path = Path::new(opt_str(args, "path").unwrap_or("."));
            let tier = match opt_str(args, "tier")
                .unwrap_or("L1")
                .to_ascii_uppercase()
                .as_str()
            {
                "L0" => VerificationTier::L0,
                "L1" => VerificationTier::L1,
                "L2" => VerificationTier::L2,
                "L3" => VerificationTier::L3,
                other => return Err(err_str(format!("invalid tier '{other}'"))),
            };
            let skip = args
                .get("skip_cargo_check")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let report =
                run_verification_ladder(path, tier, skip).map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(report).map_err(|e| err_str(e.to_string()))
        }
        "dst" => {
            let seeds = args.get("seeds").and_then(Value::as_u64).unwrap_or(64);
            let buggy = args.get("buggy").and_then(Value::as_bool).unwrap_or(false);
            let flags = WalFaultFlags {
                bug_skip_fsync_before_ack: buggy,
                bug_unordered_net_apply: buggy,
            };
            let summary = run_dst_suite(1, seeds, |seed| run_wal_scenario(seed, flags));
            serde_json::to_value(summary).map_err(|e| err_str(e.to_string()))
        }
        "port_selftest" => {
            let report = run_rust_anything_selftest_with_only(None, None)
                .map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(report).map_err(|e| err_str(e.to_string()))
        }
        "port_branches" => {
            let path = opt_str(args, "path").ok_or_else(|| err_str("missing 'path'"))?;
            let map =
                extract_static_branches(Path::new(path)).map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(map).map_err(|e| err_str(e.to_string()))
        }
        "receipt_verify" => {
            let r_path =
                opt_str(args, "receipt_path").ok_or_else(|| err_str("missing 'receipt_path'"))?;
            let p_path =
                opt_str(args, "pubkey_path").ok_or_else(|| err_str("missing 'pubkey_path'"))?;
            let r_text = fs::read_to_string(r_path).map_err(|e| err_str(e.to_string()))?;
            let p_text = fs::read_to_string(p_path).map_err(|e| err_str(e.to_string()))?;
            let receipt: VerificationReceiptV1 =
                serde_json::from_str(&r_text).map_err(|e| err_str(e.to_string()))?;
            match verify_receipt_offline(&receipt, &p_text) {
                Ok(()) => Ok(json!({ "valid": true, "id": receipt.id })),
                Err(e) => Ok(json!({ "valid": false, "id": receipt.id, "error": e.to_string() })),
            }
        }
        other => Err(err_str(format!("unknown omni_rust_verify op '{other}'"))),
    }
}

fn call_silicon(op: &str, args: &Value) -> ToolResult {
    match op {
        "inspect" => Ok(json!({
            "host": HardwareProfile::detect(),
            "catalog": HardwareProfile::catalog(),
        })),
        "mca" => {
            let source = opt_str(args, "source").ok_or_else(|| err_str("missing 'source'"))?;
            let symbol = opt_str(args, "symbol").ok_or_else(|| err_str("missing 'symbol'"))?;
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
            let mut report =
                inspect_multi_arch(source, symbol, &[(triple, host.host_mcpu_hint.as_str())])
                    .map_err(|e| err_str(e.to_string()))?;
            for target in &mut report.target_reports {
                target.raw_summary_lines = target
                    .raw_summary_lines
                    .iter()
                    .map(|line| wrap_untrusted(line))
                    .collect();
            }
            serde_json::to_value(report).map_err(|e| err_str(e.to_string()))
        }
        other => Err(err_str(format!("unknown omni_rust_silicon op '{other}'"))),
    }
}

fn call_upstream(op: &str, args: &Value) -> ToolResult {
    match op.trim().to_ascii_lowercase().as_str() {
        "submit" | "upstream.submit" | "auto_pr" | "pr.open" | "issue.submit" => Err((
            format!(
                "upstream submission denied under {AI_POLICY_REFERENCE}: automated PR/issue submission is forbidden"
            ),
            Some(json!({
                "policy_reference": AI_POLICY_REFERENCE,
                "auto_submit_allowed": !AUTO_SUBMIT_FORBIDDEN,
                "human_signoff_required": true,
            })),
        )),
        "draft" => {
            let kind = opt_str(args, "kind").unwrap_or("diagnostic");
            let title = opt_str(args, "title").ok_or_else(|| err_str("missing 'title'"))?;
            let summary = opt_str(args, "summary").ok_or_else(|| err_str("missing 'summary'"))?;
            let mcve = opt_str(args, "mcve").ok_or_else(|| err_str("missing 'mcve'"))?;
            let inbox = Path::new(opt_str(args, "inbox_dir").unwrap_or(DEFAULT_INBOX_DIR));
            let draft = package_upstream_draft(
                kind,
                title,
                summary,
                mcve,
                mcve.lines().count(),
                None,
                None,
                inbox,
            )
            .map_err(|e| err_str(e.to_string()))?;
            serde_json::to_value(draft).map_err(|e| err_str(e.to_string()))
        }
        other => Err(err_str(format!("unknown omni_rust_upstream op '{other}'"))),
    }
}

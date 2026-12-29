//! Gate G7 live integration audit: GAP NGC (stdio handler + owner-only UDS) and static MCP server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use omni_rust_protocol::mcp::{handle_mcp_line, mcp_tools_list_footprint};
use omni_rust_protocol::ngc::{handle_ngc_line, serve_ngc_unix};
use omni_rust_protocol::{ERR_POLICY_DENIED, MAX_LINE_BYTES};
use omni_rust_up::upstream::AI_POLICY_REFERENCE;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::watch;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn call_ngc(req: Value) -> Value {
    let raw = serde_json::to_string(&req).unwrap();
    let resp = handle_ngc_line(&raw).expect("expected JSON-RPC response");
    serde_json::from_str(&resp).unwrap()
}

fn call_mcp(req: Value) -> Value {
    let raw = serde_json::to_string(&req).unwrap();
    let resp = handle_mcp_line(&raw).expect("expected MCP JSON-RPC response");
    serde_json::from_str(&resp).unwrap()
}

#[tokio::test]
async fn g7_live_gap_ngc_uds_and_mcp_dogfood_audit() {
    let ws = workspace_root();

    // --- Part 1: NGC Describe, Health, Queries, and Policy Denial ---
    let describe = call_ngc(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "Describe"
    }));
    let branches = describe["result"]["branches"].as_array().unwrap();
    assert_eq!(branches.len(), 4);
    assert_eq!(describe["result"]["auto_submit_allowed"], json!(false));

    let health = call_ngc(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "Health"
    }));
    assert_eq!(health["result"]["status"], "ok");

    let hw = call_ngc(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "Query",
        "params": { "branch": "omni_rust_silicon", "operation": "hardware.detect" }
    }));
    assert!(hw["result"]["host"]["logical_cores"].as_u64().unwrap() >= 1);

    let doctor = call_ngc(json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "Query",
        "params": {
            "branch": "omni_rust_upstream",
            "operation": "doctor",
            "args": { "path": ws.display().to_string() }
        }
    }));
    assert!(doctor["result"]["installed_toolchains"].is_array());

    // Lint omni-rust-core (small, clean crate inside workspace) via omni_rust_verify lint.workspace.
    let omni_rust_core_dir = ws.join("crates/omni-rust-core");
    let lint = call_ngc(json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "Query",
        "params": {
            "branch": "omni_rust_verify",
            "operation": "lint.workspace",
            "args": { "path": omni_rust_core_dir.display().to_string() }
        }
    }));
    assert!(lint.get("result").is_some(), "lint query failed: {lint}");
    assert_eq!(lint["result"]["summary"]["active_errors"], 0);

    // Unconditional denial of Mutate omni_rust_upstream.submit
    let submit_denied = call_ngc(json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "Mutate",
        "params": {
            "branch": "omni_rust_upstream",
            "operation": "submit",
            "args": { "title": "auto pr test" }
        }
    }));
    assert_eq!(submit_denied["error"]["code"], ERR_POLICY_DENIED);
    let err_msg = submit_denied["error"]["message"].as_str().unwrap();
    assert!(
        err_msg.contains(AI_POLICY_REFERENCE),
        "expected policy reference in error: {err_msg}"
    );
    assert_eq!(
        submit_denied["error"]["data"]["auto_submit_allowed"],
        json!(false)
    );

    // Oversized frame rejection (> 16 MiB)
    let huge = "x".repeat(MAX_LINE_BYTES + 16);
    let huge_resp: Value =
        serde_json::from_str(&handle_ngc_line(&huge).expect("expected oversize error")).unwrap();
    assert_eq!(huge_resp["error"]["code"], -32600);

    // --- Part 2: Real owner-only Unix Domain Socket server (0700 dir / 0600 socket) ---
    #[cfg(unix)]
    let (uds_dir_mode, uds_sock_mode, uds_roundtrip_ok) = {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let sock_dir = tmp.path().join("ngc-owner-only");
        let sock_path = sock_dir.join("rb.sock");
        let (tx, rx) = watch::channel(false);

        let serve_path = sock_path.clone();
        let server = tokio::spawn(async move { serve_ngc_unix(&serve_path, rx).await });

        // Wait up to 2s for socket to bind and receive chmod 0600.
        let mut ready = false;
        for _ in 0..100 {
            if sock_path.exists() {
                let s_mode = fs::symlink_metadata(&sock_path)
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777;
                if s_mode == 0o600 {
                    ready = true;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(ready, "unix socket did not become ready with mode 0600");

        let dir_mode = fs::symlink_metadata(&sock_dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        let sock_mode = fs::symlink_metadata(&sock_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700, "parent dir must be 0700, got {dir_mode:o}");
        assert_eq!(
            sock_mode, 0o600,
            "socket file must be 0600, got {sock_mode:o}"
        );

        let mut stream = UnixStream::connect(&sock_path).await.unwrap();
        let req_line = format!(
            "{}\n",
            serde_json::to_string(&json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "Query",
                "params": { "branch": "omni_rust_silicon", "operation": "hardware.detect" }
            }))
            .unwrap()
        );
        stream.write_all(req_line.as_bytes()).await.unwrap();
        stream.flush().await.unwrap();

        let mut reader = BufReader::new(stream);
        let mut resp_line = String::new();
        reader.read_line(&mut resp_line).await.unwrap();
        let resp: Value = serde_json::from_str(&resp_line).unwrap();
        assert_eq!(resp["id"], 99);
        assert!(resp["result"]["host"]["logical_cores"].as_u64().unwrap() >= 1);

        // Verify symlink refusal on a symlinked socket path.
        let link_path = sock_dir.join("evil-link.sock");
        std::os::unix::fs::symlink(&sock_path, &link_path).unwrap();
        let (_tx2, rx2) = watch::channel(false);
        let symlink_err = serve_ngc_unix(&link_path, rx2).await;
        assert!(
            symlink_err.is_err(),
            "server must refuse symlinked socket path"
        );

        // Graceful shutdown and cleanup verification.
        tx.send(true).unwrap();
        let server_res = server.await.unwrap();
        assert!(
            server_res.is_ok(),
            "unix server failed on shutdown: {server_res:?}"
        );
        assert!(
            !sock_path.exists(),
            "socket file must be removed after shutdown"
        );

        (format!("{dir_mode:04o}"), format!("{sock_mode:04o}"), true)
    };

    #[cfg(not(unix))]
    let (uds_dir_mode, uds_sock_mode, uds_roundtrip_ok) =
        ("n/a".to_owned(), "n/a".to_owned(), false);

    // --- Part 3: Compact Static MCP Server ---
    let init = call_mcp(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "audit", "version": "1.0" } }
    }));
    assert_eq!(init["result"]["serverInfo"]["name"], "omni-rust");

    // Notification returns no response
    assert!(handle_mcp_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());

    let ping = call_mcp(json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }));
    assert_eq!(ping["result"], json!({}));

    let tools_list = call_mcp(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }));
    let tools = tools_list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 6, "MCP must expose exactly 6 composite tools");
    let tool_names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        tool_names,
        vec![
            "omni_rust_toolchain",
            "omni_rust_architect",
            "omni_rust_compiler",
            "omni_rust_verify",
            "omni_rust_silicon",
            "omni_rust_upstream"
        ]
    );

    let (tools_list_bytes, tools_list_est_tokens) = mcp_tools_list_footprint();
    assert!(tools_list_bytes > 0);
    assert!(
        tools_list_est_tokens < 1_000,
        "tools/list too bloated: {tools_list_bytes} bytes (~{tools_list_est_tokens} tokens)"
    );

    let mcp_arch = call_mcp(json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "omni_rust_architect",
            "arguments": { "op": "eval", "preset": "security" }
        }
    }));
    assert_eq!(mcp_arch["result"]["isError"], json!(false));

    let mcp_tc = call_mcp(json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {
            "name": "omni_rust_toolchain",
            "arguments": { "op": "delta", "from": "1.80.0", "to": "1.88.0" }
        }
    }));
    assert_eq!(mcp_tc["result"]["isError"], json!(false));

    let mcp_submit_denied = call_mcp(json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "tools/call",
        "params": {
            "name": "omni_rust_upstream",
            "arguments": { "op": "submit", "title": "forbidden auto PR" }
        }
    }));
    assert_eq!(mcp_submit_denied["result"]["isError"], json!(true));
    let mcp_err_text = mcp_submit_denied["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(mcp_err_text.contains(AI_POLICY_REFERENCE));

    // --- Part 4: Emit real measured evidence JSON ---
    let evidence = json!({
        "gate": "G7_GAP_MCP_DOGFOOD",
        "passed": true,
        "ngc": {
            "protocol_version": describe["result"]["protocol_version"],
            "branches_count": branches.len(),
            "describe_ok": true,
            "health_status": health["result"]["status"],
            "hardware_logical_cores": hw["result"]["host"]["logical_cores"],
            "hardware_simd_tier": hw["result"]["host"]["simd_tier"],
            "upstream_doctor_toolchains": doctor["result"]["installed_toolchains"].as_array().unwrap().len(),
            "lint_omni_rust_core_active_errors": lint["result"]["summary"]["active_errors"],
            "lint_omni_rust_core_active_warns": lint["result"]["summary"]["active_warns"],
            "upstream_submit_denied": true,
            "upstream_submit_error_code": submit_denied["error"]["code"],
            "policy_reference": AI_POLICY_REFERENCE,
            "max_line_bytes": MAX_LINE_BYTES,
            "oversize_rejected": true,
            "uds_parent_dir_mode": uds_dir_mode,
            "uds_socket_mode": uds_sock_mode,
            "uds_roundtrip_ok": uds_roundtrip_ok,
            "uds_symlink_refused": true,
        },
        "mcp": {
            "protocol_version": init["result"]["protocolVersion"],
            "tool_count": tools.len(),
            "tool_names": tool_names,
            "tools_list_bytes": tools_list_bytes,
            "tools_list_estimated_tokens": tools_list_est_tokens,
            "omni_rust_architect_ok": mcp_arch["result"]["isError"] == json!(false),
            "omni_rust_toolchain_ok": mcp_tc["result"]["isError"] == json!(false),
            "omni_rust_upstream_submit_denied": mcp_submit_denied["result"]["isError"] == json!(true),
        }
    });

    let evidence_path = ws.join("docs/audit/evidence/g7_gap_mcp_dogfood.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &evidence_path,
        format!("{}\n", serde_json::to_string_pretty(&evidence).unwrap()),
    )
    .unwrap();
}

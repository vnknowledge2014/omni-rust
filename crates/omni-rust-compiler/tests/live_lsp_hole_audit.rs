//! Gate G2 / H2 live `rust-analyzer` typed-hole integration audit.
//!
//! Spawns real `rust-analyzer` on a tiny temporary Cargo crate, queries hover on
//! a typed binding and completion after `x.`, asserts non-empty LSP results,
//! verifies zero orphan `rust-analyzer` child processes survive shutdown, and
//! merges measured evidence into `docs/audit/evidence/g2_borrow_lsp.json`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use omni_rust_compiler::lsp_daemon::LspSession;
use serde_json::{Value, json};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn is_pid_alive(pid: u32) -> bool {
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .output();
    match out {
        Ok(o) => o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty(),
        Err(_) => false,
    }
}

fn merge_evidence(key: &str, value: Value) {
    let ws = workspace_root();
    let evidence_path = ws.join("docs/audit/evidence/g2_borrow_lsp.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }

    let lock_path = std::env::temp_dir().join("omni-rust_g2_evidence.lock");
    let deadline = Instant::now() + Duration::from_secs(15);
    let _lock_file = loop {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(file) => break file,
            Err(_) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(err) => panic!(
                "failed acquiring evidence lock {}: {err}",
                lock_path.display()
            ),
        }
    };
    struct LockGuard(PathBuf);
    impl Drop for LockGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = LockGuard(lock_path);

    let mut root_obj = fs::read_to_string(&evidence_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    root_obj.insert("gate".to_owned(), json!("G2/H2"));
    root_obj.insert(key.to_owned(), value);

    let tmp_path = evidence_path.with_extension(format!("json.tmp.{}", std::process::id()));
    let serialized = serde_json::to_string_pretty(&Value::Object(root_obj)).unwrap();
    fs::write(&tmp_path, serialized).unwrap();
    fs::rename(&tmp_path, &evidence_path).unwrap();
}

#[test]
fn gate_g2_live_rust_analyzer_typed_hole_and_clean_shutdown() {
    let tmp = tempfile::tempdir().unwrap();
    let src_dir = tmp.path().join("src");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname = \"lsp_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    // Line 0: fn main() {
    // Line 1:     let x: Vec<String> = Vec::new();
    // Line 2:     let _n = x.len();
    // Line 3: }
    let main_rs = src_dir.join("main.rs");
    fs::write(
        &main_rs,
        "fn main() {\n    let x: Vec<String> = Vec::new();\n    let _n = x.len();\n}\n",
    )
    .unwrap();

    let mut session = LspSession::start(tmp.path()).unwrap();
    let pid = session.pid();

    // Hover on `x` (line 1, col 8) and completion right after `x.` (line 2, col 15).
    let hover_res = session.query_typed_hole(&main_rs, 1, 8).unwrap();
    let comp_res = session.query_typed_hole(&main_rs, 2, 15).unwrap();

    session.shutdown();

    // Give the kernel a brief moment to finish reaping if ps races right after exit.
    let wait_until = Instant::now() + Duration::from_secs(2);
    while is_pid_alive(pid) && Instant::now() < wait_until {
        thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !is_pid_alive(pid),
        "rust-analyzer child pid {pid} survived shutdown"
    );

    let has_hover = hover_res
        .hover_markdown
        .as_deref()
        .is_some_and(|s| !s.is_empty())
        || hover_res
            .expected_type
            .as_deref()
            .is_some_and(|s| !s.is_empty());
    let has_completions = !comp_res.completions.is_empty();
    assert!(
        has_hover || has_completions,
        "expected non-empty hover/expected_type or completions from rust-analyzer; hover={hover_res:?}, comp={comp_res:?}"
    );
    assert!(
        has_hover,
        "expected hover info for typed binding `x`: {hover_res:?}"
    );
    assert!(
        hover_res
            .expected_type
            .as_deref()
            .is_some_and(|t| t.contains("Vec<String>")),
        "expected resolved Vec<String> type in hover: {hover_res:?}"
    );
    assert!(
        has_completions,
        "expected completions after `x.`: {comp_res:?}"
    );

    let sample_completions: Vec<&str> = comp_res
        .completions
        .iter()
        .take(12)
        .map(String::as_str)
        .collect();

    merge_evidence(
        "lsp_typed_hole",
        json!({
            "child_pid": pid,
            "clean_shutdown_no_orphan": true,
            "hover_query": {
                "line_1based": hover_res.line,
                "col_1based": hover_res.col,
                "expected_type": hover_res.expected_type,
                "hover_markdown": hover_res.hover_markdown,
                "active_ring": hover_res.active_ring,
            },
            "completion_query": {
                "line_1based": comp_res.line,
                "col_1based": comp_res.col,
                "completion_count": comp_res.completions.len(),
                "sample_completions": sample_completions,
                "active_ring": comp_res.active_ring,
            }
        }),
    );
}

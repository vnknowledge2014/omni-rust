//! Gate G1 / H1 live host audit for `omni-rust-up`.
#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::PathBuf;

use omni_rust_core::schema::{RustVersion, ToolCapabilityStatus, UpstreamDraftV1};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::{
    AI_POLICY_REFERENCE, AUTO_SUBMIT_FORBIDDEN, find_llvm_tool, package_upstream_draft,
    reduce_rust_source, reject_auto_submit, resolve_for_channel, resolve_for_workspace, run_doctor,
    run_matrix, watch_version_delta,
};
use serde_json::json;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn build_40_line_e0308_fixture() -> String {
    let lines = [
        "// Dead header comment 01 for delta-reduction audit",
        "// Dead header comment 02 explaining imaginary subsystem",
        "// Dead header comment 03 noting historical context",
        "#[allow(dead_code)]",
        "const UNUSED_ALPHA: usize = 10;",
        "#[allow(dead_code)]",
        "const UNUSED_BETA: usize = 20;",
        "#[allow(dead_code)]",
        "const UNUSED_GAMMA: usize = 30;",
        "#[allow(dead_code)]",
        "fn dead_helper_one(x: usize) -> usize {",
        "    let y = x.saturating_add(UNUSED_ALPHA);",
        "    let z = y.saturating_add(UNUSED_BETA);",
        "    z.saturating_add(UNUSED_GAMMA)",
        "}",
        "#[allow(dead_code)]",
        "fn dead_helper_two(input: &str) -> usize {",
        "    let mut total = 0usize;",
        "    for b in input.bytes() {",
        "        total = total.saturating_add(usize::from(b));",
        "    }",
        "    total",
        "}",
        "#[allow(dead_code)]",
        "struct UnusedStats {",
        "    hits: u64,",
        "    misses: u64,",
        "}",
        "#[allow(dead_code)]",
        "fn dead_helper_three() -> UnusedStats {",
        "    UnusedStats { hits: 1, misses: 2 }",
        "}",
        "fn main() {",
        "    let _pad_a = 1usize;",
        "    let _pad_b = 2usize;",
        "    let _pad_c = 3usize;",
        "    let target_count: i32 = \"not_an_integer\";",
        "    let _ = target_count;",
        "    // trailing dead comment line 39",
        "}",
    ];
    assert_eq!(lines.len(), 40);
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

#[test]
fn gate_g1_host_toolchain_audit_and_evidence() {
    let ws = workspace_root();
    let doctor = run_doctor(&ws).expect("run_doctor should succeed on host");

    // 1. Live PATH shadowing check (Homebrew /usr/local/bin/rustc precedes ~/.cargo/bin/rustc on this host).
    assert!(
        !doctor.path_rustc_entries.is_empty(),
        "expected at least one rustc on PATH"
    );
    let first_rustc = &doctor.path_rustc_entries[0];
    let has_rustup_proxy = doctor.path_rustc_entries.iter().any(|e| e.is_rustup_proxy);
    let expected_shadow = !first_rustc.is_rustup_proxy && has_rustup_proxy;
    assert_eq!(
        doctor.path_shadowing_detected, expected_shadow,
        "shadowing flag must truthfully match live PATH order"
    );
    if doctor.path_shadowing_detected {
        assert!(doctor.shadowing_fix_hint.is_some());
        assert!(
            first_rustc
                .path
                .to_string_lossy()
                .contains("/usr/local/bin/rustc"),
            "expected Homebrew shadowing path on this host, got {:?}",
            first_rustc.path
        );
    }

    // 2. MSRV 1.98.1 resolves strictly to rustup toolchain, never /usr/local/bin/rustc.
    let tc_198 = resolve_for_workspace(&ws, Some(RustVersion::new(1, 98, 1)))
        .expect("resolve 1.98.1 should succeed");
    assert!(tc_198.is_rustup_managed);
    assert_eq!(tc_198.toolchain_name, "1.98.1-x86_64-apple-darwin");
    let rustc_198_str = tc_198.rustc_path.to_string_lossy();
    assert!(
        rustc_198_str.contains(".rustup/toolchains/1.98.1-x86_64-apple-darwin/"),
        "unexpected 1.98.1 rustc path: {rustc_198_str}"
    );
    assert!(!rustc_198_str.contains("/usr/local/bin/rustc"));
    assert_eq!(
        tc_198.env_overrides.get("RUSTC").map(String::as_str),
        Some(rustc_198_str.as_ref())
    );
    assert_eq!(
        tc_198
            .env_overrides
            .get("RUSTUP_TOOLCHAIN")
            .map(String::as_str),
        Some("1.98.1-x86_64-apple-darwin")
    );

    // 3. `stable` workspace override resolves to rustup stable toolchain.
    let stable_ws = tempfile::tempdir().expect("tempdir for stable workspace");
    fs::write(
        stable_ws.path().join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"stable\"\n",
    )
    .expect("write rust-toolchain.toml");
    let tc_stable =
        resolve_for_workspace(stable_ws.path(), None).expect("resolve stable workspace");
    assert!(tc_stable.is_rustup_managed);
    assert_eq!(tc_stable.toolchain_name, "stable-x86_64-apple-darwin");
    assert!(
        tc_stable
            .rustc_path
            .to_string_lossy()
            .contains(".rustup/toolchains/stable-x86_64-apple-darwin/")
    );
    let tc_stable_direct = resolve_for_channel("stable").expect("resolve_for_channel stable");
    assert_eq!(
        tc_stable_direct.toolchain_name,
        "stable-x86_64-apple-darwin"
    );

    // 4. LLVM tools discovery must find /usr/local/opt/llvm/bin/llvm-mca and llvm-objdump.
    let llvm_mca = find_llvm_tool("llvm-mca").expect("llvm-mca must be discovered on host");
    assert_eq!(llvm_mca, PathBuf::from("/usr/local/opt/llvm/bin/llvm-mca"));
    let llvm_objdump =
        find_llvm_tool("llvm-objdump").expect("llvm-objdump must be discovered on host");
    assert_eq!(
        llvm_objdump,
        PathBuf::from("/usr/local/opt/llvm/bin/llvm-objdump")
    );
    assert!(doctor.llvm_tools.iter().any(|t| t.name == "llvm-mca"));
    assert!(doctor.llvm_tools.iter().any(|t| t.name == "llvm-objdump"));

    // 5. Companion tools: rust-anything (5.1.1) and gap (2.1.0) available with 64-hex SHA-256.
    let rust_anything = doctor
        .companion_tools
        .iter()
        .find(|t| t.name == "rust-anything")
        .expect("rust-anything entry present");
    match &rust_anything.status {
        ToolCapabilityStatus::Available { version, .. } => {
            let v = version.as_deref().unwrap_or("");
            assert!(v.contains("5.1.1"), "expected rust-anything 5.1.1, got {v}");
        }
        other => panic!("expected rust-anything Available, got {other:?}"),
    }
    let ra_sha = rust_anything
        .sha256
        .as_deref()
        .expect("rust-anything sha256 present");
    assert_eq!(ra_sha.len(), 64);
    assert!(ra_sha.bytes().all(|b| b.is_ascii_hexdigit()));

    let gap = doctor
        .companion_tools
        .iter()
        .find(|t| t.name == "gap")
        .expect("gap entry present");
    match &gap.status {
        ToolCapabilityStatus::Available { version, .. } => {
            let v = version.as_deref().unwrap_or("");
            assert!(v.contains("gap 2."), "expected gap 2.x, got {v}");
        }
        other => panic!("expected gap Available, got {other:?}"),
    }
    let gap_sha = gap.sha256.as_deref().expect("gap sha256 present");
    assert_eq!(gap_sha.len(), 64);
    assert!(gap_sha.bytes().all(|b| b.is_ascii_hexdigit()));

    // 6. Absent optional tools truthfully reported as RequiresNightly / Missing (never faked).
    for absent in ["cargo-miri", "cargo-kani", "rea"] {
        let entry = doctor
            .companion_tools
            .iter()
            .find(|t| t.name == absent)
            .expect("absent tool entry must exist");
        match &entry.status {
            ToolCapabilityStatus::RequiresNightly { .. } | ToolCapabilityStatus::Missing { .. } => {
                assert!(
                    entry.sha256.is_none(),
                    "{absent} must not fabricate a sha256 digest"
                );
            }
            other => panic!("expected {absent} Missing/RequiresNightly, got {other:?}"),
        }
    }

    // 7. Real ddmin delta reducer shrinking a 40-line E0308 file to <= 12 lines via live rustc.
    let reducer_dir = tempfile::tempdir().expect("tempdir for reducer");
    let src_path = reducer_dir.path().join("mcve.rs");
    let out_meta = reducer_dir.path().join("mcve.rmeta");
    let runner = OsProcessRunner::new();
    let rustc_bin = tc_stable.rustc_path.to_string_lossy().into_owned();
    let original_src = build_40_line_e0308_fixture();

    let reduction = reduce_rust_source(&original_src, 200, |candidate| {
        if fs::write(&src_path, candidate).is_err() {
            return false;
        }
        let mut spec = CommandSpec::new(
            rustc_bin.clone(),
            [
                "--edition=2024",
                "--crate-type=bin",
                "--emit=metadata",
                "-o",
                &out_meta.to_string_lossy(),
                &src_path.to_string_lossy(),
            ],
        );
        spec.timeout_ms = 10_000;
        let Ok(out) = runner.run(&spec) else {
            return false;
        };
        !out.success() && out.stderr_lossy().contains("E0308")
    });

    assert!(
        reduction.preserved_failure,
        "reduced MCVE must still trigger E0308"
    );
    assert_eq!(reduction.original_lines, 40);
    assert!(
        reduction.reduced_lines <= 12,
        "expected <= 12 lines after ddmin, got {}:\n{}",
        reduction.reduced_lines,
        reduction.reduced_source
    );

    // 8. Upstream Inbox policy lock & 4-file bundle verification.
    const {
        assert!(AUTO_SUBMIT_FORBIDDEN);
    }
    let reject_err = reject_auto_submit().expect_err("auto-submit must always be rejected");
    assert!(reject_err.to_string().contains("August 2026"));

    let inbox_dir = tempfile::tempdir().expect("tempdir for upstream inbox");
    let draft = package_upstream_draft(
        "diagnostics",
        "Reduced E0308 mismatch reproducer",
        "Automated G1 audit verifying policy-locked Upstream Inbox packaging.",
        &reduction.reduced_source,
        reduction.original_lines,
        tc_stable.rustc_version_string.clone(),
        None,
        inbox_dir.path(),
    )
    .expect("package_upstream_draft should succeed");

    assert!(!draft.auto_submit_allowed);
    assert!(draft.human_signoff_required);
    assert_eq!(draft.ai_policy_reference, AI_POLICY_REFERENCE);
    let draft_root = inbox_dir.path().join(&draft.id);
    for file in [
        "REPORT.md",
        "mcve.rs",
        "metadata.json",
        "ai_policy_checklist.md",
    ] {
        assert!(draft_root.join(file).is_file(), "missing inbox file {file}");
    }
    let meta_raw =
        fs::read_to_string(draft_root.join("metadata.json")).expect("read metadata.json");
    let meta_parsed: UpstreamDraftV1 =
        serde_json::from_str(&meta_raw).expect("parse metadata.json");
    assert!(!meta_parsed.auto_submit_allowed);
    assert!(meta_parsed.human_signoff_required);

    // 9. Version delta smoke check.
    let delta = watch_version_delta(RustVersion::new(1, 80, 0), RustVersion::new(1, 88, 0));
    assert!(!delta.recipes.is_empty());

    // 10. Write real measured evidence JSON to docs/audit/evidence/g1_toolchain_host.json.
    let evidence_path = ws.join("docs/audit/evidence/g1_toolchain_host.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).expect("create evidence dir");
    }
    let evidence = json!({
        "gate": "G1_TOOLCHAIN_HOST",
        "schema_version": doctor.schema_version,
        "generated_at": doctor.generated_at,
        "hardware": doctor.hardware,
        "rustup_path": doctor.rustup_path,
        "path_shadowing_detected": doctor.path_shadowing_detected,
        "path_rustc_entries": doctor.path_rustc_entries,
        "rustup_which_rustc": doctor.rustup_which_rustc,
        "shadowing_fix_hint": doctor.shadowing_fix_hint,
        "installed_toolchains": doctor.installed_toolchains.iter().map(|tc| json!({
            "name": tc.name,
            "version": tc.version_string,
            "is_default": tc.is_default,
            "is_nightly": tc.is_nightly,
        })).collect::<Vec<_>>(),
        "installed_targets_count": doctor.installed_targets.len(),
        "resolved_msrv_1_98_1": {
            "toolchain_name": tc_198.toolchain_name,
            "rustc_path": tc_198.rustc_path,
            "cargo_path": tc_198.cargo_path,
            "selection_reason": tc_198.selection_reason,
        },
        "resolved_stable": {
            "toolchain_name": tc_stable.toolchain_name,
            "rustc_path": tc_stable.rustc_path,
            "cargo_path": tc_stable.cargo_path,
        },
        "llvm_mca_path": llvm_mca,
        "llvm_objdump_path": llvm_objdump,
        "llvm_tools_count": doctor.llvm_tools.len(),
        "companion_tools": doctor.companion_tools,
        "delta_reducer_e0308": {
            "original_lines": reduction.original_lines,
            "reduced_lines": reduction.reduced_lines,
            "iterations": reduction.iterations,
            "preserved_failure": reduction.preserved_failure,
        },
        "upstream_inbox": {
            "auto_submit_forbidden": AUTO_SUBMIT_FORBIDDEN,
            "auto_submit_allowed_in_draft": draft.auto_submit_allowed,
            "human_signoff_required": draft.human_signoff_required,
            "ai_policy_reference": draft.ai_policy_reference,
            "draft_id": draft.id,
        },
        "version_delta_1_80_to_1_88_recipes": delta.recipes.len(),
        "passed": true
    });
    fs::write(
        &evidence_path,
        serde_json::to_string_pretty(&evidence).expect("serialize evidence"),
    )
    .expect("write g1_toolchain_host.json");
}

#[test]
fn watchdog_matrix_checks_installed_toolchains_without_mutating_workspace() {
    let tmp = tempfile::tempdir().expect("tempdir for mini crate");
    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname = \"omni_rust_mini_matrix\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .expect("write Cargo.toml");
    fs::create_dir_all(tmp.path().join("src")).expect("create src");
    fs::write(
        tmp.path().join("src/lib.rs"),
        "pub fn add(a: u32, b: u32) -> u32 { a + b }\n",
    )
    .expect("write lib.rs");

    let report = run_matrix(tmp.path(), &[]).expect("run_matrix should succeed");
    assert!(
        report.all_passed,
        "expected all toolchains to pass: {report:?}"
    );
    let min_toolchains = if std::env::var_os("CI").is_some() {
        1
    } else {
        3
    };
    assert!(
        report.entries.len() >= min_toolchains,
        "expected >= {min_toolchains} installed toolchains, got {}",
        report.entries.len()
    );
    for entry in &report.entries {
        assert!(entry.passed);
        assert_eq!(entry.error_count, 0);
        assert!(entry.rustc_path.contains("toolchains"));
    }
    assert!(
        !tmp.path().join("target").exists(),
        "watchdog must not mutate workspace by creating target/"
    );
}

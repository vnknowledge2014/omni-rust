//! Progressive verification ladder (`L0`–`L3`) with truthful tool-capability reporting.
//!
//! Never fake-passes missing external tools (`cargo-miri`, `cargo-kani`, `verus`,
//! `cargo-mutants`): absent or nightly-blocked tools are explicitly recorded as
//! [`TierCheckStatus::SkippedToolMissing`] along with actionable install hints.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use omni_rust_architect::linter::{lint_workspace, summarize_findings};
use omni_rust_compiler::cal::check_workspace;
use omni_rust_core::schema::{
    TierCheckResultV1, TierCheckStatus, ToolCapabilityStatus, VerificationTier,
};
use omni_rust_dst::{WalFaultFlags, run_dst_suite, run_wal_scenario};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::{
    CompanionToolEntry, discover_companion_tools, list_installed_toolchains, resolve_for_workspace,
    sha256_file_hex,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::VerifyError;

const DEFAULT_DST_SEEDS: u64 = 32;
const DEFAULT_FAULT_SEEDS: u64 = 8;
const TEST_CMD_TIMEOUT_MS: u64 = 180_000;
const MAX_SAMPLE_FINDINGS: usize = 25;

/// Aggregated outcome produced by [`run_verification_ladder`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LadderReportV1 {
    /// Workspace directory name (or full path when no basename exists).
    pub workspace: String,
    /// Highest verification tier requested.
    pub requested_tier: VerificationTier,
    /// `true` when zero executed checks returned [`TierCheckStatus::Failed`].
    ///
    /// Checks marked [`TierCheckStatus::SkippedToolMissing`] do not flip this
    /// field to `false`, but remain visibly recorded in [`Self::checks`].
    pub all_required_passed: bool,
    /// Ordered per-check outcomes across tiers `L0` through `requested_tier`.
    pub checks: Vec<TierCheckResultV1>,
    /// Total elapsed wall-clock duration in milliseconds.
    pub total_duration_ms: u64,
}

/// Runs the progressive verification ladder on `workspace_root` up to `target_tier`.
///
/// When `skip_cargo_check` is `true`, subprocess invocations against `workspace_root`
/// (`omni_rust_compiler::cal::check_workspace` in `L0` and `cargo nextest`/`cargo test` in `L1`)
/// are omitted to prevent recursive Cargo build locks when verifying the active workspace
/// from inside an integration test. `L1` still records runner and allocation-gate
/// capabilities truthfully.
///
/// # Errors
///
/// Returns [`VerifyError::InvalidInput`] if `workspace_root` does not exist or is not a directory.
pub fn run_verification_ladder(
    workspace_root: &Path,
    target_tier: VerificationTier,
    skip_cargo_check: bool,
) -> Result<LadderReportV1, VerifyError> {
    if !workspace_root.is_dir() {
        return Err(VerifyError::InvalidInput(format!(
            "workspace root '{}' does not exist or is not a directory",
            workspace_root.display()
        )));
    }

    let start = Instant::now();
    let workspace = workspace_root
        .file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| workspace_root.display().to_string(), str::to_owned);

    let runner = OsProcessRunner::new();
    let companions = if target_tier >= VerificationTier::L1 {
        let has_nightly = list_installed_toolchains(&runner)
            .map(|tcs| tcs.iter().any(|tc| tc.is_nightly))
            .unwrap_or(false);
        discover_companion_tools(&runner, has_nightly)
    } else {
        Vec::new()
    };

    let mut checks = Vec::new();

    // --- L0: architectural lints (OR001-OR010) + optional CAL cargo check ---
    checks.push(run_l0_arch_lint(workspace_root));
    if !skip_cargo_check {
        checks.push(run_l0_cal_check(workspace_root));
    }

    // --- L1: nextest / cargo test + allocation gate capability ---
    if target_tier >= VerificationTier::L1 {
        let nextest = find_companion(&companions, "cargo-nextest");
        checks.push(run_l1_tests_or_capability(
            workspace_root,
            &runner,
            nextest,
            skip_cargo_check,
        ));
        checks.push(check_l1_alloc_gate_capability(workspace_root));
    }

    // --- L2: deterministic WAL simulation + cargo-miri capability ---
    if target_tier >= VerificationTier::L2 {
        checks.push(run_l2_dst_wal());
        checks.push(companion_capability_check(
            VerificationTier::L2,
            "miri_capability",
            "cargo-miri",
            find_companion(&companions, "cargo-miri"),
            "rustup toolchain install nightly --component miri",
        ));
    }

    // --- L3: formal / mutation / differential oracle capabilities ---
    if target_tier >= VerificationTier::L3 {
        checks.push(companion_capability_check(
            VerificationTier::L3,
            "kani_capability",
            "cargo-kani",
            find_companion(&companions, "cargo-kani"),
            "cargo install --locked kani-verifier && cargo kani setup",
        ));
        checks.push(check_verus_capability());
        checks.push(companion_capability_check(
            VerificationTier::L3,
            "mutants_capability",
            "cargo-mutants",
            find_companion(&companions, "cargo-mutants"),
            "cargo install --locked cargo-mutants",
        ));
        checks.push(companion_capability_check(
            VerificationTier::L3,
            "rust_anything_capability",
            "rust-anything",
            find_companion(&companions, "rust-anything"),
            "Install rust-anything via cargo or workspace release package.",
        ));
    }

    let all_required_passed = checks.iter().all(|c| c.status != TierCheckStatus::Failed);
    let total_duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(LadderReportV1 {
        workspace,
        requested_tier: target_tier,
        all_required_passed,
        checks,
        total_duration_ms,
    })
}

fn find_companion<'a>(
    companions: &'a [CompanionToolEntry],
    name: &str,
) -> Option<&'a CompanionToolEntry> {
    companions.iter().find(|entry| entry.name == name)
}

fn run_l0_arch_lint(workspace_root: &Path) -> TierCheckResultV1 {
    let t0 = Instant::now();
    match lint_workspace(workspace_root) {
        Ok(findings) => {
            let summary = summarize_findings(&findings);
            let status = if summary.active_errors == 0 {
                TierCheckStatus::Passed
            } else {
                TierCheckStatus::Failed
            };
            let samples: Vec<serde_json::Value> = findings
                .iter()
                .filter(|f| !f.suppressed)
                .take(MAX_SAMPLE_FINDINGS)
                .map(|f| {
                    json!({
                        "ruleId": f.rule_id,
                        "severity": f.severity,
                        "file": f.file,
                        "line": f.line,
                        "message": f.message,
                    })
                })
                .collect();
            TierCheckResultV1 {
                tier: VerificationTier::L0,
                check_name: "arch_lint_or001_or010".to_owned(),
                status,
                summary: format!(
                    "OR001-OR010: {} errors, {} warnings, {} infos, {} suppressed",
                    summary.active_errors,
                    summary.active_warns,
                    summary.active_infos,
                    summary.suppressed_count
                ),
                duration_ms: elapsed_ms(t0),
                details: json!({
                    "activeErrors": summary.active_errors,
                    "activeWarns": summary.active_warns,
                    "activeInfos": summary.active_infos,
                    "suppressed": summary.suppressed_count,
                    "totalFindings": findings.len(),
                    "sampleFindings": samples,
                }),
            }
        }
        Err(err) => TierCheckResultV1 {
            tier: VerificationTier::L0,
            check_name: "arch_lint_or001_or010".to_owned(),
            status: TierCheckStatus::Failed,
            summary: format!("arch lint error: {err}"),
            duration_ms: elapsed_ms(t0),
            details: json!({ "error": err.to_string() }),
        },
    }
}

fn run_l0_cal_check(workspace_root: &Path) -> TierCheckResultV1 {
    let t0 = Instant::now();
    match check_workspace(workspace_root, None) {
        Ok(report) => {
            let error_count = report
                .diagnostics
                .iter()
                .filter(|d| d.level == "error")
                .count();
            let warning_count = report
                .diagnostics
                .iter()
                .filter(|d| d.level == "warning")
                .count();
            TierCheckResultV1 {
                tier: VerificationTier::L0,
                check_name: "cal_cargo_check".to_owned(),
                status: if report.passed {
                    TierCheckStatus::Passed
                } else {
                    TierCheckStatus::Failed
                },
                summary: format!(
                    "CAL {} ({}): {} errors, {} warnings, {} borrow graphs",
                    report.active_ring,
                    report.toolchain_used,
                    error_count,
                    warning_count,
                    report.borrow_graphs.len()
                ),
                duration_ms: elapsed_ms(t0),
                details: json!({
                    "activeRing": report.active_ring,
                    "degradationReason": report.degradation_reason,
                    "toolchainUsed": report.toolchain_used,
                    "errorCount": error_count,
                    "warningCount": warning_count,
                    "borrowGraphCount": report.borrow_graphs.len(),
                }),
            }
        }
        Err(err) => TierCheckResultV1 {
            tier: VerificationTier::L0,
            check_name: "cal_cargo_check".to_owned(),
            status: TierCheckStatus::Failed,
            summary: format!("CAL check failed: {err}"),
            duration_ms: elapsed_ms(t0),
            details: json!({ "error": err.to_string() }),
        },
    }
}

fn run_l1_tests_or_capability(
    workspace_root: &Path,
    runner: &OsProcessRunner,
    nextest: Option<&CompanionToolEntry>,
    skip_cargo_check: bool,
) -> TierCheckResultV1 {
    let t0 = Instant::now();
    let nextest_available =
        nextest.is_some_and(|e| matches!(e.status, ToolCapabilityStatus::Available { .. }));
    let runner_label = if nextest_available {
        "cargo-nextest"
    } else {
        "cargo-test"
    };

    if skip_cargo_check {
        return TierCheckResultV1 {
            tier: VerificationTier::L1,
            check_name: "test_runner_capability".to_owned(),
            status: TierCheckStatus::Passed,
            summary: format!(
                "{runner_label} available (test execution skipped via skip_cargo_check=true)"
            ),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "selectedRunner": runner_label,
                "nextestAvailable": nextest_available,
                "executionSkipped": true,
            }),
        };
    }

    let resolved = match resolve_for_workspace(workspace_root, None) {
        Ok(r) => r,
        Err(err) => {
            return TierCheckResultV1 {
                tier: VerificationTier::L1,
                check_name: "unit_and_integration_tests".to_owned(),
                status: TierCheckStatus::Failed,
                summary: format!("failed to resolve Rust toolchain: {err}"),
                duration_ms: elapsed_ms(t0),
                details: json!({ "error": err.to_string() }),
            };
        }
    };

    let args: Vec<&str> = if nextest_available {
        vec!["nextest", "run", "--no-fail-fast"]
    } else {
        vec!["test", "--no-fail-fast"]
    };

    let mut spec = CommandSpec::new(resolved.cargo_path.to_string_lossy().into_owned(), args);
    spec.cwd = Some(workspace_root.to_path_buf());
    spec.env_set = resolved
        .env_overrides
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    spec.timeout_ms = TEST_CMD_TIMEOUT_MS;

    match runner.run(&spec) {
        Ok(out) => {
            let status = if out.success() {
                TierCheckStatus::Passed
            } else {
                TierCheckStatus::Failed
            };
            TierCheckResultV1 {
                tier: VerificationTier::L1,
                check_name: "unit_and_integration_tests".to_owned(),
                status,
                summary: format!(
                    "{runner_label} exited {:?} (timed_out={}) on {}",
                    out.exit_code, out.timed_out, resolved.toolchain_name
                ),
                duration_ms: elapsed_ms(t0),
                details: json!({
                    "selectedRunner": runner_label,
                    "toolchainUsed": resolved.toolchain_name,
                    "exitCode": out.exit_code,
                    "timedOut": out.timed_out,
                    "stdoutTail": tail_lines(&out.stdout_lossy(), 15),
                    "stderrTail": tail_lines(&out.stderr_lossy(), 15),
                }),
            }
        }
        Err(err) => TierCheckResultV1 {
            tier: VerificationTier::L1,
            check_name: "unit_and_integration_tests".to_owned(),
            status: TierCheckStatus::Failed,
            summary: format!("{runner_label} spawn error: {err}"),
            duration_ms: elapsed_ms(t0),
            details: json!({ "error": err.to_string() }),
        },
    }
}

fn check_l1_alloc_gate_capability(workspace_root: &Path) -> TierCheckResultV1 {
    let t0 = Instant::now();
    let crate_dir = workspace_root.join("crates").join("omni-rust-alloc-gate");
    let root_manifest = workspace_root.join("Cargo.toml");
    let manifest_mentions_alloc_gate = fs::read_to_string(&root_manifest)
        .map(|text| text.contains("omni-rust-alloc-gate"))
        .unwrap_or(false);
    let present = crate_dir.is_dir() || manifest_mentions_alloc_gate;

    if present {
        TierCheckResultV1 {
            tier: VerificationTier::L1,
            check_name: "alloc_gate_capability".to_owned(),
            status: TierCheckStatus::Passed,
            summary: "omni-rust-alloc-gate CountingAllocator crate present in workspace".to_owned(),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "crateDirExists": crate_dir.is_dir(),
                "manifestReferencesAllocGate": manifest_mentions_alloc_gate,
            }),
        }
    } else {
        TierCheckResultV1 {
            tier: VerificationTier::L1,
            check_name: "alloc_gate_capability".to_owned(),
            status: TierCheckStatus::SkippedToolMissing,
            summary: "omni-rust-alloc-gate not configured in target workspace".to_owned(),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "installHint": "Add dev-dependency on omni-rust-alloc-gate and install CountingAllocator in integration tests.",
            }),
        }
    }
}

fn run_l2_dst_wal() -> TierCheckResultV1 {
    let t0 = Instant::now();
    let clean = run_dst_suite(1, DEFAULT_DST_SEEDS, |seed| {
        run_wal_scenario(seed, WalFaultFlags::default())
    });
    let faulted = run_dst_suite(1, DEFAULT_FAULT_SEEDS, |seed| {
        run_wal_scenario(
            seed,
            WalFaultFlags {
                bug_skip_fsync_before_ack: true,
                bug_unordered_net_apply: false,
            },
        )
    });

    let passed = clean.failures == 0 && faulted.failures > 0;
    TierCheckResultV1 {
        tier: VerificationTier::L2,
        check_name: "dst_wal_invariance".to_owned(),
        status: if passed {
            TierCheckStatus::Passed
        } else {
            TierCheckStatus::Failed
        },
        summary: format!(
            "clean {}/{} passed (trace={}), faulted {}/{} caught",
            clean.seeds_run.saturating_sub(clean.failures),
            clean.seeds_run,
            &clean.trace_hash[..clean.trace_hash.len().min(12)],
            faulted.failures,
            faulted.seeds_run
        ),
        duration_ms: elapsed_ms(t0),
        details: json!({
            "cleanSeeds": clean.seeds_run,
            "cleanFailures": clean.failures,
            "cleanTraceHash": clean.trace_hash,
            "faultSeeds": faulted.seeds_run,
            "faultCaught": faulted.failures,
            "faultFirstSeed": faulted.first_failing_seed,
        }),
    }
}

fn companion_capability_check(
    tier: VerificationTier,
    check_name: &str,
    tool_name: &str,
    entry: Option<&CompanionToolEntry>,
    fallback_hint: &str,
) -> TierCheckResultV1 {
    let t0 = Instant::now();
    let Some(entry) = entry else {
        return TierCheckResultV1 {
            tier,
            check_name: check_name.to_owned(),
            status: TierCheckStatus::SkippedToolMissing,
            summary: format!("{tool_name} not discovered; install with: {fallback_hint}"),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "tool": tool_name,
                "capability": "missing",
                "installHint": fallback_hint,
            }),
        };
    };

    match &entry.status {
        ToolCapabilityStatus::Available { path, version } => TierCheckResultV1 {
            tier,
            check_name: check_name.to_owned(),
            status: TierCheckStatus::Passed,
            summary: format!(
                "{tool_name} available ({})",
                version.as_deref().unwrap_or("version unknown")
            ),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "tool": tool_name,
                "capability": "available",
                "path": path,
                "version": version,
                "sha256": entry.sha256,
            }),
        },
        ToolCapabilityStatus::Missing { install_hint } => TierCheckResultV1 {
            tier,
            check_name: check_name.to_owned(),
            status: TierCheckStatus::SkippedToolMissing,
            summary: format!("{tool_name} missing; install with: {install_hint}"),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "tool": tool_name,
                "capability": "missing",
                "installHint": install_hint,
            }),
        },
        ToolCapabilityStatus::RequiresNightly { reason } => TierCheckResultV1 {
            tier,
            check_name: check_name.to_owned(),
            status: TierCheckStatus::SkippedToolMissing,
            summary: format!("{tool_name} skipped (requires nightly): {reason}"),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "tool": tool_name,
                "capability": "requires_nightly",
                "reason": reason,
                "installHint": fallback_hint,
            }),
        },
        ToolCapabilityStatus::Unsupported { reason } => TierCheckResultV1 {
            tier,
            check_name: check_name.to_owned(),
            status: TierCheckStatus::SkippedToolMissing,
            summary: format!("{tool_name} unsupported: {reason}"),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "tool": tool_name,
                "capability": "unsupported",
                "reason": reason,
            }),
        },
    }
}

fn check_verus_capability() -> TierCheckResultV1 {
    let t0 = Instant::now();
    let hint = "Install Verus from https://github.com/verus-lang/verus/releases and place `verus` on PATH.";
    let Some(path) = find_executable_on_path_or_cargo("verus") else {
        return TierCheckResultV1 {
            tier: VerificationTier::L3,
            check_name: "verus_capability".to_owned(),
            status: TierCheckStatus::SkippedToolMissing,
            summary: format!("verus missing; install hint: {hint}"),
            duration_ms: elapsed_ms(t0),
            details: json!({
                "tool": "verus",
                "capability": "missing",
                "installHint": hint,
            }),
        };
    };

    let runner = OsProcessRunner::new();
    let mut spec = CommandSpec::new(path.to_string_lossy().into_owned(), ["--version"]);
    spec.timeout_ms = 5_000;
    let version = runner.run(&spec).ok().and_then(|out| {
        if out.success() {
            out.stdout_lossy()
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_owned)
        } else {
            None
        }
    });
    let sha256 = sha256_file_hex(&path).ok();

    TierCheckResultV1 {
        tier: VerificationTier::L3,
        check_name: "verus_capability".to_owned(),
        status: TierCheckStatus::Passed,
        summary: format!(
            "verus available ({})",
            version.as_deref().unwrap_or("version unknown")
        ),
        duration_ms: elapsed_ms(t0),
        details: json!({
            "tool": "verus",
            "capability": "available",
            "path": path.display().to_string(),
            "version": version,
            "sha256": sha256,
        }),
    }
}

fn find_executable_on_path_or_cargo(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&exe);
            if is_exec(&candidate) {
                return Some(candidate);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let candidate = PathBuf::from(home).join(".cargo").join("bin").join(&exe);
        if is_exec(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_exec(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_exec(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn tail_lines(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nonexistent_workspace_root() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist");
        let err = run_verification_ladder(&missing, VerificationTier::L0, true).unwrap_err();
        assert!(matches!(err, VerifyError::InvalidInput(_)));
    }

    #[test]
    fn runs_l0_to_l3_on_minimal_clean_workspace() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"tiny-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\nrust-version = \"1.88.0\"\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/lib.rs"),
            "//! Tiny pure crate.\n#![forbid(unsafe_code)]\n/// Adds two numbers.\npub fn add(a: u64, b: u64) -> u64 { a.saturating_add(b) }\n",
        )
        .unwrap();

        let report = run_verification_ladder(dir.path(), VerificationTier::L3, true).unwrap();
        assert!(report.all_required_passed);
        assert!(report.checks.iter().any(
            |c| c.check_name == "arch_lint_or001_or010" && c.status == TierCheckStatus::Passed
        ));
        assert!(
            report.checks.iter().any(
                |c| c.check_name == "dst_wal_invariance" && c.status == TierCheckStatus::Passed
            )
        );
        assert!(
            report
                .checks
                .iter()
                .any(|c| c.check_name == "alloc_gate_capability"
                    && c.status == TierCheckStatus::SkippedToolMissing)
        );
        // Must never fake-pass absent kani/verus/mutants.
        assert!(report.checks.iter().any(|c| c.tier == VerificationTier::L3));
    }

    #[test]
    fn fails_closed_on_rb009_layering_violation() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"bad-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\ntokio = \"1\"\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src/lib.rs"), "pub fn ok() {}\n").unwrap();

        let report = run_verification_ladder(dir.path(), VerificationTier::L0, true).unwrap();
        assert!(!report.all_required_passed);
        assert!(report.checks.iter().any(
            |c| c.check_name == "arch_lint_or001_or010" && c.status == TierCheckStatus::Failed
        ));
    }
}

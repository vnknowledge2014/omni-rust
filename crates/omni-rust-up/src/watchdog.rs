//! Cross-toolchain compatibility matrix runner and version-catalog delta watcher.

use std::fs;
use std::path::{Path, PathBuf};

use omni_rust_core::schema::{Edition, RustVersion, SCHEMA_VERSION};
use omni_rust_core::version_catalog::{MigrationRecipe, migration_recipes};
use omni_rust_ports::{ClockPort, CommandSpec, OsClock, OsProcessRunner, ProcessPort};
use serde::{Deserialize, Serialize};

use crate::OmniRustUpError;
use crate::resolver::{list_installed_toolchains, rustup_which};

const MAX_DIAG_SUMMARIES: usize = 20;

/// Result of running `cargo check` with one installed `rustup` toolchain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityEntryV1 {
    /// Toolchain name (e.g., `"1.98.1-x86_64-apple-darwin"`).
    pub toolchain: String,
    /// Raw `rustc --version` output, when known.
    pub rustc_version: Option<String>,
    /// Absolute `rustc` executable path injected via `RUSTC`.
    pub rustc_path: String,
    /// Absolute `cargo` executable path executed directly.
    pub cargo_path: String,
    /// `true` if `cargo check` exited with code `0` and did not time out.
    pub passed: bool,
    /// Process exit code, when available.
    pub exit_code: Option<i32>,
    /// `true` if the check exceeded its timeout and was terminated.
    pub timed_out: bool,
    /// Wall-clock runtime in milliseconds.
    pub duration_ms: u64,
    /// Number of compiler error diagnostics counted.
    pub error_count: usize,
    /// Number of compiler warning diagnostics counted.
    pub warning_count: usize,
    /// Bounded list of headline diagnostic messages for triage.
    pub diagnostic_summary: Vec<String>,
}

/// Aggregated cross-toolchain compatibility matrix report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityMatrixReportV1 {
    /// Canonical schema version (`omni_rust_core::schema::SCHEMA_VERSION`).
    pub schema_version: String,
    /// RFC 3339 generation timestamp.
    pub generated_at: String,
    /// Checked workspace root directory.
    pub workspace_root: String,
    /// Additional flags forwarded to `cargo check`.
    pub extra_args: Vec<String>,
    /// Per-toolchain outcomes in deterministic order.
    pub entries: Vec<CompatibilityEntryV1>,
    /// `true` when at least one toolchain ran and every toolchain passed.
    pub all_passed: bool,
}

/// Owned serializable copy of a [`MigrationRecipe`] from `omni_rust_core::version_catalog`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangelogRecipeV1 {
    /// Stable recipe identifier.
    pub id: String,
    /// Short migration title.
    pub title: String,
    /// Legacy pattern superseded by this migration.
    pub from_pattern: String,
    /// Idiomatic replacement pattern.
    pub to_pattern: String,
    /// Minimum `rustc` version required.
    pub min_rustc: RustVersion,
    /// Optional minimum edition required.
    pub edition_required: Option<Edition>,
    /// Rationale for applying the migration.
    pub rationale: String,
}

impl From<&MigrationRecipe> for ChangelogRecipeV1 {
    fn from(r: &MigrationRecipe) -> Self {
        Self {
            id: r.id.to_owned(),
            title: r.title.to_owned(),
            from_pattern: r.from_pattern.to_owned(),
            to_pattern: r.to_pattern.to_owned(),
            min_rustc: r.min_rustc,
            edition_required: r.edition_required,
            rationale: r.rationale.to_owned(),
        }
    }
}

/// Upgrade delta report enumerating migration recipes unlocked between two MSRVs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangelogDeltaV1 {
    /// Starting MSRV baseline.
    pub from_msrv: RustVersion,
    /// Target MSRV baseline.
    pub to_msrv: RustVersion,
    /// Effective Rust edition assumed for eligibility filtering.
    pub edition: Edition,
    /// Migration recipes unlocked strictly after `from_msrv` up to `to_msrv`.
    pub recipes: Vec<ChangelogRecipeV1>,
    /// Concise human-readable summary.
    pub summary: String,
}

/// Runs `cargo check --message-format=json` across every installed `rustup` toolchain using each
/// toolchain's resolved `RUSTC` and `CARGO` paths without mutating workspace files.
///
/// Unless `extra_args` explicitly includes `--target-dir`, build artifacts are redirected to an
/// isolated temporary `CARGO_TARGET_DIR` (cleaned up on return) so the workspace remains untouched.
pub fn run_matrix(
    workspace_root: &Path,
    extra_args: &[String],
) -> Result<CompatibilityMatrixReportV1, OmniRustUpError> {
    let runner = OsProcessRunner::new();
    let clock = OsClock::new();
    let toolchains = list_installed_toolchains(&runner)?;
    if toolchains.is_empty() {
        return Err(OmniRustUpError::NoToolchainFound {
            reason: "no installed rustup toolchains found for compatibility matrix".to_owned(),
        });
    }

    let caller_set_target_dir = extra_args
        .iter()
        .any(|arg| arg == "--target-dir" || arg.starts_with("--target-dir="));
    let pid = std::process::id();
    let mut entries = Vec::with_capacity(toolchains.len());

    for tc in &toolchains {
        let rustc_path = rustup_which(&runner, &tc.name, "rustc")
            .unwrap_or_else(|| tc.path.join("bin").join("rustc"));
        let cargo_path = rustup_which(&runner, &tc.name, "cargo")
            .unwrap_or_else(|| tc.path.join("bin").join("cargo"));

        let mut args = vec!["check".to_owned(), "--message-format=json".to_owned()];
        args.extend(extra_args.iter().cloned());

        let mut spec = CommandSpec::new(cargo_path.to_string_lossy().into_owned(), args);
        spec.cwd = Some(workspace_root.to_path_buf());
        spec.timeout_ms = 180_000;
        spec.env_set
            .push(("RUSTC".to_owned(), rustc_path.display().to_string()));
        spec.env_set
            .push(("CARGO".to_owned(), cargo_path.display().to_string()));
        spec.env_set
            .push(("RUSTUP_TOOLCHAIN".to_owned(), tc.name.clone()));

        let isolated_target: Option<PathBuf> = if caller_set_target_dir {
            None
        } else {
            let safe_tc = tc.name.replace(['/', '\\', ' '], "_");
            let dir = std::env::temp_dir().join(format!("omni-rust-watchdog-{pid}-{safe_tc}"));
            let _ = fs::create_dir_all(&dir);
            spec.env_set
                .push(("CARGO_TARGET_DIR".to_owned(), dir.display().to_string()));
            Some(dir)
        };

        let output = runner.run(&spec)?;

        if let Some(ref dir) = isolated_target {
            let _ = fs::remove_dir_all(dir);
        }

        let (error_count, warning_count, diagnostic_summary) = parse_cargo_json_diagnostics(
            &output.stdout_lossy(),
            &output.stderr_lossy(),
            output.success(),
        );

        entries.push(CompatibilityEntryV1 {
            toolchain: tc.name.clone(),
            rustc_version: tc.version_string.clone(),
            rustc_path: rustc_path.display().to_string(),
            cargo_path: cargo_path.display().to_string(),
            passed: output.success(),
            exit_code: output.exit_code,
            timed_out: output.timed_out,
            duration_ms: output.duration_ms,
            error_count,
            warning_count,
            diagnostic_summary,
        });
    }

    let all_passed = !entries.is_empty() && entries.iter().all(|e| e.passed);
    Ok(CompatibilityMatrixReportV1 {
        schema_version: SCHEMA_VERSION.to_owned(),
        generated_at: clock.now_rfc3339(),
        workspace_root: workspace_root.display().to_string(),
        extra_args: extra_args.to_vec(),
        entries,
        all_passed,
    })
}

fn parse_cargo_json_diagnostics(
    stdout: &str,
    stderr: &str,
    succeeded: bool,
) -> (usize, usize, Vec<String>) {
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut summary = Vec::new();
    let mut saw_json_diag = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        if value.get("reason").and_then(serde_json::Value::as_str) != Some("compiler-message") {
            continue;
        }
        let Some(msg) = value.get("message") else {
            continue;
        };
        saw_json_diag = true;
        let level = msg
            .get("level")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let text = msg
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        match level {
            "error" | "error: internal compiler error" => {
                errors += 1;
                if summary.len() < MAX_DIAG_SUMMARIES && !text.is_empty() {
                    summary.push(format!("error: {text}"));
                }
            }
            "warning" => {
                warnings += 1;
                if summary.len() < MAX_DIAG_SUMMARIES && !text.is_empty() {
                    summary.push(format!("warning: {text}"));
                }
            }
            _ => {}
        }
    }

    if !saw_json_diag && !succeeded {
        for line in stderr.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("error") {
                errors += 1;
                if summary.len() < MAX_DIAG_SUMMARIES {
                    summary.push(trimmed.to_owned());
                }
            }
        }
        if errors == 0 {
            errors = 1;
            if let Some(first_err) = stderr.lines().map(str::trim).find(|l| !l.is_empty()) {
                summary.push(first_err.to_owned());
            }
        }
    }

    (errors, warnings, summary)
}

/// Computes newly unlocked migration recipes when upgrading from `from_msrv` to `to_msrv`.
///
/// Automatically selects [`Edition::E2024`] when `to_msrv >= 1.85.0`, otherwise [`Edition::E2021`].
#[must_use]
pub fn watch_version_delta(from_msrv: RustVersion, to_msrv: RustVersion) -> ChangelogDeltaV1 {
    let edition = if to_msrv >= Edition::E2024.min_rustc() {
        Edition::E2024
    } else {
        Edition::E2021
    };
    watch_version_delta_for_edition(from_msrv, to_msrv, edition)
}

/// Computes newly unlocked migration recipes for an explicit target `to_edition`.
#[must_use]
pub fn watch_version_delta_for_edition(
    from_msrv: RustVersion,
    to_msrv: RustVersion,
    to_edition: Edition,
) -> ChangelogDeltaV1 {
    let recipes: Vec<ChangelogRecipeV1> = migration_recipes(from_msrv, to_msrv, to_edition)
        .into_iter()
        .map(ChangelogRecipeV1::from)
        .collect();
    let summary = if recipes.is_empty() {
        format!(
            "no new catalog migration recipes between {from_msrv} and {to_msrv} (edition {to_edition})"
        )
    } else {
        format!(
            "{} migration recipe(s) unlocked upgrading from {from_msrv} to {to_msrv} (edition {to_edition})",
            recipes.len()
        )
    };
    ChangelogDeltaV1 {
        from_msrv,
        to_msrv,
        edition: to_edition,
        recipes,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_delta_surfaces_edition_2024_and_let_chains() {
        let delta = watch_version_delta(RustVersion::new(1, 79, 0), RustVersion::new(1, 88, 0));
        assert_eq!(delta.edition, Edition::E2024);
        assert!(
            delta
                .recipes
                .iter()
                .any(|r| r.id == "lazy-static-to-lazylock")
        );
        assert!(delta.recipes.iter().any(|r| r.id == "allow-to-expect-lint"));
        assert!(
            delta
                .recipes
                .iter()
                .any(|r| r.id == "extern-to-unsafe-extern")
        );
        assert!(
            delta
                .recipes
                .iter()
                .any(|r| r.id == "nested-if-let-to-let-chains")
        );
    }

    #[test]
    fn watch_delta_stays_on_edition_2021_before_1_85() {
        let delta = watch_version_delta(RustVersion::new(1, 70, 0), RustVersion::new(1, 81, 0));
        assert_eq!(delta.edition, Edition::E2021);
        assert!(
            delta
                .recipes
                .iter()
                .all(|r| r.edition_required != Some(Edition::E2024))
        );
    }

    #[test]
    fn parses_cargo_json_message_counts() {
        let stdout = r#"{"reason":"compiler-message","message":{"level":"warning","message":"unused variable"}}
{"reason":"compiler-message","message":{"level":"error","message":"mismatched types"}}
{"reason":"build-finished","success":false}"#;
        let (errs, warns, summary) = parse_cargo_json_diagnostics(stdout, "", false);
        assert_eq!(errs, 1);
        assert_eq!(warns, 1);
        assert_eq!(summary.len(), 2);
    }
}

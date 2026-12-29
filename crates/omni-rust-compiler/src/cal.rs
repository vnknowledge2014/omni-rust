//! Compiler Abstraction Layer (CAL) 3-ring orchestration, graceful degradation,
//! Cargo diagnostic enrichment, and textual MIR inspection.

use std::fmt;
use std::fs;
use std::path::Path;

use omni_rust_borrow::{
    extract_borrow_loan_graphs, parse_rustc_json_diagnostics, parse_textual_mir, rank_repairs,
};
use omni_rust_core::schema::{
    BorrowLoanGraphV1, BorrowRepairCandidateV1, CompilerDiagnosticV1, Edition,
    MirFunctionSummaryV1, RustVersion,
};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::resolve_for_workspace;
use serde::{Deserialize, Serialize};

use crate::CompilerError;

/// Active Compiler Abstraction Layer (CAL) integration ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActiveCalRing {
    /// Ring 3: private `rustc_private` compiler shim (nightly-coupled, optional).
    Ring3PrivateShim,
    /// Ring 2: `rustc_public` (Stable MIR) interface.
    Ring2RustcPublicMir,
    /// Ring 1: stable CLI surface (`cargo`/`rustc --message-format=json`, `--emit=mir`, LSP).
    Ring1StableSurface,
}

impl ActiveCalRing {
    /// Returns the canonical human-readable ring label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ring3PrivateShim => "Ring3PrivateShim",
            Self::Ring2RustcPublicMir => "Ring2RustcPublicMir",
            Self::Ring1StableSurface => "Ring1StableSurface",
        }
    }
}

impl fmt::Display for ActiveCalRing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Selects the highest available CAL ring for `requested`, returning an explicit
/// degradation reason whenever falling back to a lower ring.
#[must_use]
pub fn select_cal_ring(
    requested: ActiveCalRing,
    shim_available: bool,
    rustc_public_available: bool,
) -> (ActiveCalRing, Option<String>) {
    match requested {
        ActiveCalRing::Ring3PrivateShim => {
            if shim_available {
                (ActiveCalRing::Ring3PrivateShim, None)
            } else if rustc_public_available {
                (
                    ActiveCalRing::Ring2RustcPublicMir,
                    Some(
                        "Ring 3 private rustc shim unavailable or incompatible; downgraded to Ring 2 rustc_public MIR"
                            .to_owned(),
                    ),
                )
            } else {
                (
                    ActiveCalRing::Ring1StableSurface,
                    Some(
                        "Ring 3 private rustc shim and Ring 2 rustc_public MIR unavailable; downgraded to Ring 1 stable surface"
                            .to_owned(),
                    ),
                )
            }
        }
        ActiveCalRing::Ring2RustcPublicMir => {
            if rustc_public_available {
                (ActiveCalRing::Ring2RustcPublicMir, None)
            } else {
                (
                    ActiveCalRing::Ring1StableSurface,
                    Some(
                        "Ring 2 rustc_public MIR unavailable; downgraded to Ring 1 stable surface"
                            .to_owned(),
                    ),
                )
            }
        }
        ActiveCalRing::Ring1StableSurface => (ActiveCalRing::Ring1StableSurface, None),
    }
}

/// Workspace check report enriched with borrow loan graphs and ranked repair candidates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckReportV1 {
    /// Effective CAL ring used to produce this report.
    pub active_ring: ActiveCalRing,
    /// Explanation if the requested ring degraded to a lower ring.
    pub degradation_reason: Option<String>,
    /// Name/version label of the `omni-rust-up`-resolved toolchain used.
    pub toolchain_used: String,
    /// `true` when `cargo check` exited cleanly with zero error diagnostics.
    pub passed: bool,
    /// Normalized compiler diagnostics emitted during checking.
    pub diagnostics: Vec<CompilerDiagnosticV1>,
    /// Borrow/lifetime loan graphs extracted from supported borrow errors.
    pub borrow_graphs: Vec<BorrowLoanGraphV1>,
    /// Ranked repair candidates keyed by borrow error code (`(error_code, candidates)`).
    pub repairs_by_error: Vec<(String, Vec<BorrowRepairCandidateV1>)>,
}

/// Runs `cargo check --message-format=json` on `workspace_root` using the
/// `omni-rust-up`-resolved toolchain (immune to `$PATH` shadowing) and enriches all
/// supported borrow/lifetime errors via `omni-rust-borrow`.
pub fn check_workspace(
    workspace_root: &Path,
    requested_msrv: Option<RustVersion>,
) -> Result<CheckReportV1, CompilerError> {
    let resolved = resolve_for_workspace(workspace_root, requested_msrv)?;
    let (active_ring, degradation_reason) =
        select_cal_ring(ActiveCalRing::Ring3PrivateShim, false, false);

    let mut spec = CommandSpec::new(
        resolved.cargo_path.to_string_lossy().into_owned(),
        ["check", "--message-format=json"],
    );
    spec.cwd = Some(workspace_root.to_path_buf());
    spec.env_set = resolved
        .env_overrides
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    spec.timeout_ms = 180_000;
    spec.max_output_bytes = 16 * 1024 * 1024;

    let runner = OsProcessRunner::new();
    let out = runner.run(&spec)?;
    if out.timed_out {
        return Err(CompilerError::CommandFailed {
            program: resolved.cargo_path.display().to_string(),
            status: None,
            stderr: format!("cargo check timed out after {} ms", spec.timeout_ms),
        });
    }

    let stdout = out.stdout_lossy();
    let mut diagnostics = parse_rustc_json_diagnostics(&stdout);
    if diagnostics.is_empty() {
        let stderr = out.stderr_lossy();
        let from_stderr = parse_rustc_json_diagnostics(&stderr);
        if !from_stderr.is_empty() {
            diagnostics = from_stderr;
        }
    }

    let borrow_graphs = extract_borrow_loan_graphs(&diagnostics);
    let mut repairs_by_error = Vec::with_capacity(borrow_graphs.len());
    for graph in &borrow_graphs {
        let src = graph
            .conflict_span
            .as_ref()
            .and_then(|span| fs::read_to_string(workspace_root.join(&span.file)).ok());
        let candidates = rank_repairs(graph, src.as_deref());
        repairs_by_error.push((graph.error_code.clone(), candidates));
    }

    let has_errors = diagnostics.iter().any(|d| d.level == "error");
    let passed = out.success() && !has_errors;
    let toolchain_used = match &resolved.rustc_version_string {
        Some(ver) => format!("{} ({ver})", resolved.toolchain_name),
        None => resolved.toolchain_name,
    };

    Ok(CheckReportV1 {
        active_ring,
        degradation_reason,
        toolchain_used,
        passed,
        diagnostics,
        borrow_graphs,
        repairs_by_error,
    })
}

/// Compiles a standalone Rust source file with `rustc --emit=mir` using the
/// `omni-rust-up`-resolved toolchain and parses textual MIR into per-function summaries.
pub fn inspect_mir_file(
    rs_path: &Path,
    edition: Edition,
    requested_msrv: Option<RustVersion>,
) -> Result<Vec<MirFunctionSummaryV1>, CompilerError> {
    if !rs_path.is_file() {
        return Err(CompilerError::InvalidInput {
            reason: format!("source file does not exist: {}", rs_path.display()),
        });
    }

    let lookup_root = rs_path.parent().unwrap_or_else(|| Path::new("."));
    let resolved = resolve_for_workspace(lookup_root, requested_msrv)?;
    let tmp = tempfile::tempdir().map_err(|err| CompilerError::Io {
        path: "tempdir".to_owned(),
        message: err.to_string(),
    })?;
    let mir_path = tmp.path().join("output.mir");

    let mut spec = CommandSpec::new(
        resolved.rustc_path.to_string_lossy().into_owned(),
        [
            "--edition".to_owned(),
            edition.as_str().to_owned(),
            "--crate-type=lib".to_owned(),
            "--emit=mir".to_owned(),
            "-o".to_owned(),
            mir_path.display().to_string(),
            rs_path.display().to_string(),
        ],
    );
    spec.env_set = resolved
        .env_overrides
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    spec.timeout_ms = 60_000;
    spec.max_output_bytes = 16 * 1024 * 1024;

    let runner = OsProcessRunner::new();
    let out = runner.run(&spec)?;
    if out.timed_out || !out.success() {
        return Err(CompilerError::CommandFailed {
            program: resolved.rustc_path.display().to_string(),
            status: out.exit_code,
            stderr: out.stderr_lossy(),
        });
    }

    let mir_text = fs::read_to_string(&mir_path).map_err(|err| CompilerError::Io {
        path: mir_path.display().to_string(),
        message: err.to_string(),
    })?;

    let mut summaries = parse_textual_mir(&mir_text);
    for summary in &mut summaries {
        enrich_alloc_sites(summary);
    }
    Ok(summaries)
}

fn enrich_alloc_sites(summary: &mut MirFunctionSummaryV1) {
    for callee in &summary.calls {
        let is_std_alloc_call = (callee.starts_with("Box::") && callee.ends_with("::new"))
            || (callee.starts_with("Vec::")
                && (callee.ends_with("::with_capacity")
                    || callee.ends_with("::push")
                    || callee.ends_with("::reserve")
                    || callee.ends_with("::extend")))
            || (callee.starts_with("String::")
                && (callee.ends_with("::from")
                    || callee.ends_with("::with_capacity")
                    || callee.ends_with("::push_str")))
            || callee.contains("ToString::to_string")
            || callee.contains("alloc::alloc")
            || callee.contains("exchange_malloc")
            || callee.contains("__rust_alloc");
        if is_std_alloc_call && !summary.alloc_sites.contains(callee) {
            summary.alloc_sites.push(callee.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_cal_ring_degrades_gracefully() {
        let (ring, reason) = select_cal_ring(ActiveCalRing::Ring3PrivateShim, true, true);
        assert_eq!(ring, ActiveCalRing::Ring3PrivateShim);
        assert!(reason.is_none());

        let (ring, reason) = select_cal_ring(ActiveCalRing::Ring3PrivateShim, false, true);
        assert_eq!(ring, ActiveCalRing::Ring2RustcPublicMir);
        assert!(reason.as_deref().is_some_and(|r| r.contains("Ring 2")));

        let (ring, reason) = select_cal_ring(ActiveCalRing::Ring3PrivateShim, false, false);
        assert_eq!(ring, ActiveCalRing::Ring1StableSurface);
        assert!(reason.as_deref().is_some_and(|r| r.contains("Ring 1")));

        let (ring, reason) = select_cal_ring(ActiveCalRing::Ring2RustcPublicMir, false, false);
        assert_eq!(ring, ActiveCalRing::Ring1StableSurface);
        assert!(reason.is_some());

        let (ring, reason) = select_cal_ring(ActiveCalRing::Ring1StableSurface, false, false);
        assert_eq!(ring, ActiveCalRing::Ring1StableSurface);
        assert!(reason.is_none());
    }
}

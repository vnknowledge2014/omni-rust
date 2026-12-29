//! Omni-Rust Ring 3: toolchain resolver, host doctor, watchdog matrix, and Upstream Inbox.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use omni_rust_ports::PortError;
use thiserror::Error;

pub mod doctor;
pub mod resolver;
pub mod upstream;
pub mod watchdog;

pub use doctor::{DoctorReportV1, run_doctor};
pub use resolver::{
    CompanionToolEntry, InstalledToolchain, LlvmToolEntry, PathBinaryEntry, PathShadowReport,
    ResolvedToolchain, WorkspaceManifestHints, detect_path_shadowing, discover_companion_tools,
    discover_llvm_tools, find_llvm_tool, find_rustup_bin, list_installed_targets,
    list_installed_toolchains, parse_workspace_hints, resolve_for_channel, resolve_for_workspace,
    rustup_which, scan_path_binaries, sha256_file_hex,
};
pub use upstream::{
    AI_POLICY_REFERENCE, AUTO_SUBMIT_FORBIDDEN, ReductionResult, package_upstream_draft,
    reduce_rust_source, reject_auto_submit,
};
pub use watchdog::{
    ChangelogDeltaV1, ChangelogRecipeV1, CompatibilityEntryV1, CompatibilityMatrixReportV1,
    run_matrix, watch_version_delta, watch_version_delta_for_edition,
};

/// Errors returned by `omni-rust-up` toolchain discovery, doctor, watchdog, and upstream packaging.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OmniRustUpError {
    /// Underlying Ring 1 port error (I/O, process spawn, timeout).
    #[error(transparent)]
    Port(#[from] PortError),
    /// Filesystem I/O failure outside a port adapter.
    #[error("I/O error ({path}): {message}")]
    Io {
        /// Path associated with the failure.
        path: String,
        /// OS error detail.
        message: String,
    },
    /// Failed to parse a Cargo or rust-toolchain manifest.
    #[error("failed to parse manifest '{path}': {message}")]
    ParseManifest {
        /// Manifest path.
        path: String,
        /// Parser error message.
        message: String,
    },
    /// JSON serialization or deserialization error.
    #[error("JSON error: {message}")]
    Json {
        /// Serialized error text.
        message: String,
    },
    /// No usable Rust toolchain could be discovered or matched.
    #[error("no matching Rust toolchain found: {reason}")]
    NoToolchainFound {
        /// Explanation of why resolution failed.
        reason: String,
    },
    /// Automated upstream submission is strictly prohibited by policy.
    #[error("automated upstream submission is forbidden under {policy}")]
    AutoSubmitForbidden {
        /// Governing upstream contribution policy identifier.
        policy: &'static str,
    },
    /// Caller supplied invalid or empty input.
    #[error("invalid input: {reason}")]
    InvalidInput {
        /// Explanation of why input was rejected.
        reason: String,
    },
    /// External command exited unsuccessfully.
    #[error("command '{program}' failed (exit {status:?}): {stderr}")]
    CommandFailed {
        /// Executable path or name.
        program: String,
        /// Process exit code, if exited normally.
        status: Option<i32>,
        /// Captured stderr text.
        stderr: String,
    },
}

impl From<serde_json::Error> for OmniRustUpError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json {
            message: err.to_string(),
        }
    }
}

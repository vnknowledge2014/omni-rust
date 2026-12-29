//! Omni-Rust Ring 3: CAL 3-ring compiler orchestrator, warm `rust-analyzer` LSP daemon,
//! speculative overlay evaluator, type layout inspector, and crate blast-radius planner.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use omni_rust_borrow::BorrowError;
use omni_rust_ports::PortError;
use omni_rust_up::OmniRustUpError;
use thiserror::Error;

pub mod cal;
pub mod impact;
pub mod layout;
pub mod lsp_daemon;
pub mod speculate;

pub use cal::{ActiveCalRing, CheckReportV1, check_workspace, inspect_mir_file, select_cal_ring};
pub use impact::{ImpactPlanV1, plan_impact};
pub use layout::{inspect_type_layouts, parse_print_type_sizes_output};
pub use lsp_daemon::{LspSession, find_rust_analyzer, path_to_file_uri};
pub use speculate::{PatchProposal, speculate_patches};

/// Errors returned by `omni-rust-compiler` operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CompilerError {
    /// Underlying toolchain resolution error from `omni-rust-up`.
    #[error(transparent)]
    Toolchain(#[from] OmniRustUpError),
    /// Underlying Ring 1 process or I/O port error.
    #[error(transparent)]
    Port(#[from] PortError),
    /// Underlying `omni-rust-borrow` diagnostic or MIR parsing error.
    #[error(transparent)]
    Borrow(#[from] BorrowError),
    /// Filesystem I/O failure.
    #[error("I/O error ({path}): {message}")]
    Io {
        /// Filesystem path associated with the error.
        path: String,
        /// OS error detail.
        message: String,
    },
    /// JSON serialization or deserialization failure.
    #[error("JSON error: {message}")]
    Json {
        /// Error detail.
        message: String,
    },
    /// External compiler or Cargo command exited unsuccessfully.
    #[error("command '{program}' failed (exit {status:?}): {stderr}")]
    CommandFailed {
        /// Executable path or name.
        program: String,
        /// Exit status code if terminated normally.
        status: Option<i32>,
        /// Captured stderr output.
        stderr: String,
    },
    /// LSP JSON-RPC protocol or transport error.
    #[error("LSP protocol error: {message}")]
    LspProtocol {
        /// Error detail.
        message: String,
    },
    /// `rust-analyzer` binary could not be located or started.
    #[error("LSP server unavailable: {reason}")]
    LspUnavailable {
        /// Explanation of why `rust-analyzer` is unavailable.
        reason: String,
    },
    /// Caller supplied invalid input.
    #[error("invalid input: {reason}")]
    InvalidInput {
        /// Explanation of why the input was rejected.
        reason: String,
    },
}

impl From<serde_json::Error> for CompilerError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json {
            message: err.to_string(),
        }
    }
}

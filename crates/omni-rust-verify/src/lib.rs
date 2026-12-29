//! Omni-Rust Ring 3: L0-L3 verification ladder, `rust-anything`/REA differential oracle,
//! and W3C VC v2.0 signed verification receipt builder.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use omni_rust_core::receipt::ReceiptError;
use omni_rust_ports::PortError;
use thiserror::Error;

pub mod ladder;
pub mod port_oracle;
pub mod receipt_builder;

pub use ladder::{LadderReportV1, run_verification_ladder};
pub use port_oracle::{
    BinarySymbolSummaryV1, BranchKind, BranchMapV1, BranchPointV1, DifferentialCaseResultV1,
    DifferentialParityReportV1, SelftestBugResultV1, SelftestReportV1, extract_static_branches,
    run_js_or_python_parity_check, run_rust_anything_selftest,
    run_rust_anything_selftest_with_only,
};
pub use receipt_builder::{
    ReceiptSummaryCounts, SignedReceiptBundleV1, build_and_sign_receipt, build_and_sign_receipt_at,
    is_receipt_tamper_error, read_receipt_counts, verify_receipt_offline,
};

/// Errors produced by `omni-rust-verify` verification ladder, oracle checks, and receipt signing.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VerifyError {
    /// Caller supplied invalid, empty, or unsupported input.
    #[error("invalid verification input: {0}")]
    InvalidInput(String),
    /// Required external tool or runtime was not found on the host.
    #[error("required tool '{tool}' is missing: {hint}")]
    ToolMissing {
        /// Missing executable name.
        tool: String,
        /// Actionable installation guidance.
        hint: String,
    },
    /// Underlying Ring 1 port error (I/O, spawn, timeout).
    #[error(transparent)]
    Port(#[from] PortError),
    /// Filesystem I/O failure.
    #[error("I/O error ({path}): {message}")]
    Io {
        /// Path associated with the failure.
        path: String,
        /// Error detail message.
        message: String,
    },
    /// External subprocess failed or timed out unexpectedly.
    #[error("command '{program}' failed (exit={exit_code:?}, timed_out={timed_out}): {stderr}")]
    CommandFailed {
        /// Program name or path.
        program: String,
        /// Process exit code if exited normally.
        exit_code: Option<i32>,
        /// `true` if the command exceeded its timeout.
        timed_out: bool,
        /// Captured stderr/stdout diagnostic snippet.
        stderr: String,
    },
    /// JSON serialization or deserialization failure.
    #[error("JSON error: {0}")]
    Json(String),
    /// Cryptographic receipt signing or verification error.
    #[error(transparent)]
    Receipt(#[from] ReceiptError),
    /// Failed to parse external oracle output.
    #[error("failed to parse {kind} output: {message}")]
    ParseOutput {
        /// Output format or tool name.
        kind: &'static str,
        /// Parse failure detail.
        message: String,
    },
}

impl From<serde_json::Error> for VerifyError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err.to_string())
    }
}

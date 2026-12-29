//! Omni-Rust Ring 3: multi-arch `llvm-mca` silicon twin and empirical micro-spike arena.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use thiserror::Error;

pub mod mca;
pub mod spike;

pub use mca::{
    McaRequest, analyze_symbol_mca, extract_symbol_instructions, inspect_multi_arch,
    parse_llvm_mca_json,
};
pub use spike::{MicroSpikeSpec, run_micro_spike};

/// Errors returned by `omni-rust-silicon` modeling and micro-spike execution.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SiliconError {
    /// Invalid or empty caller-supplied request field.
    #[error("invalid silicon request: {reason}")]
    InvalidRequest {
        /// Explanation of the invalid input.
        reason: String,
    },
    /// Required external tool (such as `llvm-mca` or `rustc`) was not found.
    #[error("required tool '{tool}' is not available: {hint}")]
    ToolMissing {
        /// Missing executable name.
        tool: String,
        /// Remediation or installation hint.
        hint: String,
    },
    /// Toolchain resolution via `omni-rust-up` failed.
    #[error("toolchain resolution failed: {message}")]
    Toolchain {
        /// Underlying resolver error text.
        message: String,
    },
    /// A subprocess (`rustc`, `cargo`, `llvm-mca`, or spike harness) failed or timed out.
    #[error("command '{program}' failed (exit={exit_code:?}, timed_out={timed_out}): {stderr}")]
    CommandFailed {
        /// Program name or path.
        program: String,
        /// Process exit code, if exited normally.
        exit_code: Option<i32>,
        /// `true` if the subprocess hit its timeout.
        timed_out: bool,
        /// Captured stderr (or stdout fallback) snippet.
        stderr: String,
    },
    /// Filesystem or temp-directory I/O failure.
    #[error("I/O error{}: {message}", path.as_deref().map(|p| format!(" ({p})")).unwrap_or_default())]
    Io {
        /// Optional path associated with the error.
        path: Option<String>,
        /// OS error detail.
        message: String,
    },
    /// Requested symbol label was not found in the emitted assembly.
    #[error("symbol '{symbol}' was not found in assembly output")]
    SymbolNotFound {
        /// Unmangled symbol name that was searched.
        symbol: String,
    },
    /// Symbol was found in assembly output, but contained zero instruction lines after stripping directives.
    #[error("symbol '{symbol}' contained no analyzable instructions")]
    SymbolEmpty {
        /// Symbol name whose extracted body was empty.
        symbol: String,
    },
    /// Failed to parse `llvm-mca -json` or micro-spike harness JSON output.
    #[error("failed to parse {kind} output: {message}")]
    ParseOutput {
        /// Format or payload kind being parsed.
        kind: &'static str,
        /// Parse error description.
        message: String,
    },
}

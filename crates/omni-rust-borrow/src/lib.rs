//! Omni-Rust Ring 2: structured borrow-checker loan graphs, repairs, and MIR analysis.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use thiserror::Error;

pub mod loan_graph;
pub mod mir;
pub mod repair;

pub use loan_graph::{
    SUPPORTED_BORROW_CODES, extract_borrow_loan_graphs, is_supported_borrow_code,
    parse_rustc_json_diagnostics,
};
pub use mir::{parse_rustc_public_json, parse_textual_mir};
pub use repair::rank_repairs;

/// Errors returned by `omni-rust-borrow` parsers and analyzers.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BorrowError {
    /// Failed to parse or validate a `rustc_public` MIR JSON payload.
    #[error("invalid MIR JSON: {0}")]
    InvalidMirJson(String),
}

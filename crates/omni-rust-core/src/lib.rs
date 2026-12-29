//! Omni-Rust Ring 0: pure schemas, hardware detection, version catalog, and VC receipts.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod hardware;
pub mod receipt;
pub mod schema;
pub mod version_catalog;

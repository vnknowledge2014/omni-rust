//! Omni-Rust Ring 2: Constraint-first architecture router, playbooks, and Design-as-Lints.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod linter;
pub mod playbooks;
pub mod router;

pub use linter::{
    ArchitectError, LintSummary, lint_cargo_toml, lint_source, lint_workspace, summarize_findings,
};
pub use playbooks::{PlaybookEntry, all_playbooks, lookup_playbook};
pub use router::evaluate;

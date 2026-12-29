//! Omni-Rust Ring 2: deterministic simulation testing kernel and reference WAL fixture.
//!
//! Provides a seeded virtual clock ([`sim::SimClock`]), fault-injecting network
//! ([`sim::SimNet`]), crashable in-memory filesystem with torn-write injection
//! ([`sim::SimFs`]), BLAKE3-digested event traces ([`sim::DstTrace`]), and a
//! reference WAL key-value store ([`demo_wal`]).
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod demo_wal;
pub mod sim;

pub use demo_wal::{WalFaultFlags, WalFrame, WalNode, WalRpc, run_wal_scenario};
pub use sim::{
    CrashReport, DstEvent, DstRunResult, DstSummary, DstTrace, NetConfig, NetEnvelope, SendOutcome,
    SimClock, SimFs, SimFsError, SimNet, rng_from_seed, run_dst_suite,
};

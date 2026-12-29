//! Gate G4 / H4 integration test: 500-seed deterministic simulation fault audit.
#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;

use omni_rust_dst::{WalFaultFlags, run_dst_suite, run_wal_scenario};
use serde::Serialize;

const SEED_START: u64 = 1;
const SEED_COUNT: u64 = 500;

#[derive(Debug, Serialize)]
struct G4EvidenceReport {
    gate: &'static str,
    seed_start: u64,
    seeds_per_suite: u64,
    buggy_skip_fsync_failures: u64,
    buggy_first_failing_seed: u64,
    buggy_first_failure_reason: Option<String>,
    replay_digest_run_1: String,
    replay_digest_run_2: String,
    replay_bit_exact_match: bool,
    buggy_unordered_net_failures: u64,
    buggy_unordered_first_failing_seed: Option<u64>,
    fixed_failures: u64,
    fixed_suite_blake3_digest: String,
    passed: bool,
}

#[test]
fn g4_dst_500_seed_fault_audit_and_replay_determinism() {
    let buggy_fsync_flags = WalFaultFlags {
        bug_skip_fsync_before_ack: true,
        bug_unordered_net_apply: false,
    };
    let buggy_summary = run_dst_suite(SEED_START, SEED_COUNT, |seed| {
        run_wal_scenario(seed, buggy_fsync_flags)
    });

    assert_eq!(buggy_summary.seeds_run, SEED_COUNT);
    assert!(
        buggy_summary.failures >= 1,
        "expected buggy WAL (skip fsync before ack) to fail on at least 1 of {SEED_COUNT} seeds"
    );

    let first_seed = buggy_summary
        .first_failing_seed
        .expect("failing suite must report first_failing_seed");

    // Replay the exact failing seed twice independently and verify bit-exact BLAKE3 digest.
    let replay_1 = run_wal_scenario(first_seed, buggy_fsync_flags);
    let replay_2 = run_wal_scenario(first_seed, buggy_fsync_flags);
    let digest_1 = replay_1.trace.blake3_digest();
    let digest_2 = replay_2.trace.blake3_digest();

    assert!(replay_1.failure.is_some());
    assert_eq!(replay_1.failure, replay_2.failure);
    assert_eq!(
        digest_1, digest_2,
        "replay digests must be bit-exact identical"
    );
    assert_eq!(
        digest_1, buggy_summary.trace_hash,
        "replayed digest must match suite trace_hash for first_failing_seed"
    );

    // Also confirm the network-reordering fault injector catches stale out-of-order applies.
    let buggy_unordered_flags = WalFaultFlags {
        bug_skip_fsync_before_ack: false,
        bug_unordered_net_apply: true,
    };
    let unordered_summary = run_dst_suite(SEED_START, SEED_COUNT, |seed| {
        run_wal_scenario(seed, buggy_unordered_flags)
    });
    assert!(
        unordered_summary.failures >= 1,
        "expected buggy WAL (unordered net apply) to fail on at least 1 of {SEED_COUNT} seeds"
    );

    // Fixed WAL must pass 500/500 seeds with 0 failures.
    let fixed_flags = WalFaultFlags {
        bug_skip_fsync_before_ack: false,
        bug_unordered_net_apply: false,
    };
    let fixed_summary = run_dst_suite(SEED_START, SEED_COUNT, |seed| {
        run_wal_scenario(seed, fixed_flags)
    });
    assert_eq!(fixed_summary.seeds_run, SEED_COUNT);
    assert_eq!(
        fixed_summary.failures,
        0,
        "fixed WAL failed on seed {:?}: {:?}",
        fixed_summary.first_failing_seed,
        fixed_summary.failing_events.last()
    );
    assert_eq!(fixed_summary.first_failing_seed, None);

    // Verify fixed suite digest is also deterministic across an independent run.
    let fixed_replay_summary = run_dst_suite(SEED_START, SEED_COUNT, |seed| {
        run_wal_scenario(seed, fixed_flags)
    });
    assert_eq!(fixed_summary.trace_hash, fixed_replay_summary.trace_hash);

    let report = G4EvidenceReport {
        gate: "G4_DST_500_SEEDS",
        seed_start: SEED_START,
        seeds_per_suite: SEED_COUNT,
        buggy_skip_fsync_failures: buggy_summary.failures,
        buggy_first_failing_seed: first_seed,
        buggy_first_failure_reason: replay_1.failure,
        replay_digest_run_1: digest_1.clone(),
        replay_digest_run_2: digest_2,
        replay_bit_exact_match: true,
        buggy_unordered_net_failures: unordered_summary.failures,
        buggy_unordered_first_failing_seed: unordered_summary.first_failing_seed,
        fixed_failures: fixed_summary.failures,
        fixed_suite_blake3_digest: fixed_summary.trace_hash,
        passed: true,
    };

    let evidence_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/audit/evidence/g4_dst_500seeds.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).expect("failed to create docs/audit/evidence directory");
    }
    let json = serde_json::to_string_pretty(&report).expect("failed to serialize G4 evidence");
    fs::write(&evidence_path, format!("{json}\n")).expect("failed to write G4 evidence JSON");
}

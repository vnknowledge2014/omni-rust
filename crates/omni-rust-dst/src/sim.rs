//! Deterministic simulation kernel: virtual clock, fault-injecting network,
//! crashable in-memory filesystem, structured event trace, and BLAKE3 digests.

use std::collections::{BTreeMap, BTreeSet};

use omni_rust_ports::ClockPort;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors raised by simulated filesystem operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SimFsError {
    /// Requested file path does not exist in the simulated filesystem.
    #[error("simulated file not found: {0}")]
    NotFound(String),
}

/// Monotonic virtual clock measured in nanoseconds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimClock {
    now_ns: u64,
}

impl SimClock {
    /// Creates a clock starting at `initial_ns`.
    #[must_use]
    pub const fn new(initial_ns: u64) -> Self {
        Self { now_ns: initial_ns }
    }

    /// Returns the current virtual timestamp in nanoseconds.
    #[must_use]
    pub const fn now_ns(&self) -> u64 {
        self.now_ns
    }

    /// Advances the clock by `delta_ns` (saturating on overflow) and returns
    /// the new virtual timestamp.
    pub const fn advance_ns(&mut self, delta_ns: u64) -> u64 {
        self.now_ns = self.now_ns.saturating_add(delta_ns);
        self.now_ns
    }
}

impl ClockPort for SimClock {
    fn now_unix_ms(&self) -> u64 {
        self.now_ns / 1_000_000
    }

    fn now_rfc3339(&self) -> String {
        let total_secs = self.now_ns / 1_000_000_000;
        let days = (total_secs / 86_400) as i64;
        let secs_of_day = total_secs % 86_400;
        let (year, month, day) = civil_from_days(days);
        let hour = secs_of_day / 3_600;
        let minute = (secs_of_day % 3_600) / 60;
        let second = secs_of_day % 60;
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    }

    fn monotonic_ns(&self) -> u64 {
        self.now_ns
    }
}

/// Howard Hinnant's Euclidean civil-date conversion from Unix epoch day count.
const fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Fault-injection parameters for [`SimNet`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NetConfig {
    /// Probability `[0.0, 1.0]` that a non-partitioned message is silently dropped.
    pub drop_prob: f64,
    /// Additional random latency spread `[0, reorder_window_ns]` applied to
    /// messages so later messages may overtake earlier ones.
    pub reorder_window_ns: u64,
    /// Minimum one-way network latency in nanoseconds.
    pub min_latency_ns: u64,
    /// Maximum one-way network latency in nanoseconds.
    pub max_latency_ns: u64,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            drop_prob: 0.0,
            reorder_window_ns: 0,
            min_latency_ns: 1_000_000,
            max_latency_ns: 5_000_000,
        }
    }
}

/// Result of attempting to send a message over [`SimNet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendOutcome {
    /// Message was accepted into the network queue and scheduled for `deliver_at_ns`.
    Enqueued {
        /// Unique monotonic envelope identifier.
        id: u64,
        /// Scheduled virtual delivery timestamp in nanoseconds.
        deliver_at_ns: u64,
    },
    /// Message was dropped due to a directed partition edge `(from, to)`.
    DroppedPartition,
    /// Message was dropped due to probabilistic packet loss.
    DroppedLoss,
}

/// Envelope carrying a message in transit across [`SimNet`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetEnvelope<M> {
    /// Monotonic envelope identifier used for deterministic tie-breaking.
    pub id: u64,
    /// Sending node identifier.
    pub from: u32,
    /// Receiving node identifier.
    pub to: u32,
    /// Virtual timestamp when the envelope was sent.
    pub sent_at_ns: u64,
    /// Scheduled virtual timestamp when the envelope becomes deliverable.
    pub deliver_at_ns: u64,
    /// Application payload.
    pub payload: M,
}

/// Deterministic in-memory network with packet loss, reordering, jitter, and
/// asymmetric directed partitions.
#[derive(Debug, Clone)]
pub struct SimNet<M> {
    config: NetConfig,
    partitions: BTreeSet<(u32, u32)>,
    in_flight: Vec<NetEnvelope<M>>,
    next_id: u64,
    dropped_count: u64,
    partition_dropped_count: u64,
}

impl<M> SimNet<M> {
    /// Constructs an empty simulated network with the supplied fault parameters.
    #[must_use]
    pub const fn new(config: NetConfig) -> Self {
        Self {
            config,
            partitions: BTreeSet::new(),
            in_flight: Vec::new(),
            next_id: 1,
            dropped_count: 0,
            partition_dropped_count: 0,
        }
    }

    /// Returns the active network fault configuration.
    #[must_use]
    pub const fn config(&self) -> NetConfig {
        self.config
    }

    /// Blocks or unblocks directed traffic from node `from` to node `to`.
    ///
    /// Partition edges are directional so asymmetric partitions (`A -> B` blocked,
    /// `B -> A` open) are naturally expressible.
    pub fn set_partition(&mut self, from: u32, to: u32, blocked: bool) {
        if blocked {
            self.partitions.insert((from, to));
        } else {
            self.partitions.remove(&(from, to));
        }
    }

    /// Returns `true` if directed traffic `from -> to` is currently blocked.
    #[must_use]
    pub fn is_partitioned(&self, from: u32, to: u32) -> bool {
        self.partitions.contains(&(from, to))
    }

    /// Removes all active partition rules.
    pub fn heal_all_partitions(&mut self) {
        self.partitions.clear();
    }

    /// Returns the number of currently active directed partition edges.
    #[must_use]
    pub fn partition_count(&self) -> usize {
        self.partitions.len()
    }

    /// Returns the total count of packets dropped by random loss.
    #[must_use]
    pub const fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    /// Returns the total count of packets dropped by active partitions.
    #[must_use]
    pub const fn partition_dropped_count(&self) -> u64 {
        self.partition_dropped_count
    }

    /// Returns the number of envelopes still in transit.
    #[must_use]
    pub const fn in_flight_len(&self) -> usize {
        self.in_flight.len()
    }

    /// Enqueues a message or drops it according to active partitions and RNG-driven loss.
    pub fn send(
        &mut self,
        from: u32,
        to: u32,
        payload: M,
        now_ns: u64,
        rng: &mut ChaCha8Rng,
    ) -> SendOutcome {
        if self.is_partitioned(from, to) {
            self.partition_dropped_count = self.partition_dropped_count.saturating_add(1);
            return SendOutcome::DroppedPartition;
        }

        let drop_prob = self.config.drop_prob.clamp(0.0, 1.0);
        if drop_prob > 0.0 && rng.gen_bool(drop_prob) {
            self.dropped_count = self.dropped_count.saturating_add(1);
            return SendOutcome::DroppedLoss;
        }

        let min_lat = self.config.min_latency_ns;
        let max_lat = self.config.max_latency_ns.max(min_lat);
        let base_latency = if min_lat == max_lat {
            min_lat
        } else {
            rng.gen_range(min_lat..=max_lat)
        };
        let reorder_jitter = if self.config.reorder_window_ns > 0 {
            rng.gen_range(0..=self.config.reorder_window_ns)
        } else {
            0
        };
        let deliver_at_ns = now_ns
            .saturating_add(base_latency)
            .saturating_add(reorder_jitter);

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);

        self.in_flight.push(NetEnvelope {
            id,
            from,
            to,
            sent_at_ns: now_ns,
            deliver_at_ns,
            payload,
        });
        SendOutcome::Enqueued { id, deliver_at_ns }
    }

    /// Returns all envelopes scheduled at or before `now_ns`, sorted
    /// deterministically by `(deliver_at_ns, id)`.
    pub fn deliver_ready(&mut self, now_ns: u64) -> Vec<NetEnvelope<M>> {
        let mut ready = Vec::new();
        let mut remaining = Vec::with_capacity(self.in_flight.len());
        for env in self.in_flight.drain(..) {
            if env.deliver_at_ns <= now_ns {
                ready.push(env);
            } else {
                remaining.push(env);
            }
        }
        self.in_flight = remaining;
        ready.sort_by_key(|env| (env.deliver_at_ns, env.id));
        ready
    }

    /// Drains all in-flight envelopes regardless of timestamp, sorted
    /// deterministically by `(deliver_at_ns, id)`.
    pub fn drain_all(&mut self) -> Vec<NetEnvelope<M>> {
        let mut out = std::mem::take(&mut self.in_flight);
        out.sort_by_key(|env| (env.deliver_at_ns, env.id));
        out
    }

    /// Returns the earliest scheduled delivery timestamp among in-flight messages.
    #[must_use]
    pub fn next_delivery_ns(&self) -> Option<u64> {
        self.in_flight.iter().map(|env| env.deliver_at_ns).min()
    }
}

/// Summary of mutations caused by a simulated power-loss crash.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashReport {
    /// Number of files whose unflushed state changed during the crash.
    pub files_reverted: usize,
    /// Paths that experienced a torn trailing write rather than clean rollback.
    pub torn_files: Vec<String>,
    /// Total un-fsynced bytes discarded across all files.
    pub discarded_bytes: usize,
}

#[derive(Debug, Clone)]
struct SimFile {
    durable: Vec<u8>,
    pending: Vec<u8>,
    /// Byte lengths of sequential unflushed append blocks beyond `durable.len()`,
    /// or `None` when the file was overwritten in place without append tracking.
    last_unflushed_block_start: Option<usize>,
    dirty: bool,
}

impl SimFile {
    fn new_empty() -> Self {
        Self {
            durable: Vec::new(),
            pending: Vec::new(),
            last_unflushed_block_start: None,
            dirty: false,
        }
    }
}

/// Deterministic in-memory filesystem separating volatile writes from durable
/// `fsync` state and supporting power-loss crash + torn-write injection.
#[derive(Debug, Default, Clone)]
pub struct SimFs {
    files: BTreeMap<String, SimFile>,
}

impl SimFs {
    /// Creates an empty simulated filesystem.
    #[must_use]
    pub fn new() -> Self {
        Self {
            files: BTreeMap::new(),
        }
    }

    /// Replaces `path` in volatile memory without persisting it to durable state.
    pub fn write_unflushed(&mut self, path: &str, bytes: &[u8]) {
        let entry = self
            .files
            .entry(path.to_owned())
            .or_insert_with(SimFile::new_empty);
        entry.pending.clear();
        entry.pending.extend_from_slice(bytes);
        entry.last_unflushed_block_start = Some(0);
        entry.dirty = true;
    }

    /// Appends `bytes` to `path` in volatile memory without persisting it.
    pub fn append_unflushed(&mut self, path: &str, bytes: &[u8]) {
        let entry = self
            .files
            .entry(path.to_owned())
            .or_insert_with(SimFile::new_empty);
        let start = entry.pending.len();
        entry.pending.extend_from_slice(bytes);
        entry.last_unflushed_block_start = Some(start);
        entry.dirty = true;
    }

    /// Flushes all pending volatile writes for `path` into durable storage.
    pub fn fsync(&mut self, path: &str) -> Result<(), SimFsError> {
        let entry = self
            .files
            .get_mut(path)
            .ok_or_else(|| SimFsError::NotFound(path.to_owned()))?;
        entry.durable.clone_from(&entry.pending);
        entry.last_unflushed_block_start = None;
        entry.dirty = false;
        Ok(())
    }

    /// Flushes all dirty files into durable storage in deterministic path order.
    pub fn fsync_all(&mut self) {
        for entry in self.files.values_mut() {
            if entry.dirty {
                entry.durable.clone_from(&entry.pending);
                entry.last_unflushed_block_start = None;
                entry.dirty = false;
            }
        }
    }

    /// Reads the currently visible bytes of `path` (including unflushed writes).
    #[must_use]
    pub fn read(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(|f| f.pending.as_slice())
    }

    /// Returns `true` if `path` exists in the simulated filesystem.
    #[must_use]
    pub fn exists(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    /// Returns `true` if `path` has un-fsynced modifications.
    #[must_use]
    pub fn is_dirty(&self, path: &str) -> bool {
        self.files.get(path).is_some_and(|f| f.dirty)
    }

    /// Simulates an instant power loss that discards all un-fsynced writes.
    pub fn power_loss_crash(&mut self) -> CrashReport {
        let mut report = CrashReport::default();
        let mut empty_unfsynced = Vec::new();
        for (path, file) in &mut self.files {
            if file.dirty {
                let discarded = file.pending.len().saturating_sub(file.durable.len());
                report.files_reverted = report.files_reverted.saturating_add(1);
                report.discarded_bytes = report.discarded_bytes.saturating_add(discarded);
                file.pending.clone_from(&file.durable);
                file.last_unflushed_block_start = None;
                file.dirty = false;
                if file.durable.is_empty() {
                    empty_unfsynced.push(path.clone());
                }
            }
        }
        for path in empty_unfsynced {
            self.files.remove(&path);
        }
        report
    }

    /// Simulates a power-loss crash that discards un-fsynced writes and, with
    /// probability `tear_prob`, leaves a truncated prefix of the last unflushed
    /// block to model torn writes.
    pub fn power_loss_crash_with_torn(
        &mut self,
        rng: &mut ChaCha8Rng,
        tear_prob: f64,
    ) -> CrashReport {
        let prob = tear_prob.clamp(0.0, 1.0);
        let mut report = CrashReport::default();
        let mut empty_unfsynced = Vec::new();

        for (path, file) in &mut self.files {
            if !file.dirty {
                continue;
            }
            let prev_len = file.pending.len();
            let can_tear = file
                .last_unflushed_block_start
                .is_some_and(|start| start >= file.durable.len() && start < file.pending.len());

            if prob > 0.0 && can_tear && rng.gen_bool(prob) {
                if let Some(block_start) = file.last_unflushed_block_start {
                    let block_len = file.pending.len().saturating_sub(block_start);
                    if block_len > 1 {
                        let torn_prefix = rng.gen_range(1..block_len);
                        let new_len = block_start.saturating_add(torn_prefix);
                        // Persist the torn prefix as the crashed on-disk image so
                        // recovery sees the exact partial bytes written before power loss.
                        file.pending.truncate(new_len);
                        file.durable.clone_from(&file.pending);
                        report.torn_files.push(path.clone());
                    } else {
                        file.pending.clone_from(&file.durable);
                    }
                }
            } else {
                file.pending.clone_from(&file.durable);
            }

            let discarded = prev_len.saturating_sub(file.pending.len());
            report.files_reverted = report.files_reverted.saturating_add(1);
            report.discarded_bytes = report.discarded_bytes.saturating_add(discarded);
            file.last_unflushed_block_start = None;
            file.dirty = false;

            if file.durable.is_empty() {
                empty_unfsynced.push(path.clone());
            }
        }

        for path in empty_unfsynced {
            self.files.remove(&path);
        }
        report
    }

    /// Truncates `path` to `new_len` bytes in volatile memory (used during WAL recovery).
    pub fn truncate_unflushed(&mut self, path: &str, new_len: usize) -> Result<(), SimFsError> {
        let entry = self
            .files
            .get_mut(path)
            .ok_or_else(|| SimFsError::NotFound(path.to_owned()))?;
        if new_len < entry.pending.len() {
            entry.pending.truncate(new_len);
            entry.last_unflushed_block_start = None;
            entry.dirty = true;
        }
        Ok(())
    }
}

/// Structured event recorded during a deterministic simulation run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DstEvent {
    /// Zero-based sequential event index inside the trace.
    pub seq: u64,
    /// Virtual timestamp at which the event occurred.
    pub time_ns: u64,
    /// Machine-readable event category.
    pub kind: String,
    /// Deterministic detail payload describing the event.
    pub detail: String,
}

/// Ordered event trace with deterministic BLAKE3 digest computation.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DstTrace {
    events: Vec<DstEvent>,
}

impl DstTrace {
    /// Creates an empty trace.
    #[must_use]
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    /// Appends an event at `time_ns`.
    pub fn record(&mut self, time_ns: u64, kind: impl Into<String>, detail: impl Into<String>) {
        let seq = self.events.len() as u64;
        self.events.push(DstEvent {
            seq,
            time_ns,
            kind: kind.into(),
            detail: detail.into(),
        });
    }

    /// Returns all recorded events in chronological sequence order.
    #[must_use]
    pub fn events(&self) -> &[DstEvent] {
        &self.events
    }

    /// Consumes the trace and returns its owned event vector.
    #[must_use]
    pub fn into_events(self) -> Vec<DstEvent> {
        self.events
    }

    /// Computes a canonical length-prefixed BLAKE3 hex digest over every event.
    #[must_use]
    pub fn blake3_digest(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&(self.events.len() as u64).to_le_bytes());
        for ev in &self.events {
            hasher.update(&ev.seq.to_le_bytes());
            hasher.update(&ev.time_ns.to_le_bytes());
            hash_len_prefixed(&mut hasher, ev.kind.as_bytes());
            hash_len_prefixed(&mut hasher, ev.detail.as_bytes());
        }
        hasher.finalize().to_hex().to_string()
    }
}

fn hash_len_prefixed(hasher: &mut blake3::Hasher, bytes: &[u8]) {
    hasher.update(&(bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

/// Outcome returned by a single seeded DST scenario execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DstRunResult {
    /// Complete event trace produced for this seed.
    pub trace: DstTrace,
    /// Optional invariant failure description; `None` means the seed passed.
    pub failure: Option<String>,
}

impl DstRunResult {
    /// Constructs a passing run outcome.
    #[must_use]
    pub const fn pass(trace: DstTrace) -> Self {
        Self {
            trace,
            failure: None,
        }
    }

    /// Constructs a failing run outcome carrying an invariant violation reason.
    #[must_use]
    pub fn fail(trace: DstTrace, reason: impl Into<String>) -> Self {
        Self {
            trace,
            failure: Some(reason.into()),
        }
    }
}

/// Aggregate summary returned by [`run_dst_suite`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DstSummary {
    /// Total number of seeds executed.
    pub seeds_run: u64,
    /// Total number of seeds that violated an invariant.
    pub failures: u64,
    /// First seed that failed, if any.
    pub first_failing_seed: Option<u64>,
    /// BLAKE3 digest of the first failing seed's trace when `failures > 0`,
    /// or the aggregated BLAKE3 digest across all per-seed traces when `failures == 0`.
    pub trace_hash: String,
    /// Events recorded by `first_failing_seed` (empty when all seeds passed).
    pub failing_events: Vec<DstEvent>,
}

/// Constructs a deterministic [`ChaCha8Rng`] seeded solely from `seed`.
#[must_use]
pub fn rng_from_seed(seed: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seed)
}

/// Runs `scenario_fn` deterministically for every seed in `seed_start..seed_start + count`.
pub fn run_dst_suite<F>(seed_start: u64, count: u64, mut scenario_fn: F) -> DstSummary
where
    F: FnMut(u64) -> DstRunResult,
{
    let mut failures = 0u64;
    let mut first_failing_seed = None;
    let mut first_failing_hash = None;
    let mut failing_events = Vec::new();
    let mut suite_hasher = blake3::Hasher::new();

    for offset in 0..count {
        let seed = seed_start.wrapping_add(offset);
        let result = scenario_fn(seed);
        let digest = result.trace.blake3_digest();

        suite_hasher.update(&seed.to_le_bytes());
        hash_len_prefixed(&mut suite_hasher, digest.as_bytes());
        let failed = result.failure.is_some();
        suite_hasher.update(&[u8::from(failed)]);

        if failed {
            failures = failures.saturating_add(1);
            if first_failing_seed.is_none() {
                first_failing_seed = Some(seed);
                first_failing_hash = Some(digest);
                failing_events = result.trace.into_events();
            }
        }
    }

    let trace_hash =
        first_failing_hash.unwrap_or_else(|| suite_hasher.finalize().to_hex().to_string());

    DstSummary {
        seeds_run: count,
        failures,
        first_failing_seed,
        trace_hash,
        failing_events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn clock_is_monotonic_and_saturates() {
        let mut clock = SimClock::new(10);
        assert_eq!(clock.now_ns(), 10);
        assert_eq!(clock.monotonic_ns(), 10);
        assert_eq!(clock.now_rfc3339(), "1970-01-01T00:00:00Z");
        assert_eq!(clock.advance_ns(25), 35);
        assert_eq!(clock.advance_ns(u64::MAX), u64::MAX);
    }

    #[test]
    fn sim_net_respects_asymmetric_partitions_and_reorders() {
        let mut rng = rng_from_seed(42);
        let mut net: SimNet<u32> = SimNet::new(NetConfig {
            drop_prob: 0.0,
            reorder_window_ns: 100,
            min_latency_ns: 10,
            max_latency_ns: 20,
        });
        net.set_partition(1, 2, true);
        assert_eq!(
            net.send(1, 2, 99, 0, &mut rng),
            SendOutcome::DroppedPartition
        );
        assert!(matches!(
            net.send(2, 1, 7, 0, &mut rng),
            SendOutcome::Enqueued { .. }
        ));
        assert_eq!(net.partition_dropped_count(), 1);
        let drained = net.drain_all();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].payload, 7);
    }

    #[test]
    fn sim_fs_discards_unflushed_and_preserves_fsynced() {
        let mut fs = SimFs::new();
        fs.append_unflushed("wal.log", b"durable-");
        fs.fsync("wal.log").unwrap();
        fs.append_unflushed("wal.log", b"volatile");
        fs.write_unflushed("tmp.log", b"ephemeral");

        let report = fs.power_loss_crash();
        assert_eq!(report.files_reverted, 2);
        assert_eq!(
            report.discarded_bytes,
            b"volatile".len() + b"ephemeral".len()
        );
        assert_eq!(fs.read("wal.log"), Some(b"durable-".as_slice()));
        assert!(!fs.exists("tmp.log"));
    }

    #[test]
    fn sim_fs_torn_write_truncates_last_unflushed_block() {
        let mut rng = rng_from_seed(7);
        let mut fs = SimFs::new();
        fs.append_unflushed("wal.log", b"HEADER");
        fs.fsync("wal.log").unwrap();
        fs.append_unflushed("wal.log", b"0123456789ABCDEF");
        let report = fs.power_loss_crash_with_torn(&mut rng, 1.0);
        assert_eq!(report.torn_files, vec!["wal.log".to_owned()]);
        let data = fs.read("wal.log").unwrap();
        assert!(data.starts_with(b"HEADER"));
        assert!(data.len() > b"HEADER".len());
        assert!(data.len() < b"HEADER0123456789ABCDEF".len());
    }

    proptest! {
        #[test]
        fn trace_digest_is_deterministic(seed in any::<u64>()) {
            let build = || {
                let mut rng = rng_from_seed(seed);
                let mut trace = DstTrace::new();
                for i in 0..8u64 {
                    let v: u32 = rand::Rng::r#gen(&mut rng);
                    trace.record(i * 10, "step", format!("v={v}"));
                }
                trace.blake3_digest()
            };
            prop_assert_eq!(build(), build());
        }
    }
}

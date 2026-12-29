//! Reference WAL-backed key-value store used to validate [`crate::sim`] fault
//! injection (power-loss crashes, torn writes, drops, reordering, partitions).

use std::collections::BTreeMap;

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::sim::{
    DstRunResult, DstTrace, NetConfig, SendOutcome, SimClock, SimFs, SimNet, rng_from_seed,
};

const WAL_PATH: &str = "wal.log";
const PRIMARY_NODE: u32 = 1;
const REPLICA_NODE: u32 = 2;
const FRAME_HEADER_LEN: usize = 4 + 8 + 4 + 4; // total_len + seq + key_len + val_len
const FRAME_TAG_LEN: usize = 8; // truncated BLAKE3 authentication tag

/// Toggles deliberate bugs in the reference WAL store so DST can prove both
/// bug detection and fix soundness.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalFaultFlags {
    /// When `true`, the primary acknowledges client writes before calling `fsync`.
    pub bug_skip_fsync_before_ack: bool,
    /// When `true`, the replica applies incoming frames in arrival order instead
    /// of monotonic sequence order, allowing stale overwrites on reordered packets.
    pub bug_unordered_net_apply: bool,
}

/// Checksummed write-ahead log frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalFrame {
    /// Strictly monotonic sequence number assigned by the primary (starting at 1).
    pub seq: u64,
    /// Key mutated by this operation.
    pub key: String,
    /// Value written for `key`.
    pub value: String,
}

impl WalFrame {
    /// Encodes this frame as a length-prefixed binary record protected by an
    /// 8-byte BLAKE3 integrity tag so torn trailing writes are cleanly detected.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let key_bytes = self.key.as_bytes();
        let val_bytes = self.value.as_bytes();
        let total_len = FRAME_HEADER_LEN + key_bytes.len() + val_bytes.len() + FRAME_TAG_LEN;

        let mut buf = Vec::with_capacity(total_len);
        buf.extend_from_slice(&(total_len as u32).to_le_bytes());
        buf.extend_from_slice(&self.seq.to_le_bytes());
        buf.extend_from_slice(&(key_bytes.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(val_bytes.len() as u32).to_le_bytes());
        buf.extend_from_slice(key_bytes);
        buf.extend_from_slice(val_bytes);

        let tag = compute_frame_tag(&buf);
        buf.extend_from_slice(&tag);
        buf
    }

    /// Decodes sequential valid frames from `bytes`, returning the decoded frames
    /// and the byte offset of the first corrupt or torn trailing frame.
    #[must_use]
    pub fn decode_prefix(bytes: &[u8]) -> (Vec<Self>, usize) {
        let mut frames = Vec::new();
        let mut offset = 0usize;

        while bytes.len().saturating_sub(offset) >= FRAME_HEADER_LEN + FRAME_TAG_LEN {
            let Some(len_bytes) = bytes.get(offset..offset + 4) else {
                break;
            };
            let total_len =
                u32::from_le_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]])
                    as usize;

            if total_len < FRAME_HEADER_LEN + FRAME_TAG_LEN
                || bytes.len().saturating_sub(offset) < total_len
            {
                break;
            }

            let Some(record) = bytes.get(offset..offset + total_len) else {
                break;
            };
            let payload_end = total_len - FRAME_TAG_LEN;
            let Some(payload) = record.get(..payload_end) else {
                break;
            };
            let Some(tag_slice) = record.get(payload_end..total_len) else {
                break;
            };
            if tag_slice != compute_frame_tag(payload) {
                break;
            }

            let seq = u64::from_le_bytes([
                payload[4],
                payload[5],
                payload[6],
                payload[7],
                payload[8],
                payload[9],
                payload[10],
                payload[11],
            ]);
            let key_len =
                u32::from_le_bytes([payload[12], payload[13], payload[14], payload[15]]) as usize;
            let val_len =
                u32::from_le_bytes([payload[16], payload[17], payload[18], payload[19]]) as usize;

            if FRAME_HEADER_LEN
                .saturating_add(key_len)
                .saturating_add(val_len)
                != payload_end
            {
                break;
            }

            let key_start = FRAME_HEADER_LEN;
            let key_end = key_start + key_len;
            let (Some(key_bytes), Some(val_bytes)) = (
                payload.get(key_start..key_end),
                payload.get(key_end..payload_end),
            ) else {
                break;
            };

            let (Ok(key), Ok(value)) = (
                std::str::from_utf8(key_bytes),
                std::str::from_utf8(val_bytes),
            ) else {
                break;
            };

            frames.push(Self {
                seq,
                key: key.to_owned(),
                value: value.to_owned(),
            });
            offset += total_len;
        }

        (frames, offset)
    }
}

fn compute_frame_tag(payload: &[u8]) -> [u8; FRAME_TAG_LEN] {
    let hash = blake3::hash(payload);
    let bytes = hash.as_bytes();
    [
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]
}

/// RPC messages exchanged between the primary and replica WAL nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WalRpc {
    /// Primary ships a WAL frame to the replica.
    Replicate(WalFrame),
    /// Replica acknowledges that it has durably applied up through `applied_seq`.
    Ack {
        /// Highest contiguous sequence number durably applied by the replica.
        applied_seq: u64,
    },
}

/// Simulated WAL-backed KV store node.
#[derive(Debug, Clone)]
pub struct WalNode {
    fs: SimFs,
    kv: BTreeMap<String, String>,
    applied_seq: u64,
    pending_frames: BTreeMap<u64, WalFrame>,
    flags: WalFaultFlags,
}

impl WalNode {
    /// Creates a fresh empty node using the provided fault flags.
    #[must_use]
    pub fn new(flags: WalFaultFlags) -> Self {
        Self {
            fs: SimFs::new(),
            kv: BTreeMap::new(),
            applied_seq: 0,
            pending_frames: BTreeMap::new(),
            flags,
        }
    }

    /// Returns the node's current materialized key-value map.
    #[must_use]
    pub const fn kv(&self) -> &BTreeMap<String, String> {
        &self.kv
    }

    /// Returns the highest contiguous sequence number applied by this node.
    #[must_use]
    pub const fn applied_seq(&self) -> u64 {
        self.applied_seq
    }

    /// Returns a read-only reference to the underlying simulated filesystem.
    #[must_use]
    pub const fn fs(&self) -> &SimFs {
        &self.fs
    }

    /// Appends a write on the primary node and returns `(frame, fsynced)`.
    pub fn primary_write(&mut self, key: String, value: String) -> (WalFrame, bool) {
        let next_seq = self.applied_seq.saturating_add(1);
        let frame = WalFrame {
            seq: next_seq,
            key: key.clone(),
            value: value.clone(),
        };
        let encoded = frame.encode();
        self.fs.append_unflushed(WAL_PATH, &encoded);

        let fsynced = if self.flags.bug_skip_fsync_before_ack {
            false
        } else {
            self.fs.fsync(WAL_PATH).is_ok()
        };

        self.kv.insert(key, value);
        self.applied_seq = next_seq;
        (frame, fsynced)
    }

    /// Applies a replicated frame on the replica node and returns the ack sequence.
    pub fn replica_apply(&mut self, frame: WalFrame) -> Option<u64> {
        if self.flags.bug_unordered_net_apply {
            let encoded = frame.encode();
            self.fs.append_unflushed(WAL_PATH, &encoded);
            if !self.flags.bug_skip_fsync_before_ack {
                let _ = self.fs.fsync(WAL_PATH);
            }
            self.kv.insert(frame.key, frame.value);
            self.applied_seq = self.applied_seq.max(frame.seq);
            return Some(frame.seq);
        }

        if frame.seq <= self.applied_seq {
            return Some(self.applied_seq);
        }

        self.pending_frames.entry(frame.seq).or_insert(frame);
        let mut progressed = false;
        loop {
            let expected = self.applied_seq.saturating_add(1);
            let Some(next_frame) = self.pending_frames.remove(&expected) else {
                break;
            };
            let encoded = next_frame.encode();
            self.fs.append_unflushed(WAL_PATH, &encoded);
            self.kv.insert(next_frame.key, next_frame.value);
            self.applied_seq = expected;
            progressed = true;
        }

        if progressed {
            let _ = self.fs.fsync(WAL_PATH);
            Some(self.applied_seq)
        } else {
            None
        }
    }

    /// Simulates a power-loss crash with optional torn-write truncation, returning
    /// whether a torn tail was injected and the number of discarded bytes.
    pub fn crash(&mut self, rng: &mut rand_chacha::ChaCha8Rng, tear_prob: f64) -> (bool, usize) {
        let report = self.fs.power_loss_crash_with_torn(rng, tear_prob);
        self.kv.clear();
        self.applied_seq = 0;
        self.pending_frames.clear();
        (!report.torn_files.is_empty(), report.discarded_bytes)
    }

    /// Recovers in-memory state solely from valid checksummed WAL frames on disk,
    /// truncating any torn trailing bytes. Returns `(recovered_frames, truncated_bytes)`.
    pub fn recover(&mut self) -> (usize, usize) {
        self.kv.clear();
        self.applied_seq = 0;
        self.pending_frames.clear();

        let Some(raw) = self.fs.read(WAL_PATH) else {
            return (0, 0);
        };
        let raw_len = raw.len();
        let (frames, valid_end) = WalFrame::decode_prefix(raw);
        let truncated_bytes = raw_len.saturating_sub(valid_end);

        if truncated_bytes > 0 && self.fs.truncate_unflushed(WAL_PATH, valid_end).is_ok() {
            let _ = self.fs.fsync(WAL_PATH);
        }

        for frame in &frames {
            self.kv.insert(frame.key.clone(), frame.value.clone());
            self.applied_seq = self.applied_seq.max(frame.seq);
        }
        (frames.len(), truncated_bytes)
    }

    /// Reads all currently valid WAL frames stored on disk.
    #[must_use]
    pub fn persisted_frames(&self) -> Vec<WalFrame> {
        self.fs
            .read(WAL_PATH)
            .map(|raw| WalFrame::decode_prefix(raw).0)
            .unwrap_or_default()
    }
}

/// Runs a complete deterministic WAL simulation scenario for `seed` with fault
/// flags `flags`, checking durability of acknowledged writes across power-loss
/// crashes (with torn writes) and replica convergence across drops, reordering,
/// and asymmetric partitions.
#[must_use]
pub fn run_wal_scenario(seed: u64, flags: WalFaultFlags) -> DstRunResult {
    let mut rng = rng_from_seed(seed);
    let mut clock = SimClock::new(0);
    let mut trace = DstTrace::new();

    let drop_prob = rng.gen_range(0.05..=0.25);
    let reorder_window_ns = rng.gen_range(2_000_000..=15_000_000);
    let mut net: SimNet<WalRpc> = SimNet::new(NetConfig {
        drop_prob,
        reorder_window_ns,
        min_latency_ns: 1_000_000,
        max_latency_ns: 4_000_000,
    });

    let mut primary = WalNode::new(flags);
    let mut replica = WalNode::new(flags);
    let mut acked_writes: Vec<WalFrame> = Vec::new();
    let mut primary_log: BTreeMap<u64, WalFrame> = BTreeMap::new();
    let mut replica_acked_seq = 0u64;
    let mut first_violation: Option<String> = None;

    let keys = ["alpha", "beta", "gamma", "delta"];
    let steps = rng.gen_range(12..=24usize);

    trace.record(
        clock.now_ns(),
        "scenario_start",
        format!(
            "seed={seed} steps={steps} drop={drop_prob:.3} reorder_ns={reorder_window_ns} skip_fsync={} unordered={}",
            flags.bug_skip_fsync_before_ack, flags.bug_unordered_net_apply
        ),
    );

    for step in 0..steps {
        clock.advance_ns(rng.gen_range(1_000_000..=5_000_000));

        // Occasionally inject or heal an asymmetric partition.
        let roll: f64 = rng.r#gen();
        if roll < 0.14 {
            let block_fwd = rng.gen_bool(0.6);
            if block_fwd {
                net.set_partition(PRIMARY_NODE, REPLICA_NODE, true);
                trace.record(clock.now_ns(), "partition", "1->2 blocked");
            } else {
                net.set_partition(REPLICA_NODE, PRIMARY_NODE, true);
                trace.record(clock.now_ns(), "partition", "2->1 blocked");
            }
        } else if roll < 0.28 && net.partition_count() > 0 {
            net.heal_all_partitions();
            trace.record(clock.now_ns(), "heal", "all partitions cleared");
        }

        // Issue a client write to the primary.
        let key = keys[rng.gen_range(0..keys.len())].to_owned();
        let value = format!("s{seed}-step{step}-v{}", rng.gen_range(0..1000u32));
        let (frame, fsynced) = primary.primary_write(key, value);
        primary_log.insert(frame.seq, frame.clone());
        acked_writes.push(frame.clone());

        trace.record(
            clock.now_ns(),
            "client_ack",
            format!(
                "seq={} key={} val={} fsynced={fsynced}",
                frame.seq, frame.key, frame.value
            ),
        );

        let send_outcome = net.send(
            PRIMARY_NODE,
            REPLICA_NODE,
            WalRpc::Replicate(frame.clone()),
            clock.now_ns(),
            &mut rng,
        );
        trace.record(
            clock.now_ns(),
            "net_send",
            format!("seq={} outcome={send_outcome:?}", frame.seq),
        );

        // Deliver any messages that have arrived.
        deliver_batch(
            &mut clock,
            &mut net,
            &mut replica,
            &mut replica_acked_seq,
            &mut rng,
            &mut trace,
        );

        // Randomly trigger a power-loss crash with torn trailing write risk on the primary.
        if rng.gen_bool(0.18) {
            let (torn, discarded) = primary.crash(&mut rng, 0.35);
            trace.record(
                clock.now_ns(),
                "crash",
                format!("node=primary torn={torn} discarded_bytes={discarded}"),
            );
            let (recovered, truncated) = primary.recover();
            trace.record(
                clock.now_ns(),
                "recover",
                format!("node=primary frames={recovered} truncated_bytes={truncated}"),
            );

            // Verify every previously acknowledged write survived the crash.
            let persisted = primary.persisted_frames();
            let persisted_by_seq: BTreeMap<u64, &WalFrame> =
                persisted.iter().map(|f| (f.seq, f)).collect();
            for acked in &acked_writes {
                match persisted_by_seq.get(&acked.seq) {
                    Some(found) if found.key == acked.key && found.value == acked.value => {}
                    _ => {
                        let reason = format!(
                            "lost acknowledged write seq={} key={} after primary crash",
                            acked.seq, acked.key
                        );
                        trace.record(clock.now_ns(), "invariant_violation", reason.clone());
                        if first_violation.is_none() {
                            first_violation = Some(reason);
                        }
                        break;
                    }
                }
            }
        }
    }

    // Heal all partitions and drain any remaining in-flight packets through SimNet
    // identically regardless of `flags` (the harness stays strictly blind to `WalFaultFlags`).
    net.heal_all_partitions();
    trace.record(clock.now_ns(), "heal", "final convergence heal");
    clock.advance_ns(100_000_000);
    deliver_batch(
        &mut clock,
        &mut net,
        &mut replica,
        &mut replica_acked_seq,
        &mut rng,
        &mut trace,
    );

    // Run a single unbiased, lossless, reordering anti-entropy pass scanning the
    // primary log newest-first over `heal_net`. Fixed replicas buffer/deduplicate
    // and apply strictly in sequence order; buggy unordered replicas let stale
    // entries overwrite newer values.
    let highest_seq = primary_log.keys().copied().max().unwrap_or(0);
    let mut heal_net: SimNet<WalRpc> = SimNet::new(NetConfig {
        drop_prob: 0.0,
        reorder_window_ns,
        min_latency_ns: 1_000_000,
        max_latency_ns: 4_000_000,
    });
    for frame in primary_log.values().rev() {
        let outcome = heal_net.send(
            PRIMARY_NODE,
            REPLICA_NODE,
            WalRpc::Replicate(frame.clone()),
            clock.now_ns(),
            &mut rng,
        );
        if matches!(outcome, SendOutcome::Enqueued { .. }) {
            trace.record(
                clock.now_ns(),
                "anti_entropy_send",
                format!("seq={}", frame.seq),
            );
        }
    }
    clock.advance_ns(100_000_000);
    deliver_batch(
        &mut clock,
        &mut heal_net,
        &mut replica,
        &mut replica_acked_seq,
        &mut rng,
        &mut trace,
    );

    // Final invariant: primary must retain every acked write, and replica must converge
    // to the exact same KV state as primary.
    let expected_kv: BTreeMap<String, String> = acked_writes
        .iter()
        .map(|f| (f.key.clone(), f.value.clone()))
        .collect();

    if first_violation.is_none() && primary.kv() != &expected_kv {
        let reason = "primary KV diverged from acknowledged write history".to_owned();
        trace.record(clock.now_ns(), "invariant_violation", reason.clone());
        first_violation = Some(reason);
    }

    if first_violation.is_none() && replica.kv() != primary.kv() {
        let reason = format!(
            "replica KV diverged from primary (replica_seq={} primary_seq={highest_seq})",
            replica.applied_seq()
        );
        trace.record(clock.now_ns(), "invariant_violation", reason.clone());
        first_violation = Some(reason);
    }

    trace.record(
        clock.now_ns(),
        "scenario_end",
        format!(
            "acked={} primary_seq={} replica_seq={} violation={}",
            acked_writes.len(),
            primary.applied_seq(),
            replica.applied_seq(),
            first_violation.is_some()
        ),
    );

    match first_violation {
        Some(reason) => DstRunResult::fail(trace, reason),
        None => DstRunResult::pass(trace),
    }
}

fn deliver_batch(
    clock: &mut SimClock,
    net: &mut SimNet<WalRpc>,
    replica: &mut WalNode,
    replica_acked_seq: &mut u64,
    rng: &mut rand_chacha::ChaCha8Rng,
    trace: &mut DstTrace,
) {
    let batch = net.deliver_ready(clock.now_ns());
    for env in batch {
        match env.payload {
            WalRpc::Replicate(frame) => {
                let seq = frame.seq;
                let maybe_ack = replica.replica_apply(frame);
                trace.record(
                    clock.now_ns(),
                    "net_deliver",
                    format!("id={} 1->2 replicate seq={seq} ack={maybe_ack:?}", env.id),
                );
                if let Some(ack_seq) = maybe_ack {
                    *replica_acked_seq = (*replica_acked_seq).max(ack_seq);
                    let _ = net.send(
                        REPLICA_NODE,
                        PRIMARY_NODE,
                        WalRpc::Ack {
                            applied_seq: ack_seq,
                        },
                        clock.now_ns(),
                        rng,
                    );
                }
            }
            WalRpc::Ack { applied_seq } => {
                *replica_acked_seq = (*replica_acked_seq).max(applied_seq);
                trace.record(
                    clock.now_ns(),
                    "net_deliver",
                    format!("id={} 2->1 ack seq={applied_seq}", env.id),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_frame_roundtrip_and_torn_detection() {
        let f1 = WalFrame {
            seq: 1,
            key: "alpha".to_owned(),
            value: "hello".to_owned(),
        };
        let f2 = WalFrame {
            seq: 2,
            key: "beta".to_owned(),
            value: "world".to_owned(),
        };
        let mut bytes = f1.encode();
        let f1_len = bytes.len();
        bytes.extend_from_slice(&f2.encode());

        let (decoded, end) = WalFrame::decode_prefix(&bytes);
        assert_eq!(decoded, vec![f1.clone(), f2]);
        assert_eq!(end, bytes.len());

        // Truncate inside second frame to simulate torn write.
        let (torn, torn_end) = WalFrame::decode_prefix(&bytes[..f1_len + 7]);
        assert_eq!(torn, vec![f1]);
        assert_eq!(torn_end, f1_len);
    }

    #[test]
    fn wal_frame_rejects_bitflip_corruption() {
        let f1 = WalFrame {
            seq: 1,
            key: "k".to_owned(),
            value: "v".to_owned(),
        };
        let mut bytes = f1.encode();
        bytes[8] ^= 0x01;
        let (decoded, end) = WalFrame::decode_prefix(&bytes);
        assert!(decoded.is_empty());
        assert_eq!(end, 0);
    }
}

# Legacy Migration Playbook (Strangler-Fig & Differential Parity)

Reference playbook for `omni-rust-architect` topic `migration-rea-rust-anything`.

## Migration Sequence

1. **Quarantine the Foreign ABI**:
   Place all `extern "C"` bindings and raw pointer shims in a single dedicated `*-quarantine` crate (`OR005`). On Edition 2024 (`rustc >= 1.85`), require explicit `unsafe extern "C"` blocks and `#[unsafe(no_mangle)]` attributes.

2. **Freeze an Executable Differential Parity Oracle**:
   Build a deterministic harness feeding identical randomized seeds, boundary values, and malformed inputs into both the legacy implementation and the Rust replacement. Assert byte-exact output and error parity.

3. **Build a Parse-Don't-Validate Safe Facade**:
   Convert foreign raw buffers (`*const u8`, length) immediately at the quarantine edge into bounded, validated Rust newtypes before crossing into Ring 0 (`*-core`).

4. **Port Core Logic to Zero-Alloc Idiomatic Rust**:
   Replace linked lists, heap-cloned strings, and unbounded queues with contiguous `Vec`/slice buffers, arenas, and bounded channels (`OR002`, `OR003`, `OR004`, `OR010`). Verify with `omni-rust-alloc-gate` and DST.

5. **Cut Over Incrementally**:
   Flip callers module-by-module once `L0`–`L3` checks (including Miri/Kani on the quarantine crate when available) pass and signed verification receipts are archived.

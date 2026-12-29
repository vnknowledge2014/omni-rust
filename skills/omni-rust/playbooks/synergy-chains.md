# Golden Synergy Chains & Lethal Anti-Synergies

Reference playbook for `omni-rust-architect` topics `synergy-chains` and `anti-synergies`.

## Five Golden Synergy Chains

1. **Security / Zero-Bug Chain**
   `Parse-Don't-Validate Newtypes` -> `Typestate Protocol` -> `Exhaustive ADT Match` -> `Hexagonal Ports & Adapters` -> `Fail-Closed Signed Receipts`
   Makes invalid states and illegal transitions unrepresentable across trust boundaries.

2. **Mechanical Sympathy / DOD Chain**
   `Arena & Typed Index Graph` -> `Flat SoA / Contiguous Vec Buffers` -> `Zero-Copy Slices / Cow` -> `Largest-to-Smallest Field Packing` -> `Alloc Gate + llvm-mca Verification`
   Removes pointer indirection, resolves borrow conflicts, and keeps hot loops inside L1/L2 caches.

3. **Distributed / Sans-IO Chain**
   `Pure Deterministic State Machine Core` -> `Bounded Channel Actor` -> `Async Event Loop Shell` -> `Clock/Net/Fs Trait Ports` -> `Deterministic Simulation Testing (DST)`
   Enables bit-exact replay of crash, packet-drop, reorder, and partition schedules from a single `u64` seed.

4. **Mega-Repo / Clean-Meta Chain**
   `Minimal Trait Contracts` -> `Declarative macro_rules! / Derive Ladder` -> `4-Ring Workspace Layering` -> `MSRV-Aware Version Catalog` -> `Design-as-Lints (OR001-OR010)`
   Protects compile times and prevents dependency rot across multi-crate workspaces.

5. **Legacy Migration Chain**
   `Isolated FFI Quarantine Crate` -> `Differential Parity Oracle` -> `Parse-Don't-Validate Safe Facade` -> `Zero-Alloc Rust Core Port` -> `Strangler-Fig Cutover`
   Contains legacy unsafety in one audited crate until byte-exact equivalence is proven.

## Five Lethal Anti-Synergies

| # | Lethal Pairing | Failure Mode | Required Fix |
| --- | --- | --- | --- |
| 1 | OOP pointer graph x HotPath/SIMD | Cache thrashing, broken SIMD, runtime `RefCell` panics | Flat `Vec`/SoA arenas + typed indices (`OR002`, `OR004`) |
| 2 | Async runtime x Blocking / `std::sync::Mutex` | Executor starvation, tail-latency spikes, deadlocks across `.await` | Bounded-channel actor or `spawn_blocking` (`OR001`, `OR003`) |
| 3 | Heavy proc-macro x Verifier/Agent loop | Slow compiles, obscured borrow spans, weak auditability | Drop down the metaprogramming ladder to traits/`macro_rules!` |
| 4 | Deep recursive FP x HotPath | Stack overflow, allocation churn, poor spatial locality | Lower hot passes to iterative worklists and slice borrows |
| 5 | Scattered `unsafe` x Untrusted multi-agent | Local invariant mistakes become UB/memory corruption | `#![forbid(unsafe_code)]` outside quarantine crates (`OR005`) |

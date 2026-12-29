---
name: omni-rust
description: Constraint-first Rust architecture router, Design-as-Lints (OR001-OR010), borrow-checker repair loop, deterministic simulation testing, silicon/allocation profiling, and signed verification receipts. Use when designing, porting, linting, optimizing, verifying, or debugging Rust codebases.
---

# Omni-Rust End-to-End Workflow

Execute Rust engineering tasks deterministically through one closed-loop pipeline from toolchain check through signed verification receipts and optional human-reviewed upstream bug drafts.

## Prerequisites

- Rustup toolchain installed (target MSRV `1.88.0`, Edition `2024`, tested through `1.100.0+`).
- `omni-rust` and `omni-rustup` CLIs on `PATH` (or built via `cargo run -p omni-rust-cli --`).

## Executable Pipeline

1. **Inspect toolchain & capabilities**:
   ```bash
   omni-rustup doctor
   ```
   Confirms `rustc`, `cargo`, `clippy`, `nextest`, optional `llvm-mca`, `miri`, `kani`, and `cargo-mutants` status without silent fallbacks.

2. **Route architecture across the 8 constraint axes**:
   ```bash
   omni-rust arch --preset <profile> --msrv 1.88.0 --edition 2024
   ```
   Produces an `AdrDecisionV1` JSON record naming primary/secondary paradigms, cache-aware DSA choices, applicable Golden Synergy Chains (1–5), Lethal Anti-Synergy warnings (1–5), a 2-candidate falsification matrix, 4-ring workspace guidance, and target verification tier (`L0`–`L3`).

3. **Compile & repair borrow conflicts structurally**:
   ```bash
   omni-rustc check --path <crate-or-file>
   ```
   Builds a `BorrowLoanGraphV1` from `rustc --error-format=json` diagnostics and ranks structural fixes (`ScopeNarrowing`, `SplitFieldBorrow`, `ReturnOwnedOrTake`, `ArenaOrIndexHandle`, `CowBorrow`) strictly ahead of `.clone()` fallbacks (`idiom_penalty: true`).

4. **Enforce Design-as-Lints (`OR001`–`OR010`)**:
   ```bash
   omni-rust lint --workspace .
   ```
   Scans Rust AST (`syn` 2.x) and `Cargo.toml` manifests for blocking calls in async (`OR001`), `LinkedList` (`OR002`), unbounded channels (`OR003`), hot-path `.clone()` / `Rc<RefCell<_>>` / `Arc<Mutex<_>>` (`OR004`), `unsafe` outside quarantine crates (`OR005`), production `.unwrap()`/`.expect()`/`panic!()` (`OR006`), ambient I/O in `*-core` (`OR007`), MSRV/Edition incompatibilities (`OR008`), 4-ring dependency violations (`OR009`), and large unboxed enum variants / alignment padding waste (`OR010`). Targeted suppressions use `// omni-rust:allow(ORxxx)` with rationale comments.

5. **Run progressive verification ladder (`L0`–`L3`)**:
   ```bash
   omni-rust verify --tier L2
   ```
   Runs static lints (`L0`), unit/property tests (`L1`), deterministic simulation + zero-alloc gates (`L2`), and optional Miri/Kani/mutation/differential parity (`L3`).

6. **Measure silicon & allocation budgets on hot paths**:
   ```bash
   omni-rust silicon --target <mcpu>
   ```
   Detects host SIMD tier and cache line size, runs `llvm-mca` when available, and compares micro-spike variants with `omni-rust-alloc-gate`.

7. **Emit cryptographic verification receipt**:
   ```bash
   omni-rust receipt --sign <key> --out receipt.json
   ```
   Produces a canonical-JSON W3C VC-shaped receipt signed with `Ed25519` + `BLAKE3` that fails closed on any 1-byte mutation.

8. **Draft (never auto-submit) upstream Rust bug reports**:
   ```bash
   omni-rustup upstream --repro <file.rs>
   ```
   Delta-reduces ICEs/miscompiles and writes an `UpstreamDraftV1` with `auto_submit_allowed: false` and `human_signoff_required: true`.

## Playbooks

Load only the playbook relevant to the current task:

- [Paradigms, DSA & Metaprogramming](playbooks/paradigms-and-dsa.md)
- [Golden Synergy Chains & Anti-Synergies](playbooks/synergy-chains.md)
- [Legacy Migration & Differential Parity](playbooks/migration-rea-rust-anything.md)
- [Upstream AI & Automation Policy (2026)](playbooks/upstream-ai-policy-2026.md)

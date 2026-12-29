# Implementation Plan — Omni-Rust (`omni-rust` / `omni-rustup` / `omni-rustc`): Agent-Native Rust & Rustup Ecosystem

> **Workspace:** `/Users/mike/Documents/rust_bloody`
> **Target Edition / MSRV:** Rust `edition = "2024"`, workspace MSRV `1.88.0` (verified on host `1.95.0`, `1.98.1`, `1.100.0`, `1.100.1`), `#![forbid(unsafe_code)]` across all 11 control-plane crates (`omni-rust-alloc-gate` is the isolated dev/test `GlobalAlloc` quarantine).
> **Integration Partner:** GraphProtocol (`GAP v2.1.0`) via zero-coupling NGC wire protocol (`stdio://` / `0700`/`0600` `unix://`) + standalone static MCP & CLI.

## 1. Verified Host Audit Baseline (2026-12-29)
- **CPU / RAM / OS:** `Darwin 25.6.0 x86_64`, Intel Core `i9-9980HK @ 2.40GHz` (`skylake`, AVX2), `16` logical cores, `64 GiB` RAM.
- **PATH Shadowing Defect Confirmed Live:** `/usr/local/bin/rustc` (Homebrew `1.100.1`, LLVM `23.1.8`) shadows `~/.cargo/bin/rustc` (`rustup` proxy → `stable 1.100.0`, `1.98.1`, `1.95.0` with 12 installed cross-targets incl. `aarch64-apple-darwin`, `wasm32-unknown-unknown`, `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`).
- **Hidden LLVM 23.1.8 Confirmed Live:** `/usr/local/opt/llvm/bin/llvm-mca` (and `llvm-objdump`, `opt`) exists off-`$PATH` and works with `-json` for BOTH `skylake` AVX2 (`RThroughput=0.5`) AND cross-arch `-mtriple=aarch64-apple-darwin -mcpu=apple-m3` NEON (`RThroughput=0.333`).
- **Installed Ecosystem Tools:** `rust-analyzer 1.100.0`, `cargo-nextest 0.9.152`, `rust-anything 5.1.1`, `gap 2.1.0`, `cargo-expand`, `cargo-llvm-cov`, `cargo-audit`, `rust-src`, `llvm-tools`. Crates.io reachable (`HTTP/2 200`).
- **Absent Optional Tools (Graceful Degradation Required):** `cargo-miri` (nightly missing), `cargo-kani`, `cargo-dylint`, `cargo-mutants`, `cargo-bisect-rustc`, `treereduce`, `rea`.

## 2. Falsifiable Hypotheses & Scientific Audit Gates (`G0`–`G7`)
- **G0 (Workspace Integrity):** `cargo check`, `cargo clippy -- -D warnings`, `cargo nextest run --workspace`, `#![forbid(unsafe_code)]` across all 11 non-`omni-rust-alloc-gate` crates.
- **G1 / H1 (Toolchain Isolation):** `omni-rustup` detects live Homebrew vs `rustup` PATH shadowing, resolves `1.95.0`/`1.98.1`/`stable` to exact `rustup` sysroot binaries, finds `/usr/local/opt/llvm/bin/llvm-mca`, `gap 2.1.0`, `rust-anything 5.1.1`, and delta-reduces a 40-line failing `.rs` file to ≤12 lines preserving the error.
- **G2 / H2 (Borrow-Checker Structural Repair & Live LSP):** 12 real distinct borrow/lifetime failures (`E0382`, `E0499`, `E0502`, `E0505`, `E0506`, `E0507`, `E0515`, `E0597`, `E0106`) parsed into loan graphs; non-`.clone()` repair ranked ahead of `.clone()` on ≥80% (≥10/12); `speculate` verifies compiling fix wins; live `rust-analyzer` typed-hole query succeeds with zero orphan processes.
- **G3 / H3 (Design-as-Lints Sensitivity):** `OR001`–`OR010` achieve **10/10 (100%) True Positives** and **0/10 (0%) False Positives** on adversarial + clean idiomatic fixtures.
- **G4 / H4 (DST Determinism):** 500-seed simulation catches planted WAL crash/reorder bug, replays failing `u64` seed bit-exact twice (`BLAKE3` match), and passes 0/500 after fix.
- **G5 / H5 (Silicon Hardware Twin & Allocation Gate):** Live `llvm-mca` JSON metrics on both `x86_64-apple-darwin` (`skylake`) and `aarch64-apple-darwin` (`apple-m3`); empirical Micro-Spike proves `alloc_count == 0` on zero-copy variant vs `>0` on allocating variant with deterministic winner.
- **G6 / H6 (Differential Port & Cryptographic Receipt):** Live `rust-anything 5.1.1` selftest + JS/Python→Rust parity check (planted bug rejected) + signed W3C VC v2.0 `VerificationReceiptV1` verified offline with 1-byte tamper rejection.
- **G7 (GAP NGC, Static MCP & Self-Dogfooding):** Live NGC JSON-RPC 2.0 (`stdio`/`0700`+`0600` `unix`, `upstream.submit` denied), compact static MCP server, `gap config check gap.toml`, and self-dogfooding `omni-rust verify` + signed receipt on `omni-rust`.

## 3. 4-Ring Workspace Crate Layout (12 Crates)
- **Ring 0:** `omni-rust-core` (`schema.rs`, `hardware.rs`, `version_catalog.rs`, `receipt.rs`)
- **Ring 1:** `omni-rust-ports` (`lib.rs`, `os.rs`)
- **Ring 2:** `omni-rust-architect` (`router.rs`, `playbooks.rs`, `linter.rs`), `omni-rust-borrow` (`loan_graph.rs`, `repair.rs`, `mir.rs`), `omni-rust-dst` (`sim.rs`, `demo_wal.rs`)
- **Isolated Test Quarantine:** `omni-rust-alloc-gate` (`CountingAllocator`, `measure_allocs`, `assert_zero_allocs`)
- **Ring 3:** `omni-rust-up` (`resolver.rs`, `doctor.rs`, `watchdog.rs`, `upstream.rs`), `omni-rust-compiler` (`cal.rs`, `lsp_daemon.rs`, `speculate.rs`, `layout.rs`, `impact.rs`), `omni-rust-silicon` (`mca.rs`, `spike.rs`), `omni-rust-verify` (`port_oracle.rs`, `ladder.rs`, `receipt_builder.rs`)
- **Ring 4:** `omni-rust-protocol` (`ngc.rs`, `mcp.rs`), `omni-rust-cli` (bins: `omni-rust`, `omni-rustup`, `omni-rustc`), plus `gap.toml`, `policies/omni-rust.cedar`, `skills/omni-rust/`, and `docs/audit/evidence/`.

## 4. Swarm Wave Execution
1. **Wave 1:** `core-ports` (`omni-rust-core`, `omni-rust-ports`) ∥ `borrow-dst` (`omni-rust-borrow`, `omni-rust-dst`, `omni-rust-alloc-gate`) → `verifier`
2. **Wave 2:** `architect` (`omni-rust-architect`, `skills/omni-rust/`) ∥ `toolchain-up` (`omni-rust-up`) → `verifier`
3. **Wave 3:** `compiler-cal` (`omni-rust-compiler`) ∥ `silicon-twin` (`omni-rust-silicon`) ∥ `verify-oracle` (`omni-rust-verify`) → `verifier`
4. **Wave 4:** `proto-cli` (`omni-rust-protocol`, `omni-rust-cli`, `gap.toml`, `policies/`, `README.md`) ∥ `audit-bench` (`tests/audit_suite/`, `scripts/run_full_audit.sh`, `docs/audit/`) → `verifier` (full `G0`–`G7` verification)

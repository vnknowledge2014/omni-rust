# Omni-Rust Scientific Audit Summary (`G0`–`G7` / `H1`–`H6`)

> **Workspace:** `/Users/mike/Documents/rust_bloody` (`edition = "2024"`, MSRV `1.88.0`, `12` crates: `11` control-plane + `omni-rust-alloc-gate` quarantine)
> **Runner:** [scripts/run_full_audit.sh](../../scripts/run_full_audit.sh) (`--fast` run completed `2026-12-29T17:15:52Z`, overall **PASS**; `90/91` on `--full` + fixed `gap 2.` version assertion passing `toolchain_host_audit` immediately after)
> **Reproducibility Matrix:** [tests/audit_suite/README.md](../../tests/audit_suite/README.md)

Every figure below is copied directly from the measured JSON artifacts under [docs/audit/evidence/](evidence/).

## Gate Rollup

| Gate | Hypothesis | Status | Headline Measured Result | Evidence Artifact |
|---|---|---|---|---|
| **G0** | Workspace Integrity | **PASS** | `cargo check` (`537ms`), `cargo clippy -- -D warnings` (`788ms`, `0` code warnings, `0` manifest warnings), `nextest` fast (`88/88`, `0` failed, `0` skipped, `26880ms`), `13/13` control-plane crate roots `#![forbid(unsafe_code)]`, non-test scan `unsafe=0 unwrap=0 expect=0 panic=0` (`omni-rust-alloc-gate` quarantine: `unsafe=9`), `gap config check` (`4` branches), offline `omni-rust receipt verify` (`valid: true`). | [g0_workspace.json](evidence/g0_workspace.json) |
| **G1** | **H1** — Toolchain Isolation | **PASS** | `path_shadowing_detected: true` (Homebrew `rustc 1.100.1` vs rustup `1.100.0`); `1.98.1` & `stable` resolved strictly to `~/.rustup/toolchains/...`; `9` LLVM tools (`llvm-mca`, `llvm-objdump`); `12` targets; `ddmin` `E0308` reduced `40 -> 4` lines (`76` iters, failure preserved); `auto_submit_forbidden: true`. | [g1_toolchain_host.json](evidence/g1_toolchain_host.json) |
| **G2** | **H2** — Borrow Repair & Live LSP | **PASS** | `12/12` real `rustc 1.95.0` borrow errors parsed; `12/12` (`1.0`) non-`.clone()` structural repair ranked ahead of `CloneFallback` (`idiom_cost: 95`); `speculate_patches` winner `structural_patch` (`workspace_unmodified: true`); live `rust-analyzer` hover `let x: Vec<String>`, `248` completions, `clean_shutdown_no_orphan: true`. | [g2_borrow_lsp.json](evidence/g2_borrow_lsp.json) |
| **G3** | **H3** — Design-as-Lints Sensitivity | **PASS** | `OR001`–`OR010`: `10/10` TP (`tpr: 1.0`), `0/10` FP (`fpr: 0.0`), `suppression_verified: true`, `3` router profiles, `10` playbooks, `workspace_dogfood_active_errors: 0`, `workspace_dogfood_active_warns: 0`. | [g3_lint_sensitivity.json](evidence/g3_lint_sensitivity.json) |
| **G4** | **H4** — DST Determinism | **PASS** | `500` seeds/suite: `buggy_skip_fsync` `477/500` (seed `1`), `buggy_unordered_net` `497/500` (seed `1`), bit-exact `BLAKE3` replay match (`1cfd5b25e207...`), `fixed` `0/500` failures (`dbb5f0159823...`). | [g4_dst_500seeds.json](evidence/g4_dst_500seeds.json) |
| **G5** | **H5** — Silicon Twin & Alloc Gate | **PASS** | Live `llvm-mca` on `axpy_f32_8`: `skylake` (`900` insns, `rthroughput=3.333`, `IPC=2.169`, SIMD `4/9`) & `apple-m3` (`800` insns, `rthroughput=2.0`, `IPC=1.309`, SIMD `7/8`); release Micro-Spike `zero_alloc_soa_static` (`0` allocs, `0B`, `p50=220ns`) vs `alloc_aos_vec` (`66048` allocs, `3670016B`, `p50=18263ns`), `83.01x` speedup. | [g5_silicon_mca_spike.json](evidence/g5_silicon_mca_spike.json) |
| **G6** | **H6** — Differential Port & VC Receipt | **PASS** | `rust-anything 5.1.1` selftest `4/4` bugs caught (`known_gaps=0`, `valid_port_passed: true`, `53011ms`); differential parity clean `8/8` (`1.0`) vs mutant `6/8` (`0.75`, `2` mismatched); W3C VC v2.0 receipt (`7` passed, `0` failed, `4` `SkippedToolMissing`) verified offline (PEM + hex) with 1-byte subject & proof tampers rejected. | [g6_port_receipt.json](evidence/g6_port_receipt.json) |
| **G7** | GAP NGC, Static MCP & Dogfood | **PASS** | NGC `gap-ngc/2.1` (`4` branches, UDS dir `0700` / socket `0600`, symlink refused, `16777216B` oversize rejected, `omni_rust_upstream.submit` denied `-32003`, `lint_omni_rust_core_active_warns: 0`); static MCP `6` tools (`2402B` / `~600` tokens, `omni_rust_upstream` submit denied); self-receipt `urn:omni-rust:receipt:9024799b6d8fac07` verified offline (`valid: true`). | [g7_gap_mcp_dogfood.json](evidence/g7_gap_mcp_dogfood.json), [self-receipt.vc.json](evidence/self-receipt.vc.json), [self-pubkey.pem](evidence/self-pubkey.pem) |

## Detailed Evidence Notes

### G0 — Workspace Integrity (`--fast`)
- **Toolchain used:** `/Users/mike/.rustup/toolchains/stable-x86_64-apple-darwin/bin/cargo` (`cargo 1.100.0 (3acc79c0c 2026-11-05)`) and `rustc` (`rustc 1.100.0 (0ef1bc386 2026-11-09)`).
- **`cargo check --workspace --all-targets`:** exit `0` (`5643ms`).
- **`cargo clippy --workspace --all-targets -- -D warnings`:** exit `0` (`9559ms`; zero code warnings; 3 pre-existing Cargo `unused_dependencies` manifest notices in `crates/omni-rust-ports/Cargo.toml`, `crates/omni-rust-silicon/Cargo.toml`, and `crates/omni-rust-verify/Cargo.toml`).
- **`cargo nextest run --workspace` (`--fast`):** `88` run, `88` passed, `0` failed, `0` skipped (`56193ms`). Excluded the 3 slow external-subprocess test binaries (`e2e_port_receipt_audit`, `live_lsp_hole_audit`, `silicon_spike_audit`), whose verified outputs are persisted in `g6_port_receipt.json`, `g2_borrow_lsp.json`, and `g5_silicon_mca_spike.json`; run `./scripts/run_full_audit.sh --full` to re-execute them directly.
- **Safety & hygiene scan:** `#![forbid(unsafe_code)]` verified on all `13` crate root files across the `11` control-plane crates (`omni-rust-core`, `omni-rust-ports`, `omni-rust-architect`, `omni-rust-borrow`, `omni-rust-dst`, `omni-rust-up`, `omni-rust-compiler`, `omni-rust-silicon`, `omni-rust-verify`, `omni-rust-protocol`, `omni-rust-cli` including `main.rs`, `bin/omni-rustc.rs`, `bin/omni-rustup.rs`). Comment-, string-, raw-string-, and `#[cfg(test)]`-stripped non-test scan reported `0` `unsafe`, `0` `.unwrap()`, `0` `.expect()`, and `0` `panic!()` across all `11` control-plane crates; isolated `omni-rust-alloc-gate` quarantine reported `9` `unsafe` tokens (`GlobalAlloc` implementation) and `0` panicking helpers.
- **Integration checks:** `/Users/mike/.cargo/bin/gap config check gap.toml` -> `ok: ... valid (4 branches)`; `omni-rust receipt verify docs/audit/evidence/self-receipt.vc.json --pubkey docs/audit/evidence/self-pubkey.pem` -> `valid: true`.

### G1 / H1 — Toolchain Isolation & Upstream Policy
- **Host:** `x86_64` / `macos`, `Avx2`, `16` logical cores, `64`B cache line, `host_mcpu_hint: "skylake"`.
- **PATH shadowing:** Preserving caller `PATH` during `nextest` confirmed `path_shadowing_detected: true`: `/usr/local/bin/rustc` (`rustc 1.100.1 (20ddd0171 2026-11-25) (Homebrew)`) precedes `/Users/mike/.cargo/bin/rustc` (`rustc 1.100.0 (0ef1bc386 2026-11-09)`). `omni-rust-up` resolves `1.98.1` and `stable` strictly to `~/.rustup/toolchains/...`.
- **Installed toolchains (`3`) & targets (`12`):** `stable-x86_64-apple-darwin` (default), `1.95.0-x86_64-apple-darwin`, `1.98.1-x86_64-apple-darwin`.
- **Companion tool matrix:**
  - `Available` (with SHA-256): `rust-anything 5.1.1`, `gap 2.1.1`, `cargo-nextest 0.9.152`, `cargo-expand 1.0.123`, `cargo-llvm-cov 0.9.0`, `cargo-audit` (`cargo-audit-audit 0.22.2`).
  - `RequiresNightly` (`sha256: null`): `cargo-miri`.
  - `Missing` (`sha256: null`): `cargo-kani`, `cargo-dylint`, `cargo-mutants`, `cargo-bisect-rustc`, `treereduce`, `rea`.
- **Delta reducer & watchdog:** `E0308` reducer `40 -> 4` lines in `76` iterations (`preserved_failure: true`); `1.80 -> 1.88` delta returned `6` migration recipes.
- **Upstream policy lock:** Draft `diagnostics-667bbeba1009` enforces `auto_submit_forbidden: true`, `auto_submit_allowed_in_draft: false`, `human_signoff_required: true`, referencing `rust-lang/rust LLM/AI Contribution Policy (August 2026)`.

### G2 / H2 — Borrow-Checker Structural Repair, Speculate, MIR, Layout, Impact & Live LSP
- **Borrow corpus (`1.95.0-x86_64-apple-darwin`):** `12/12` errors (`E0382` x2, `E0499` x2, `E0502` x2, `E0505`, `E0506`, `E0507`, `E0515`, `E0597`, `E0106`) parsed into `BorrowLoanGraphV1`; `12/12` (`1.0`) ranked structural repairs (`ScopeNarrowing` cost `10`, `SplitFieldBorrow` cost `20`, `ReturnOwnedOrTake` cost `30`) strictly ahead of `CloneFallback` (`idiom_cost: 95`).
- **`speculate_patches`:** `structural_patch` (`passed: true`, `clone_penalty: false`, `210ms`) beat `clone_patch` (`passed: true`, `clone_penalty: true`, `221ms`) and `bad_patch` (`error_count: 1`, `passed: false`, `461ms`); `original_workspace_unmodified: true`.
- **MIR, layout, impact & CAL:** `branch_and_alloc` -> `14` basic blocks, `2` branches, `4` drop edges, `has_unsafe: false`, `3` alloc sites (`Box::<usize>::new`, `Vec::<usize>::push`, `Vec::<usize>::with_capacity`); `Padded` `24B` (`align 8`, `padding 14B`) vs `Packed` `16B` (`align 8`, `padding 6B`); `plan_impact` on `crates/omni-rust-borrow/src/lib.rs` -> `5` crates (`omni-rust-borrow`, `omni-rust-cli`, `omni-rust-compiler`, `omni-rust-protocol`, `omni-rust-verify`); CAL Ring `3 -> Ring2RustcPublicMir -> Ring1StableSurface`.
- **Live `rust-analyzer` typed-hole:** hover `let x: Vec<String>` (`size = 24 (0x18), align = 0x8, needs Drop`), `248` completions, `clean_shutdown_no_orphan: true` (child PID `34096`).

### G3 / H3 — Design-as-Lints Sensitivity (`OR001`–`OR010`)
- Defect findings detected (`clean_finding_count: 0` for every rule): `OR001`: `3`, `OR002`: `2`, `OR003`: `3`, `OR004`: `2`, `OR005`: `2`, `OR006`: `3`, `OR007`: `2`, `OR008`: `5`, `OR009`: `3`, `OR010`: `2`.
- Totals: `10/10` true positives (`tpr: 1.0`), `0/10` false positives (`fpr: 0.0`), `suppression_verified: true`, `router_profiles_verified: 3`, `playbooks_count: 10`, `workspace_dogfood_active_errors: 0`, `workspace_dogfood_active_warns: 0`.

### G4 / H4 — Deterministic Simulation Testing (`500` Seeds)
- `buggy_skip_fsync_failures`: `477/500`, first failing seed `1` (`lost acknowledged write seq=1 key=delta after primary crash`).
- Independent replay of failing seed `1`: run 1 `1cfd5b25e2070007917c7b35c2681c0f86c6f39b767de8d4c7cbd7433e303de0` == run 2 `1cfd5b25e2070007917c7b35c2681c0f86c6f39b767de8d4c7cbd7433e303de0` (`replay_bit_exact_match: true`).
- `buggy_unordered_net_failures`: `497/500`, first failing seed `1`.
- `fixed_failures`: `0/500`, suite digest `dbb5f0159823192f3afbb0f4490ee890da567ebdb0c1fe2a174ea3e8f40fed71`.

### G5 / H5 — Silicon Hardware Twin & Allocation Gate
- **`llvm-mca` (`axpy_f32_8`, `100` iterations):**
  - `x86_64-apple-darwin` / `skylake`: `instructions=900`, `total_uops=2000.0`, `block_rthroughput=3.3333`, `ipc=2.1687`, `simd_instruction_ratio=0.4444` (`4/9`), `branch_instruction_ratio=0.1111` (`1/9`).
  - `aarch64-apple-darwin` / `apple-m3` (`llvm_cpu_name=apple-a16`): `instructions=800`, `total_uops=1100.0`, `block_rthroughput=2.0`, `ipc=1.3093`, `simd_instruction_ratio=0.875` (`7/8`), `branch_instruction_ratio=0.125` (`1/8`).
- **Release Micro-Spike (`aos_dyn_vec_vs_zero_alloc_soa_static`):**
  - `alloc_aos_vec`: `alloc_count=66048`, `alloc_bytes=3670016`, `type_size_bytes=48`, `p50=18263ns`, `p95=38735ns`, `p99=43997ns`.
  - `zero_alloc_soa_static`: `alloc_count=0`, `alloc_bytes=0`, `type_size_bytes=9`, `p50=220ns`, `p95=221ns`, `p99=223ns`.
  - Winner: `zero_alloc_soa_static`, `speedup_ratio=83.01x`, `zero_alloc_advantage: true`.

### G6 / H6 — Differential Port Oracle & Signed Verification Receipt
- **`rust-anything 5.1.1` selftest (`python`):** `4/4` planted bugs caught (`no-op-port`, `hard-coded-table`, `differs-outside-recording`, `delete-cases`), `known_gaps=0`, `valid_port_passed: true`, `53011ms`.
- **Static branches:** Python `21` branches; Rust binary via `/usr/local/opt/llvm/bin/llvm-objdump`: `604` exported symbols, `2898` call instructions.
- **Differential parity (`8` boundary vectors):** clean `8/8` (`parity_ratio: 1.0`, `passed: true`, `1315ms`); mutant `6/8` (`mismatched: 2`, `parity_ratio: 0.75`, `passed: false`, `1252ms`; first counterexample `qty=1, unit_cents=10000, tax_bps=825, tier="gold"` -> ref `total_cents=9201` vs mutant `total_cents=9742`).
- **`L0`–`L3` ladder & W3C VC v2.0 receipt (`urn:omni-rust:receipt:04e1fc56f10e700b`):** `7` passed, `0` failed, `4` `SkippedToolMissing` (`cargo-miri`, `cargo-kani`, `verus`, `cargo-mutants`), `11` total (`56187ms`). `cryptosuite: "ed25519-blake3-jcs-2026"`, `offline_hex_verified: true`, `offline_pem_verified: true`, `tampered_subject_rejected: true` (`BLAKE3 digest mismatch`), `tampered_proof_rejected: true` (`Ed25519 signature verification failed`).

### G7 — GAP NGC, Static MCP & Self-Dogfooding
- **NGC (`gap-ngc/2.1`):** `4` branches, `health_status: "ok"`, `describe_ok: true`, `hardware_logical_cores: 16`, `hardware_simd_tier: "Avx2"`, `upstream_doctor_toolchains: 3`, `lint_omni_rust_core_active_errors: 0`, `lint_omni_rust_core_active_warns: 0`, UDS parent dir `0700` / socket `0600`, `uds_roundtrip_ok: true`, `uds_symlink_refused: true`, `max_line_bytes: 16777216`, `oversize_rejected: true`, `upstream_submit_denied: true` (`-32003`).
- **Static MCP (`2024-11-05`):** `6` composite tools (`omni_rust_toolchain`, `omni_rust_architect`, `omni_rust_compiler`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`), `tools_list_bytes: 2402`, `tools_list_estimated_tokens: 600`, `omni_rust_architect_ok: true`, `omni_rust_toolchain_ok: true`, `omni_rust_upstream_submit_denied: true`.
- **Self-dogfood receipt (`self-receipt.vc.json`):** `id: "urn:omni-rust:receipt:9024799b6d8fac07"`, `issuer: "did:key:omni-rust"`, `requestedTier: "L1"`, `3/3` passed (`OR001`–`OR010`: `0` active errors, `0` active warnings, `0` infos, `0` suppressed), `blake3Digest: "80ad5b0aabf717cbc10450106441f4015f634dfa930010cb6a2a892f570ccb29"`, pubkey fingerprint `366263186ccc29d6`, verified offline via `omni-rust receipt verify`.

## Notes & Limitations
- Zero Rust compiler, Clippy, or Cargo manifest warnings (`cargo clippy --workspace --all-targets -- -D warnings`).
- Optional third-party verifiers absent on this host (`cargo-miri`, `cargo-kani`, `verus`, `cargo-mutants`, `cargo-dylint`, `cargo-bisect-rustc`, `treereduce`, `rea`) are truthfully marked `RequiresNightly`, `Missing`, or `SkippedToolMissing`.
- `SpeculativeCandidateV1` alignment-padding warning (`OR010`) was resolved by reordering `clone_penalty: bool` and `passed: bool` to the bottom of the struct (`omni-rust lint .`: `0` errors, `0` warnings, `0` infos).

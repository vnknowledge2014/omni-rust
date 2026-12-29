# Omni-Rust

[![CI](https://github.com/vnknowledge2014/omni-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/ci.yml)
[![Pages](https://github.com/vnknowledge2014/omni-rust/actions/workflows/pages.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/pages.yml)
[![Release](https://github.com/vnknowledge2014/omni-rust/actions/workflows/release.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/release.yml)

**Docs Portal:** [English](https://vnknowledge2014.github.io/omni-rust/) · [Tiếng Việt](https://vnknowledge2014.github.io/omni-rust/vi/) · [`DESIGN.md`](DESIGN.md) · [`CHANGELOG.md`](CHANGELOG.md)

> **Architecture-first, compiler-backed, silicon-aware, and cryptographically verified Rust engineering suite** — built with `#![forbid(unsafe_code)]` across 11/12 crates, exposing three unified CLIs (`omni-rust`, `omni-rustup`, `omni-rustc`), a GAP v2.1.0 NGC peer server (`stdio://` + owner-only `unix://`), and a compact 6-tool static MCP server (~600 tokens).
>
> **Bộ công cụ kỹ thuật Rust theo hướng kiến trúc trước, tích hợp trực tiếp trình biên dịch/LSP, mô hình hóa vi kiến trúc CPU (`llvm-mca`), kiểm thử mô phỏng tất định (DST), và chứng thực kết quả bằng chữ ký mật mã W3C VC v2.0** — thiết kế 4 vòng cô lập, zero-coupling với GAP v2.1.0 và tuân thủ nghiêm ngặt Chính sách AI/LLM tháng 8/2026 của `rust-lang/rust`.

---

## 4-Ring Architecture / Kiến trúc 4 Vòng

```text
Ring 0 (Pure Core)        omni-rust-core          Schemas, hardware catalog, version catalog (1.70–1.100+),
                                           Ed25519 + BLAKE3 canonical-JSON W3C VC v2.0 receipts
Ring 1 (Capabilities)     omni-rust-ports         Clock, Fs, Process (no-shell argv + timeout + cap), Rng
                          omni-rust-alloc-gate    ONLY crate with `unsafe` (GlobalAlloc CountingAllocator)
Ring 2 (Pure Engines)     omni-rust-architect     8-axis ADR router, 10 playbooks, OR001–OR010 syn AST lints
                          omni-rust-borrow        Borrow loan graphs (E0382–E0621), ranked structural repairs, MIR
                          omni-rust-dst           Seeded ChaCha8 SimClock / SimNet / SimFs + BLAKE3 trace WAL
Ring 3 (Adapters)         omni-rust-up            PATH-shadow-immune resolver, doctor, matrix, delta reducer,
                                           policy-locked Upstream Inbox
                          omni-rust-compiler      3-ring CAL, warm rust-analyzer LSP, speculative overlays,
                                           exact type layout probe, reverse-BFS impact planner
                          omni-rust-silicon       Multi-arch `llvm-mca` modeling & release Micro-Spike Arena
                          omni-rust-verify        L0–L3 ladder, rust-anything/REA parity oracle, receipt signer
Ring 4 (Edge & CLIs)      omni-rust-protocol      GAP NGC JSON-RPC 2.0 (stdio:// & 0700/0600 unix://) +
                                           compact 6-tool static MCP server (16 MiB frame cap)
                          omni-rust-cli           Unified binaries: `omni-rust`, `omni-rustup`, `omni-rustc`
```

---

## Verified Evidence Summary / Kết quả kiểm chứng thực tế

All metrics below are copied directly from real audit outputs in [`docs/audit/evidence/`](docs/audit/evidence/):

| Gate | Evidence File | Key Verified Result |
| :--- | :--- | :--- |
| **G1 — Toolchain & Host** | [`g1_toolchain_host.json`](docs/audit/evidence/g1_toolchain_host.json) | `path_shadowing_detected: true` resolved cleanly via `rustup`; **3** toolchains (`stable`, `1.95.0`, `1.98.1`), **9** LLVM tools, **12** installed targets, **13** companion tools audited truthfully; `E0308` delta reducer `40 -> 4` lines in `76` iterations; version delta `1.80 -> 1.88` yields `6` recipes. |
| **G2 — Borrow, CAL & LSP** | [`g2_borrow_lsp.json`](docs/audit/evidence/g2_borrow_lsp.json) | **12** borrow corpus cases parsed & ranked with structural repairs ahead of `.clone()` fallback (`cost 95`); live `rust-analyzer` hover (`let x: Vec<String>`) & completion (`248` items) with clean shutdown (zero orphans); reverse-BFS impact planner verified (`crates/omni-rust-borrow/src/lib.rs -> 5 impacted crates`). |
| **G3 — Design-as-Lints** | [`g3_lint_sensitivity.json`](docs/audit/evidence/g3_lint_sensitivity.json) | **10/10** rules (`OR001`–`OR010`): `TPR = 1.0`, `FPR = 0.0`, suppression verified, **10** playbooks, workspace active errors `0`. |
| **G4 — 500-Seed DST** | [`g4_dst_500seeds.json`](docs/audit/evidence/g4_dst_500seeds.json) | Buggy `skip_fsync`: **477/500** failures caught; buggy `unordered_net`: **497/500** failures caught; **bit-exact** replay BLAKE3 match (`1cfd5b25...de0`); fixed WAL: **0/500** failures (`dbb5f015...d71`). |
| **G5 — Silicon & Micro-Spike** | [`g5_silicon_mca_spike.json`](docs/audit/evidence/g5_silicon_mca_spike.json) | Multi-arch `llvm-mca` on `axpy_f32_8`: `skylake` (`IPC 2.17`, `SIMD 4/9`) & `apple-m3` (`IPC 1.31`, `SIMD 7/8`). Release spike `zero_alloc_soa_static` vs `alloc_aos_vec`: **83.01×** faster (`p50 220ns` vs `18263ns`), **`0` allocs (`0 B`)** vs `66,048` allocs (`3,670,016 B`), `9 B` vs `48 B`. |
| **G6 — Port Oracle & Receipt** | [`g6_port_receipt.json`](docs/audit/evidence/g6_port_receipt.json) | `rust-anything 5.1.1` selftest: **4/4** planted bugs caught (`0` known gaps); differential parity clean **8/8 (100%)**, mutant rejected (**2/8** mismatched); L0–L3 ladder recorded missing optional tools honestly (`SkippedToolMissing`); W3C VC v2.0 `ed25519-blake3-jcs-2026` receipt verified offline (PEM + hex) and failed closed on 1-byte subject & proof tampers. |
| **G7 — GAP NGC & MCP** | [`g7_gap_mcp_dogfood.json`](docs/audit/evidence/g7_gap_mcp_dogfood.json) | NGC `gap-ngc/2.1`: **4** branches (`omni_rustc`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`), owner-only UDS (`0700` dir / `0600` socket) round-trip ok, symlink refused, `16 MiB` oversize rejected, `omni_rust_upstream.submit` denied (`-32003`), `lint_omni_rust_core_active_warns: 0`. Compact static MCP: **6** tools, `tools/list` = **`2402` bytes (~`600` tokens)**. |
| **Self-Dogfood Receipt** | [`self-receipt.vc.json`](docs/audit/evidence/self-receipt.vc.json) | Live `omni-rust verify --path . --tier L1 --skip-cargo-check` passed (`0` errors, `0` warnings across `OR001`–`OR010`), signed with OS `/dev/urandom` Ed25519 seed (pubkey [`self-pubkey.pem`](docs/audit/evidence/self-pubkey.pem), fingerprint `366263186ccc29d6`, digest `80ad5b0aabf717cbc10450106441f4015f634dfa930010cb6a2a892f570ccb29`), verified offline via `omni-rust receipt verify`. |

---

## Build & Install / Biên dịch

Use the rustup toolchain (1.88+ / 1.100.0):

```bash
~/.cargo/bin/cargo build -p omni-rust-cli
```

Binaries produced under `target/debug/` (or your chosen `CARGO_TARGET_DIR`):
- `omni-rust` — Unified CLI + GAP NGC (`serve-ngc`) + MCP (`serve-mcp`)
- `omni-rustup` — Toolchain doctor, MSRV resolver, compat matrix, version delta, Upstream Inbox
- `omni-rustc` — Compiler Abstraction Layer (CAL), borrow graphs, LSP typed holes, speculative overlays, MIR, layout, blast-radius impact

---

## CLI Quick Reference / Hướng dẫn CLI nhanh

```bash
# 1. Host & toolchain audit (immune to PATH shadowing)
omni-rust doctor --json
omni-rustup resolve --msrv 1.88.0 --json
omni-rustup watch --from 1.80.0 --to 1.88.0 --json
omni-rustup matrix --path . --json

# 2. Architecture routing & Design-as-Lints (OR001–OR010)
omni-rust arch --preset security --msrv 1.88.0 --edition 2024 --json
omni-rust lint . --json

# 3. Compiler, borrow-checker loan graphs, LSP holes, layout & impact
omni-rustc check . --json
omni-rustc borrow diagnostics.json --source src/lib.rs --json
omni-rustc hole src/lib.rs 12 8 --workspace . --json
omni-rustc layout --file src/types.rs --types Header,Frame --json
omni-rustc impact crates/omni-rust-borrow/src/lib.rs --workspace . --json
omni-rustc mir src/hot.rs --json
omni-rustc speculate --workspace . --proposals proposals.json --json

# 4. DST, silicon modeling & differential port oracle
omni-rust dst --seeds 500 --json
omni-rust silicon inspect --symbol axpy_f32_8 --targets x86_64-apple-darwin:skylake,aarch64-apple-darwin:apple-m3 --json
omni-rust silicon spike --warmup 100 --samples 500 --json
omni-rust port selftest --json
omni-rust port branches src/lib.rs --json

# 5. Verification ladder & offline W3C VC v2.0 receipt verification
omni-rust verify --path . --tier L1 --skip-cargo-check \
  --receipt docs/audit/evidence/self-receipt.vc.json \
  --pubkey docs/audit/evidence/self-pubkey.pem
omni-rust receipt verify docs/audit/evidence/self-receipt.vc.json \
  --pubkey docs/audit/evidence/self-pubkey.pem

# 6. Servers (GAP NGC & compact 6-tool MCP)
omni-rust serve-ngc                          # NDJSON JSON-RPC 2.0 over stdio://
omni-rust serve-ngc --unix /tmp/rb/ngc.sock  # Owner-only unix:// (0700 dir, 0600 socket)
omni-rust serve-mcp                          # Compact 6-tool static MCP over stdio
```

---

## GAP v2.1.0 Integration / Tích hợp GAP v2.1.0

[`gap.toml`](gap.toml) mounts 4 hash-pinned branches:
- `omni_rust` (`protocol = "peer"`, `transport = "stdio"`, `args = ["serve-ngc"]`, pinned `sha256`)
- `rust_lsp` (`protocol = "lsp"`, pinned non-symlink `rust-analyzer`)
- `code` (`protocol = "code"`, `retrieval_mode = "vectorless"`, `repo_id = "omni-rust"`)
- `docs` (`protocol = "docs"`, `root_dir = "skills/omni-rust"`, `retrieval_mode = "vectorless"`)

Companion Cedar policy: [`policies/omni-rust.cedar`](policies/omni-rust.cedar) (11 compiled policies enforcing default-deny, dual human approval for `unsafe-quarantine`, and unconditional denial of `upstream.submit` / auto-PR actions).

```bash
gap config check gap.toml
gap policy check \
  --schema /Users/mike/Documents/GraphProtocol/policies/schema.cedarschema \
  --policy policies/omni-rust.cedar
```

> **Note:** After rebuilding `omni-rust` (e.g., to `target/release/omni-rust`), update `endpoint` and `sha256` (`shasum -a 256 <binary>`) in `gap.toml`.

---

## August 2026 Rust AI/LLM Contribution Policy / Chính sách đóng góp AI tháng 8/2026

> **HARD POLICY LOCK (`rust-lang/rust LLM/AI Contribution Policy (August 2026)`):**
>
> Automated PR, issue, or bug-report submission to upstream `rust-lang` repositories is **unconditionally forbidden** across every layer:
> - `omni-rust-up`: `AUTO_SUBMIT_FORBIDDEN = true`, `UpstreamDraftV1.auto_submit_allowed` is always `false`, `human_signoff_required` is always `true`.
> - `omni-rust-protocol`: `Mutate omni_rust_upstream.submit` (NGC) returns JSON-RPC `-32003`; MCP `omni_rust_upstream` `op: "submit"` returns `isError: true`.
> - `omni-rust-cli`: `omni-rust upstream submit` and `omni-rustup upstream submit` always exit with code `3`.
> - `policies/omni-rust.cedar`: unconditional `forbid` rule `forbid-omni-rust-upstream-submit-always`.
>
> Use `omni-rust upstream draft` / `omni-rustup upstream draft` to package human-review-only drafts (`REPORT.md`, `mcve.rs`, `metadata.json`, `ai_policy_checklist.md`) inside your local Upstream Inbox (`.omni-rust/upstream-inbox`).

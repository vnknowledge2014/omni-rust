# Omni-Rust — Agent-Native Rust & Rustup Ecosystem

[![CI](https://github.com/vnknowledge2014/omni-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/ci.yml)
[![Pages](https://github.com/vnknowledge2014/omni-rust/actions/workflows/pages.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/pages.yml)
[![Release](https://github.com/vnknowledge2014/omni-rust/actions/workflows/release.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/release.yml)

> **Languages:** **English** · [Tiếng Việt (README.vi.md)](README.vi.md)

**Omni-Rust (`v0.2.0`)** is an Apache-2.0, architecture-first, compiler-backed, silicon-aware, and cryptographically verified Rust & `rustup` ecosystem built for AI agents and LLMs. Instead of forking `rustc`, Omni-Rust wraps official `rustup`, `rustc`, and `rust-analyzer` inside a **`4`-ring concentric control plane** enforcing `#![forbid(unsafe_code)]` across **`13/13` control-plane crate roots** (`11/12` workspace crates, isolating test-only `GlobalAlloc` counting inside `omni-rust-alloc-gate`), uniting **CAL 3-ring compiler integration** (`Ring 3 → Ring 2 rustc_public → Ring 1 Stable`), an **8-axis System Design / DSA / Paradigm router** with **`OR001`–`OR010` AST Design-as-Lints** (`10/10` TPR, `0/10` FPR), **500-seed unbiased Deterministic Simulation Testing (DST)**, a **multi-arch `llvm-mca` Silicon Twin & release Micro-Spike Arena** (**`83.01×`** zero-alloc SoA speedup), a **`rust-anything 5.1.1` / static-branch (`REA`) differential oracle**, offline-verifiable **W3C VC v2.0 `Ed25519` + `BLAKE3` receipts**, **GAP v2.2.0 NGC (`stdio://` & `0700`/`0600` `unix://`)** + **static 6-tool MCP (`~600` tokens)** + **`11` compiled Cedar policies**, a **6-lab Interactive Visual Playground** (static on GitHub Pages + live local `web/serve.py` engine), and a policy-locked **Upstream Inbox** complying with the **`rust-lang/rust` LLM/AI Contribution Policy (August 2026)**.

**Status (`v0.2.0` · `2026-12-30`):** All **`8` scientific audit gates (`G0`–`G7`) PASS** ([`docs/audit/evidence/`](docs/audit/evidence/)), **`CI` / `Pages` / `Release` workflows green across Linux (`x86_64` + `aarch64`), macOS (`x86_64` + `aarch64` + Universal `lipo`), and Windows (`x86_64-pc-windows-msvc`)** with **`16` verified release assets** ([`v0.2.0` Release](https://github.com/vnknowledge2014/omni-rust/releases/tag/v0.2.0)): `G0` `clippy -D warnings` `0` code & `0` manifest warns, `90/91` full + `88/88` fast (`gap 2.2.0` + `gap doctor` `23 ok, 0 warn, 0 fail` verified), `13/13` `#![forbid(unsafe_code)]`; `G1` live PATH shadowing caught, `3` toolchains, `9` LLVM tools, `ddmin` `E0308` `40 → 4` lines (`76` iters); `G2` `12/12` real borrow errors ranked structural `#1`, live `rust-analyzer` hover `let x: Vec<String>` + `248` completions (`0` orphans); `G3` `OR001`–`OR010` `10/10` TP (`TPR = 1.0`), `0/10` FP (`FPR = 0.0`); `G4` blind `500`-seed DST `skip_fsync` `477/500`, `unordered_net` `497/500`, bit-exact `BLAKE3` replay, fixed `0/500`; `G5` `skylake` (`IPC 2.17`, `SIMD 4/9`) + `apple-m3` (`IPC 1.31`, `SIMD 7/8`) `llvm-mca` live, spike `0` vs `66,048` allocs, `220ns` vs `18,263ns` (**`83.01×`**); `G6` `rust-anything 5.1.1` `4/4` caught, parity `8/8` clean vs `6/8` mutant, `1`-byte VC tamper rejected; `G7` NGC `4` branches (`0700`/`0600` UDS, submit denied `-32003`), static MCP `6` tools (`2402 B` / `~600 tok`), `11` Cedar policies. Live Bilingual Portal (EN / VI, **26 pages**, redesigned with Taste-Skill v2.1.5 × Primer-Craft v3.1.0): [English Docs](https://vnknowledge2014.github.io/omni-rust/) · [Vietnamese Docs](https://vnknowledge2014.github.io/omni-rust/vi/) · [6-Lab Visual Playground](https://vnknowledge2014.github.io/omni-rust/learn/playground.html) · [Visual Primers](https://vnknowledge2014.github.io/omni-rust/learn/primers.html) · [8-Lesson Tour](https://vnknowledge2014.github.io/omni-rust/learn/tour.html) · [Deep-Wiki](https://vnknowledge2014.github.io/omni-rust/wiki/) · [AI Agent Skill (`omni-rust.zip`)](https://vnknowledge2014.github.io/omni-rust/agents/agent-skill.html) · [`/llms.txt`](https://vnknowledge2014.github.io/omni-rust/llms.txt) · [`DESIGN.md`](DESIGN.md) · [`CHANGELOG.md`](CHANGELOG.md).

---

## Quick Installation (Prebuilt Binaries, Cargo CLI, Rust Crates & Agent Skill)

Omni-Rust targets **Rust `1.88.0+`** (`edition = "2024"`, `resolver = "3"`, tested through `1.100.0+`).

```bash
# 1. Ensure rustup proxies take priority over Homebrew/system rustc
export PATH="$HOME/.cargo/bin:$PATH"

# 2. Install the 3 unified binaries (omni-rust, omni-rustup, omni-rustc) from Git
cargo install --git https://github.com/vnknowledge2014/omni-rust omni-rust-cli --locked
omni-rust --version && omni-rustup doctor --json

# 3. Or download prebuilt cross-platform archives (Linux x86_64/ARM64, macOS x86_64/ARM64/Universal, Windows x86_64):
#    https://github.com/vnknowledge2014/omni-rust/releases/tag/v0.2.0

# 4. Install the Omni-Rust Agent Skill (agentskills.io specification)
mkdir -p ~/.agents/skills && cp -R skills/omni-rust ~/.agents/skills/omni-rust
```

Add Omni-Rust library crates to an external Rust project in `Cargo.toml`:

```toml
[dependencies]
omni-rust-core = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-ports = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-architect = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-borrow = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-dst = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-up = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-compiler = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-silicon = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-verify = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-protocol = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
```

---

## What Is Included in Omni-Rust `v0.2.0`

1. **PATH-Shadow-Immune Toolchain Wrapper (`omni-rust-up`):** Detects Homebrew/system `rustc` shadowing, resolves exact MSRV/channel toolchains via `rustup`, discovers `9` LLVM tools and `13` companion tools truthfully, runs a non-mutating multi-toolchain compatibility `matrix`, surfaces version-tagged migration recipes (`watch --from 1.80.0 --to 1.88.0 → 6` recipes), minimizes bug reproducers via `ddmin` (`40 → 4` lines in `76` iterations), and packages human-review drafts in `.omni-rust/upstream-inbox/`.
2. **CAL 3-Ring Compiler Integration, Borrow Repair & Live LSP (`omni-rust-compiler`, `omni-rust-borrow`):** Emits versioned canonical schemas (`v1.0.0`) degrading gracefully across `Ring 3 → Ring 2 rustc_public → Ring 1 Stable`; parses `12/12` real borrow-checker errors (`E0382`–`E0621`) and ranks structural repairs ahead of `.clone()` (`cost 95`); wraps `rust-analyzer` with an RAII `Drop` guard (`0` orphans); verifies candidate patches in isolated speculative overlays; probes exact struct padding via `offset_of!`; and plans blast-radius tests via reverse-BFS over `cargo metadata`.
3. **8-Axis Paradigm/DSA Router & `OR001`–`OR010` Design-as-Lints (`omni-rust-architect`):** Routes modules across 8 constraint axes before code generation (blocking 5 lethal anti-synergies and encoding 5 Golden Synergy Chains + 10 playbooks) and enforces 10 `syn` 2.x AST + Cargo layering rules achieving **`10/10` TP (`TPR = 1.0`)** and **`0/10` FP (`FPR = 0.0`)** with `0` workspace errors/warns.
4. **Unbiased 500-Seed DST & Multi-Arch Silicon Twin (`omni-rust-dst`, `omni-rust-silicon`, `omni-rust-alloc-gate`):** Drives virtual `SimClock`, `SimNet`, and `SimFs` crash/torn-write injection from one `ChaCha8Rng` `u64` seed with bit-exact `BLAKE3` replay; models rustup-emitted assembly on `x86_64 skylake` and `aarch64 apple-m3` via `llvm-mca`; and benchmarks release variants under the isolated `GlobalAlloc` counting quarantine (`zero_alloc_soa_static` vs `alloc_aos_vec`: **`83.01×`** faster, `0` vs `66,048` allocs).
5. **Differential Port Oracle & W3C VC v2.0 Receipts (`omni-rust-verify`, `omni-rust-core`):** Runs `rust-anything 5.1.1` selftest (`4/4` bugs caught) and static-branch (`REA`) differential parity (`8/8` clean vs `6/8` mutant), reports missing optional provers truthfully (`SkippedToolMissing`), and signs canonical-JSON `ed25519-blake3-jcs-2026` W3C VC v2.0 receipts verified offline (rejecting 1-byte tampers in both `credentialSubject` and `proofValue`).
6. **Zero-Coupling GAP v2.2.0 NGC, Static MCP, Apple-Keynote Video Showcase & 6-Lab Visual Playground (`omni-rust-protocol`, `web/`, `video/`):** Mounts `4` hash-pinned NGC branches (`stdio://` + owner-only `0700`/`0600` `unix://`, symlink refused, `16 MiB` frame cap), exposes a fixed `6`-tool MCP schema (`2402 B` / `~600` tokens), compiles `11` Cedar policies (`policies/omni-rust.cedar`), and ships a **26-page EN/VI portal** redesigned with **Taste-Skill v2.1.5 × Primer-Craft v3.1.0** featuring a **27s 1080p Apple-style launch commercial** ([`omni-rust-launch.mp4`](web/assets/media/omni-rust-launch.mp4)), a **34s 6-chapter interactive feature demo** ([`omni-rust-demo.mp4`](web/assets/media/omni-rust-demo.mp4)), editable **HyperFrames** projects ([`video/`](video/README.md)) with CC0 `IskakovDamir/apple-motion` 120 BPM audio, self-hosted **GSAP 3.15 + ScrollTrigger + Lenis 1.3.26** sticky keynote scene, **6-lab Interactive Visual Playground** (optional live local `web/serve.py` CSRF-pinned bridge with HTTP `206` byte-range video streaming), interactive 8-axis router, 4 visual primers, 8-lesson tour, filterable 49-entry Deep-Wiki, and `omni-rust.zip`.

---

## 4-Ring Concentric Architecture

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

## Verified Scientific Audit Gates (`G0`–`G7`)

All metrics below are taken directly from real audit outputs in [`docs/audit/evidence/`](docs/audit/evidence/):

| Gate | Evidence File | Key Verified Result |
| :--- | :--- | :--- |
| **G0 — Workspace Integrity** | [`g0_workspace.json`](docs/audit/evidence/g0_workspace.json) | `clippy --workspace --all-targets -- -D warnings`: `0` code & `0` manifest warns; `nextest`: `90/91` full + `88/88` fast (`gap 2.2.0` + `gap doctor` `23 ok, 0 warn, 0 fail` verified); `13/13` control-plane roots enforce `#![forbid(unsafe_code)]`. |
| **G1 — Toolchain & Host** | [`g1_toolchain_host.json`](docs/audit/evidence/g1_toolchain_host.json) | `path_shadowing_detected: true` resolved cleanly via `rustup`; **3** toolchains (`stable`, `1.95.0`, `1.98.1`), **9** LLVM tools, **12** installed targets, **13** companion tools audited truthfully; `E0308` delta reducer `40 → 4` lines in `76` iterations; version delta `1.80 → 1.88` yields `6` recipes. |
| **G2 — Borrow, CAL & LSP** | [`g2_borrow_lsp.json`](docs/audit/evidence/g2_borrow_lsp.json) | **12/12** borrow corpus cases parsed & ranked with structural repairs ahead of `.clone()` fallback (`cost 95`); live `rust-analyzer` hover (`let x: Vec<String>`) & completion (`248` items) with clean shutdown (`0` orphans); reverse-BFS impact planner (`crates/omni-rust-borrow/src/lib.rs → 5` impacted crates). |
| **G3 — Design-as-Lints** | [`g3_lint_sensitivity.json`](docs/audit/evidence/g3_lint_sensitivity.json) | **10/10** rules (`OR001`–`OR010`): `TPR = 1.0`, `FPR = 0.0`, suppression verified, **10** playbooks, workspace active errors `0`, warns `0`. |
| **G4 — 500-Seed DST** | [`g4_dst_500seeds.json`](docs/audit/evidence/g4_dst_500seeds.json) | Buggy `skip_fsync`: **477/500** failures caught; buggy `unordered_net`: **497/500** failures caught; **bit-exact** replay `BLAKE3` match (`1cfd5b25...de0`); fixed WAL: **0/500** failures (`dbb5f015...d71`). |
| **G5 — Silicon & Micro-Spike** | [`g5_silicon_mca_spike.json`](docs/audit/evidence/g5_silicon_mca_spike.json) | Multi-arch `llvm-mca` on `axpy_f32_8`: `skylake` (`IPC 2.17`, `SIMD 4/9`) & `apple-m3` (`IPC 1.31`, `SIMD 7/8`). Release spike `zero_alloc_soa_static` vs `alloc_aos_vec`: **83.01×** faster (`p50 220ns` vs `18263ns`), **`0` allocs (`0 B`)** vs `66,048` allocs (`3,670,016 B`), `9 B` vs `48 B`. |
| **G6 — Port Oracle & Receipt** | [`g6_port_receipt.json`](docs/audit/evidence/g6_port_receipt.json) | `rust-anything 5.1.1` selftest: **4/4** planted bugs caught (`0` known gaps); differential parity clean **8/8 (100%)**, mutant rejected (**2/8** mismatched); L0–L3 ladder recorded missing optional tools honestly (`SkippedToolMissing`); W3C VC v2.0 `ed25519-blake3-jcs-2026` receipt verified offline (PEM + hex) and failed closed on 1-byte subject & proof tampers. |
| **G7 — GAP NGC & MCP** | [`g7_gap_mcp_dogfood.json`](docs/audit/evidence/g7_gap_mcp_dogfood.json) | NGC `gap-ngc/2.1`: **4** branches (`omni_rustc`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`), owner-only UDS (`0700` dir / `0600` socket) round-trip ok, symlink refused, `16 MiB` oversize rejected, `omni_rust_upstream.submit` denied (`-32003`), `lint_omni_rust_core_active_warns: 0`. Compact static MCP: **6** tools, `tools/list` = **`2402` bytes (~`600` tokens)**. |
| **Self-Dogfood Receipt** | [`self-receipt.vc.json`](docs/audit/evidence/self-receipt.vc.json) | Live `omni-rust verify --path . --tier L1 --skip-cargo-check` passed (`0` errors, `0` warnings across `OR001`–`OR010`), signed with OS `/dev/urandom` Ed25519 seed (pubkey [`self-pubkey.pem`](docs/audit/evidence/self-pubkey.pem), fingerprint `366263186ccc29d6`, digest `80ad5b0aabf717cbc10450106441f4015f634dfa930010cb6a2a892f570ccb29`), verified offline via `omni-rust receipt verify`. |

---

## CLI Quick Reference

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

## GAP v2.2.0 NGC, Static MCP & Cedar Governance

[`gap.toml`](gap.toml) mounts `4` hash-pinned branches:
- `omni_rust` (`protocol = "peer"`, `transport = "stdio"`, `args = ["serve-ngc"]`, pinned `sha256`)
- `rust_lsp` (`protocol = "lsp"`, pinned non-symlink `rust-analyzer`)
- `code` (`protocol = "code"`, `retrieval_mode = "vectorless"`, `repo_id = "omni-rust"`)
- `docs` (`protocol = "docs"`, `root_dir = "skills/omni-rust"`, `retrieval_mode = "vectorless"`)

Companion Cedar policy: [`policies/omni-rust.cedar`](policies/omni-rust.cedar) (`11` compiled policies enforcing default-deny, dual human approval for `unsafe-quarantine`, and unconditional denial of `upstream.submit` / auto-PR actions).

```bash
gap config check gap.toml
gap doctor --config gap.toml
gap policy check \
  --schema ../GraphProtocol/policies/schema.cedarschema \
  --policy policies/omni-rust.cedar
```

> **Note:** After rebuilding `omni-rust` (e.g., to `target/release/omni-rust`), update `endpoint` and `sha256` (`shasum -a 256 <binary>`) in `gap.toml`.

---

## August 2026 Rust AI/LLM Contribution Policy Lock

> **HARD POLICY LOCK (`rust-lang/rust LLM/AI Contribution Policy (August 2026)`):**
>
> Automated PR, issue, or bug-report submission to upstream `rust-lang` repositories is **unconditionally forbidden** across every layer:
> - `omni-rust-up`: `AUTO_SUBMIT_FORBIDDEN = true`, `UpstreamDraftV1.auto_submit_allowed` is always `false`, `human_signoff_required` is always `true`.
> - `omni-rust-protocol`: `Mutate omni_rust_upstream.submit` (NGC) returns JSON-RPC `-32003`; MCP `omni_rust_upstream` `op: "submit"` returns `isError: true`.
> - `omni-rust-cli`: `omni-rust upstream submit` and `omni-rustup upstream submit` always exit with code `3`.
> - `policies/omni-rust.cedar`: unconditional `forbid` rule `forbid-omni-rust-upstream-submit-always`.
>
> Use `omni-rust upstream draft` / `omni-rustup upstream draft` to package human-review-only drafts (`REPORT.md`, `mcve.rs`, `metadata.json`, `ai_policy_checklist.md`) inside your local Upstream Inbox (`.omni-rust/upstream-inbox`).

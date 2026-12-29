# Changelog

All notable changes to **Omni-Rust** (`omni-rust`, `omni-rustup`, `omni-rustc`) are documented in this file.

## [0.1.0] — 2026-12-30

### Added
- **4-Ring Concentric 12-Crate Workspace** (`edition = "2024"`, MSRV `1.88.0`, `#![forbid(unsafe_code)]` across all 13 control-plane crate roots; `omni-rust-alloc-gate` isolated as test-only `GlobalAlloc` quarantine):
  - Ring 0: `omni-rust-core` (canonical v1 schemas, `HardwareProfile`, 19-entry Version-Tagged Rust Catalog `1.70`–`1.100+`, pure-Rust W3C VC v2.0 `Ed25519` + `BLAKE3` receipt signer/verifier).
  - Ring 1: `omni-rust-ports` (capability traits + direct-argv scrubbed OS adapters).
  - Ring 2: `omni-rust-architect` (8-axis Constraint Router, 5 Golden Synergy Chains, 5 Lethal Anti-Synergies, Falsification Matrix, 10 Playbooks, `OR001`–`OR010` `syn` AST Design-as-Lints), `omni-rust-borrow` (borrow loan-graph parser, structural repair ranker, MIR summary parser), `omni-rust-dst` (seeded `SimClock`, `SimNet`, `SimFs` crash/fsync/torn-write simulation + WAL fixture).
  - Quarantine: `omni-rust-alloc-gate` (`CountingAllocator`, `measure_allocs`, `assert_zero_allocs`).
  - Ring 3: `omni-rust-up` (PATH-shadowing-proof `rustup` resolver, LLVM auto-discovery, multi-toolchain watchdog matrix, `ddmin` delta reducer, policy-locked Upstream Inbox citing Rust Aug 2026 AI Policy), `omni-rust-compiler` (CAL 3-ring orchestrator, warm `rust-analyzer` RAII typed-hole daemon, speculative overlay checker, stable layout probe, reverse-BFS impact planner), `omni-rust-silicon` (live multi-arch `llvm-mca` Silicon Twin + release Micro-Spike Arena), `omni-rust-verify` (`L0`–`L3` verification ladder, `rust-anything 5.1.1` / static branch oracle, VC receipt builder).
  - Ring 4: `omni-rust-protocol` (GAP NGC `gap-ngc/2.1` JSON-RPC 2.0 over `stdio://` and `0700`/`0600` `unix://` + compact 6-tool static MCP server `~600` tokens), `omni-rust-cli` (`omni-rust`, `omni-rustup`, `omni-rustc`).
- **GAP v2.1 Integration & Agent Skill:** `gap.toml` (4 branches: `omni_rust`, `rust_lsp`, `code`, `docs`), `policies/omni-rust.cedar` (11 compiled Cedar policies), and `skills/omni-rust/` (`SKILL.md` + 4 playbooks).
- **Bilingual EN/VI Documentation Portal (`web/`):** 12 EN + 12 VI pages (`24` HTML pages + `vi.html`), `DESIGN.md`, 5 localized editorial SVG diagrams, interactive 8-axis router, 4 visual primers, 8-lesson tour sandbox, Deep-Wiki knowledge graph, and `web/build_site.py --check` offline validator.
- **Hardened CI/CD & Release Automation:** SHA-pinned GitHub Actions workflows (`.github/workflows/ci.yml`, `pages.yml`, `release.yml`) for multi-OS CI, GitHub Pages deployment, and Linux/macOS (Universal `lipo`)/Windows release artifacts.

### Verified Audit Highlights (`docs/audit/evidence/`)
- **G0:** `cargo clippy --workspace --all-targets -- -D warnings` — 0 code warnings, 0 manifest warnings; `90/91` full + `88/88` fast (`toolchain_host_audit` fixed for `gap 2.x`); `omni-rust lint .` — 0 errors, 0 warnings, 0 infos.
- **G1 / H1:** Live PATH shadowing detected (`Homebrew 1.100.1` vs `rustup 1.100.0`), `ddmin` reduced 40-line `E0308` to 4 lines, `AUTO_SUBMIT_FORBIDDEN = true`.
- **G2 / H2:** 12/12 real borrow errors parsed & non-`.clone()` structural repairs ranked first; live `rust-analyzer` hover (`let x: Vec<String>`) & 248 completions; zero orphans.
- **G3 / H3:** `OR001`–`OR010` 10/10 TP (`TPR = 1.0`), 0/10 FP (`FPR = 0.0`).
- **G4 / H4:** Unbiased 500-seed DST: `skip_fsync` 477/500, `unordered_net` 497/500, bit-exact `BLAKE3` replay match, `fixed` 0/500.
- **G5 / H5:** Live `llvm-mca` on `skylake` & `apple-m3`; release Micro-Spike `zero_alloc_soa_static` (`0` allocs, `p50=220ns`) vs `alloc_aos_vec` (`66,048` allocs, `p50=18,263ns`) = **83.01× speedup**.
- **G6 / H6:** Live `rust-anything 5.1.1` selftest 4/4 bugs caught; clean parity 8/8 vs mutant 6/8 rejected; W3C VC v2.0 offline verified & 1-byte tamper rejected.
- **G7:** NGC 4 branches (`0700`/`0600` UDS, `submit` denied `-32003`), MCP 6 tools (`2402 B` / `~600` tokens), self-receipt `urn:omni-rust:receipt:9024799b6d8fac07` valid offline.

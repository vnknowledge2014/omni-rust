# Changelog

All notable changes to **Omni-Rust** (`omni-rust`, `omni-rustup`, `omni-rustc`) are documented in this file.

## [0.2.0] — 2026-12-30

### Added
- **6-Lab Interactive Visual Playground (`web/learn/playground.html`, `web/vi/learn/playground.html`):**
  - Lab 1 **Borrow Loan Graph:** Aquascope-style `[R W O]` permissions, stack/heap SVG state diagrams, and idiom-cost ranking (`ScopeNarrowing` cost 10 vs `CloneFallback` cost 95) backed by live `omni-rustc borrow`.
  - Lab 2 **AI-Slop X-Ray (`OR001`–`OR010`):** Live 10-LED rule grid and editor surfacing blocking calls, layering leaks, and unsafe escapes backed by live `omni-rust lint`.
  - Lab 3 **Struct Byte-Ruler (`OR010`) & `ddmin` Compressor:** Interactive field reordering, live padding byte ruler, and 40-to-4-line `E0308` delta-debugging scrubber.
  - Lab 4 **500-Seed DST Heatmap & Time-Travel Replay:** Nanosecond WAL crash scrubber, network partition topology, and bit-exact `BLAKE3` replay check backed by live `omni-rust dst`.
  - Lab 5 **Silicon Twin & `83.01×` SoA Race:** Dual-arch `skylake` vs `apple-m3` `llvm-mca` comparator and live `0` vs `66,048` allocation arena race backed by live `omni-rust silicon spike`.
  - Lab 6 **Trust, Differential Port Oracle & Cedar Wall:** 1-byte W3C VC v2.0 tamper lab, `rust-anything 5.1.1` mutant/clean oracle with instant live `port_branches` (`omni-rust port branches`, `~10–13 ms`), and `GAP v2.2.0` Cedar `HARD FORBID` (`-32003`) & `~600`-token MCP gauge.
- **Taste-Skill v2.1.5 × Primer-Craft v3.1.0 Portal Redesign (`web/`, `DESIGN.md`):**
  - Compact 9-section `DESIGN.md` (`2,225 chars`, `~557` tokens, `0` errors, `0` warnings via `primer check-design`).
  - Editorial `type-only-statement` bilingual landing page (`Epilogue`, flat Grey/Mint/Orange colour fields, live editable intent prompt, proportional verification-stage bar, 4 real `1280×720` Playground screenshot slabs, 50/50 split statement, cycling 12-crate sentence, 8-axis `data-ui` router, responsive `G0`–`G7` gates table, `#a7ff9c` Explore band, cropped-wordmark footer).
  - Dense dark `Data terminal` Playground shell (`Public Sans`, whisper `#26262a` borders, zero resting shadows/gradients/glass cards, system `ui-monospace` strictly for literal code).
  - Hardened loopback-only `web/serve.py` local bridge (`127.0.0.1` bind, `Host`/`Origin` verification, per-session `X-Omni-Csrf`, JSON `Content-Type`, `32 KiB` body cap, `shell=False` allowlist).

### Changed
- Upgraded `.github/workflows/{ci,pages,release}.yml` with `node --check` JS validation, `python3 -m py_compile` Python checks, and `DESIGN.md` included in release artifacts (`16` release assets).
- Eliminated `JetBrains Mono` external font fetch (`2` font families total, non-blocking Google Fonts preload) and tightened mobile topbar/table responsiveness.
- Fixed Lab 6 Card A seal SVG right margin overflow and replaced hanging `Live Selftest` with instant `Run Live Branch Oracle`.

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

"""All 12 English documentation pages for the Omni-Rust portal."""
from __future__ import annotations

from .diagrams import (
    svg_cal_rings,
    svg_four_rings,
    svg_mental_model,
    svg_synergy_chains,
    svg_verify_silicon,
)
from .render import callout, code_block, data_table, esc, icon, toggletip


def _home_hero_en() -> str:
    return f"""<section class="hero-split">
  <div>
    <span class="hero-badge">v0.1.0 · Edition 2024 · MSRV 1.88.0 · Apache-2.0</span>
    <h1 class="hero-h1">Agent-Native Rust &amp; Rustup, Built on Real Compilers.</h1>
    <p class="hero-lead">Omni-Rust wraps official <code>rustup</code>, <code>rustc</code>, and <code>rust-analyzer</code> inside a 4-ring zero-unsafe control plane combining structured borrow repairs, 8-axis paradigm routing, 500-seed deterministic simulation, multi-arch <code>llvm-mca</code> silicon feedback, and signed W3C VC v2.0 receipts.</p>
    <div class="cta-row">
      <a class="btn btn-primary" href="learn/playground.html">Launch Visual Playground</a>
      <a class="btn" href="getting-started/install.html">Install &amp; Quickstart</a>
      <a class="btn" href="agents/agent-skill.html">Download Agent Skill</a>
    </div>
    <div class="kpi-strip">
      <div class="kpi-item"><span class="kpi-val">12/12</span><span class="kpi-label">Structural borrow repairs ranked #1</span></div>
      <div class="kpi-item"><span class="kpi-val">10/10</span><span class="kpi-label">OR001-OR010 TPR (0 FP)</span></div>
      <div class="kpi-item"><span class="kpi-val">83.01x</span><span class="kpi-label">Zero-alloc SoA spike speedup</span></div>
      <div class="kpi-item"><span class="kpi-val">~600 tok</span><span class="kpi-label">Static 6-tool MCP footprint</span></div>
    </div>
  </div>
  <div class="console-card" aria-label="Omni-Rust live workflow preview">
    <div class="console-head">
      <span class="console-dots"><span></span><span></span><span></span></span>
      <span>omni-rust · G0-G7 verified</span>
    </div>
    <div class="console-body"><span class="console-dim">$ omni-rustup doctor --json</span>
<span class="console-acc">shadowing:</span> true (Homebrew 1.100.1 &gt; rustup 1.100.0)
<span class="console-ok">resolved:</span> ~/.rustup/toolchains/1.98.1 &amp; stable
<span class="console-ok">llvm:</span>     /usr/local/opt/llvm/bin/llvm-mca (9 tools)

<span class="console-dim">$ omni-rust lint . --json</span>
<span class="console-ok">OR001-OR010:</span> 0 errors · 0 warnings · 0 infos

<span class="console-dim">$ omni-rust silicon spike --json</span>
<span class="console-acc">alloc_aos_vec:</span>         66,048 allocs · p50 18,263 ns
<span class="console-ok">zero_alloc_soa_static:</span>      0 allocs · p50    220 ns (83.01x)

<span class="console-dim">$ omni-rust receipt verify self-receipt.vc.json</span>
<span class="console-ok">valid:</span> true · urn:omni-rust:receipt:9024799b6d8fac07</div>
  </div>
</section>"""


def _home_bento_and_router_en() -> str:
    return f"""<section class="bento-grid" aria-label="Core capabilities">
  <article class="bento-card span-8">
    <span class="bento-eyebrow">{icon("layers")} Why Wrap Rust Instead of Forking It</span>
    <h2>Keep Crates.io, Multi-Arch LLVM, and LLM Pre-Training</h2>
    <p>Experimental agent languages sacrifice ecosystem maturity and security audits. Omni-Rust keeps official <code>rustup</code> and <code>rustc</code> untouched underneath, exposing versioned canonical JSON schemas (<code>v1.0.0</code>) across three fallback rings (<code>Ring 3 → Ring 2 rustc_public → Ring 1 Stable</code>).</p>
    {svg_mental_model("en")}
  </article>
  <article class="bento-card span-4">
    <span class="bento-eyebrow">{icon("shield")} Policy-Locked Evidence</span>
    <h2>Auditable by Construction</h2>
    <p>13/13 control-plane crate roots enforce <code>#![forbid(unsafe_code)]</code>. Only <code>omni-rust-alloc-gate</code> isolates test-only <code>GlobalAlloc</code> counting.</p>
    <p><strong>Rust Aug 2026 AI Policy:</strong> <code>AUTO_SUBMIT_FORBIDDEN = true</code> in code, CLI (exit <code>3</code>), NGC (<code>-32003</code>), and 11 compiled Cedar policies.</p>
    <p><a class="bento-cta" href="concepts/gap-and-upstream.html">Inspect governance model &rarr;</a></p>
    <hr class="bento-section-split">
    <span class="bento-eyebrow">{icon("cpu")} Multi-Arch Silicon Twin</span>
    <p>Models real rustup-emitted assembly on both host <code>x86_64 skylake</code> (IPC 2.17, SIMD 4/9) and cross-arch <code>aarch64 apple-m3</code> (IPC 1.31, SIMD 7/8) via LLVM 23.1.8 <code>llvm-mca</code>.</p>
    <p class="mb-0"><a class="bento-cta" href="concepts/verification-and-silicon.html">View measured silicon data &rarr;</a></p>
  </article>
  <article class="bento-card span-12" id="router-calc">
    <span class="bento-eyebrow">{icon("bolt")} Interactive 8-Axis Constraint Router {toggletip("tip-router", "What is the 8-axis router?", "Scores your module across extension, ownership, hotness, sharing, trust, execution, lifecycle, and repetition before code generation, blocking lethal anti-synergies.")}</span>
    <h2>Pick Paradigms &amp; Rust-Native DSA Before Writing Code</h2>
    <div class="router-preset-bar">
      <div class="chip-row mb-0 mt-0" id="router-presets">
        <button type="button" class="chip is-active" data-preset="performance">Performance</button>
        <button type="button" class="chip" data-preset="security">Security</button>
        <button type="button" class="chip" data-preset="distributed">Distributed</button>
        <button type="button" class="chip" data-preset="legacy-migration">Legacy Migration</button>
        <button type="button" class="chip" data-preset="mega-repo">Mega-Repo</button>
      </div>
      <span id="router-mode-badge" class="badge badge-acc">Preset: Performance</span>
    </div>
    <div class="router-grid" id="router-controls">
      <div class="router-field"><label for="ax-ext"><span class="router-axis-num">01</span> Extension</label><select class="router-select" id="ax-ext" name="ax-ext"><option value="fixed" selected>Fixed variants, many ops</option><option value="open">Open types, fixed ops</option></select></div>
      <div class="router-field"><label for="ax-own"><span class="router-axis-num">02</span> Ownership Graph</label><select class="router-select" id="ax-own" name="ax-own"><option value="tree">Tree / DAG</option><option value="cyclic" selected>Cyclic / Shared graph</option></select></div>
      <div class="router-field"><label for="ax-hot"><span class="router-axis-num">03</span> Hotness</label><select class="router-select" id="ax-hot" name="ax-hot"><option value="hot" selected>Hot path</option><option value="cold">Cold path</option></select></div>
      <div class="router-field"><label for="ax-share"><span class="router-axis-num">04</span> Sharing</label><select class="router-select" id="ax-share" name="ax-share"><option value="pure" selected>Pure transform</option><option value="read">Read-mostly</option><option value="multi">Multi-writer</option></select></div>
      <div class="router-field"><label for="ax-trust"><span class="router-axis-num">05</span> Trust Boundary</label><select class="router-select" id="ax-trust" name="ax-trust"><option value="untrusted">Untrusted external</option><option value="internal" selected>Validated internal</option></select></div>
      <div class="router-field"><label for="ax-exec"><span class="router-axis-num">06</span> Execution Mode</label><select class="router-select" id="ax-exec" name="ax-exec"><option value="cpu" selected>CPU-bound</option><option value="io">I/O-bound</option><option value="rt">Hard real-time</option></select></div>
      <div class="router-field"><label for="ax-life"><span class="router-axis-num">07</span> Lifecycle</label><select class="router-select" id="ax-life" name="ax-life"><option value="compile" selected>Compile-time order</option><option value="runtime">Runtime protocol events</option></select></div>
      <div class="router-field"><label for="ax-rep"><span class="router-axis-num">08</span> Repetition</label><select class="router-select" id="ax-rep" name="ax-rep"><option value="behavior" selected>Behavior abstraction</option><option value="schema">Syntax / schema boilerplate</option></select></div>
    </div>
    <div class="router-output" id="router-output" aria-live="polite"></div>
  </article>
</section>
<section class="doc-section" id="visual-labs">
  <h2>Jump Into Any Visual Lab</h2>
  <div class="pg-home-grid">
    <a class="pg-home-card" href="learn/playground.html#borrow"><span class="bento-eyebrow">Lab 01</span><strong>Borrow Loan Graph</strong><span>Compare NLL structural repairs (cost 10) vs lazy <code>.clone()</code> (95) on stack &amp; heap.</span></a>
    <a class="pg-home-card" href="learn/playground.html#xray"><span class="bento-eyebrow">Lab 02</span><strong>AI-Slop X-Ray (OR001-OR010)</strong><span>Paste Rust code and watch 10 live rule LEDs expose production failure modes.</span></a>
    <a class="pg-home-card" href="learn/playground.html#layout"><span class="bento-eyebrow">Lab 03</span><strong>64B Byte-Ruler &amp; ddmin</strong><span>Reorder struct fields to kill dead padding bytes and shrink 40 lines to 4.</span></a>
    <a class="pg-home-card" href="learn/playground.html#dst"><span class="bento-eyebrow">Lab 04</span><strong>500-Seed DST Time-Travel</strong><span>Scrub nanosecond WAL crashes and replay seed #1 with bit-exact BLAKE3.</span></a>
    <a class="pg-home-card" href="learn/playground.html#silicon"><span class="bento-eyebrow">Lab 05</span><strong>Silicon Twin &amp; 83.01x Race</strong><span>Inspect <code>skylake</code> vs <code>apple-m3</code> <code>llvm-mca</code> and race zero-alloc SoA vs AoS.</span></a>
    <a class="pg-home-card" href="learn/playground.html#trust"><span class="bento-eyebrow">Lab 06</span><strong>W3C VC, Oracle &amp; Cedar</strong><span>Flip 1 byte to shatter Ed25519 seals and test the locked upstream submit gate.</span></a>
  </div>
</section>
<section class="doc-section" id="gates">
  <h2>Verified Scientific Audit Gates (G0-G7)</h2>
  {data_table(
      ["Gate", "Hypothesis", "Status", "Measured Result"],
      [
          ["G0", "Workspace integrity", "PASS", "`clippy -D warnings`: 0 code & 0 manifest warns · 90/91 full + 88/88 fast (`gap 2.2.0` + `gap doctor` verified) · `forbid(unsafe)`: 13/13 roots"],
          ["G1 / H1", "Toolchain isolation", "PASS", "Live PATH shadowing caught · `1.98.1`/`stable` resolved via rustup · 9 LLVM tools · `ddmin` `E0308`: 40 → 4 lines"],
          ["G2 / H2", "Borrow repair & LSP", "PASS", "12/12 real borrow errors parsed & structural ranked #1 · `rust-analyzer`: `let x: Vec<String>` + 248 completions · 0 orphans"],
          ["G3 / H3", "Design-as-Lints", "PASS", "`OR001`-`OR010`: 10/10 TP (TPR=1.0), 0/10 FP (FPR=0.0), workspace dogfood 0 errors / 0 warns"],
          ["G4 / H4", "DST determinism", "PASS", "Blind 500 seeds: `skip_fsync` 477/500, `unordered_net` 497/500, bit-exact `BLAKE3` replay, `fixed` 0/500"],
          ["G5 / H5", "Silicon twin & spike", "PASS", "`skylake` + `apple-m3` `llvm-mca` live · Micro-spike 0 vs 66,048 allocs, 220ns vs 18,263ns (83.01x)"],
          ["G6 / H6", "Port oracle & VC", "PASS", "`rust-anything 5.1.1` selftest 4/4 caught · parity 8/8 clean vs 6/8 mutant · 1-byte VC tamper rejected"],
          ["G7", "GAP NGC, MCP & receipt", "PASS", "NGC 4 branches (`0700`/`0600` UDS, submit denied `-32003`) · MCP 6 tools (2402 B / ~600 tok) · 11 Cedar policies"],
      ],
      label="Verified Scientific Audit Gates G0-G7",
  )}
</section>"""


def build_pages_en() -> dict[str, dict]:
    return {
        "home": {"custom_html": _home_hero_en() + _home_bento_and_router_en()},
        "install": {
            "learn_bullets": [
                "Install `omni-rust`, `omni-rustup`, and `omni-rustc` cleanly alongside `rustup`.",
                "Neutralize PATH shadowing (for example Homebrew `rustc` overriding `~/.cargo/bin`).",
                "Unlock optional `beta`, `nightly` + `miri`, and `kani` without blocking L0/L1 workflows.",
                "Connect Omni-Rust to GAP v2.2.0, static MCP, or your coding agent skill directory.",
            ],
            "sections": [
                {
                    "id": "build-install",
                    "title": "Build and Install the Three Binaries",
                    "html": (
                        "<p>Omni-Rust never forks <code>rustc</code>. Install the three release binaries into "
                        "<code>~/.cargo/bin</code> using your official <code>rustup</code> toolchain (MSRV <code>1.88.0</code>, Edition <code>2024</code>).</p>"
                        + code_block(
                            """# 1. Ensure rustup proxies take priority over Homebrew/system rustc
export PATH="$HOME/.cargo/bin:$PATH"

# 2. Clone and build from source (produces omni-rust, omni-rustup, omni-rustc)
git clone git@github.com:vnknowledge2014/omni-rust.git
cd omni-rust
cargo install --path crates/omni-rust-cli --locked --force

# 3. Run host doctor (checks CPU/SIMD, PATH shadowing, LLVM, companion tools)
omni-rustup doctor --json""",
                            "bash",
                        )
                    ),
                },
                {
                    "id": "optional-provers",
                    "title": "Optional Verification & Watchdog Toolchains",
                    "html": (
                        "<p>Missing optional provers never fake-pass: <code>omni-rust verify</code> records truthful "
                        "<code>SkippedToolMissing</code> or <code>RequiresNightly</code> states with install hints.</p>"
                        + code_block(
                            """# Unlock 6-week early Beta Watchdog and Miri (L2)
rustup toolchain install beta
rustup toolchain install nightly --component miri,rust-src

# Unlock formal proofs & mutation testing (L3)
cargo install --locked kani-verifier && cargo kani setup
cargo install --locked cargo-mutants""",
                            "bash",
                        )
                    ),
                },
                {
                    "id": "wire-agents",
                    "title": "Connect to GAP v2.2.0 or Standalone MCP",
                    "html": (
                        "<p>Mount the 4 NGC branches in <code>gap.toml</code> for Cedar enforcement and 651-token discovery, "
                        "or register <code>omni-rust serve-mcp</code> directly in any MCP client (~600 tokens for 6 composite tools).</p>"
                        + code_block(
                            """{
  "mcpServers": {
    "omni-rust": {
      "command": "omni-rust",
      "args": ["serve-mcp"]
    }
  }
}""",
                            "json",
                        )
                        + callout("Re-stamp SHA-256 after rebuilds", "When mounting via `gap.toml`, update `sha256` under `[branches.peer]` with `shasum -a 256 target/release/omni-rust` and re-run `gap config check gap.toml`.", "warn")
                    ),
                },
            ],
        },
        "architecture": {
            "learn_bullets": [
                "Understand why Omni-Rust dogfoods its own 4-ring concentric workspace layout.",
                "Trace one-way dependency rules enforced automatically by `OR009`.",
                "Explore all 12 crates interactively and isolate `unsafe` strictly to `omni-rust-alloc-gate`.",
            ],
            "sections": [
                {
                    "id": "four-rings",
                    "title": "Four Concentric Rings + Isolated Quarantine",
                    "html": svg_four_rings("en")
                    + callout("Zero-Unsafe Control Plane", "13/13 crate root files across all 11 control-plane crates enforce `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`.", "ok"),
                },
                {
                    "id": "ring-explorer",
                    "title": "Interactive Ring & 12-Crate Explorer",
                    "html": """<div class="widget-panel" id="ring-explorer">
  <div class="chip-row" id="ring-chips">
    <button type="button" class="chip is-active" data-ring="all">All (12)</button>
    <button type="button" class="chip" data-ring="0">Ring 0</button>
    <button type="button" class="chip" data-ring="1">Ring 1</button>
    <button type="button" class="chip" data-ring="2">Ring 2</button>
    <button type="button" class="chip" data-ring="3">Ring 3</button>
    <button type="button" class="chip" data-ring="4">Ring 4</button>
    <button type="button" class="chip" data-ring="Q">Quarantine</button>
  </div>
  <div class="wiki-grid" id="ring-crates-grid"></div>
</div>""",
                },
            ],
        },
        "compiler-cal": {
            "learn_bullets": [
                "Decouple agents from volatile `rustc_private` internals using the 3-ring CAL surface.",
                "Rank structural borrow repairs ahead of `.clone()` on 12/12 real compiler errors.",
                "Query warm `rust-analyzer` typed holes, run speculative overlays, inspect struct padding, and plan blast-radius tests.",
            ],
            "sections": [
                {
                    "id": "cal-degradation",
                    "title": "CAL 3-Ring Graceful Degradation",
                    "html": "<p>Agents never parse volatile internal <code>TyCtxt</code> types. Omni-Rust emits versioned canonical schemas (<code>v1.0.0</code>) and gracefully falls back from Ring 3 private shims to Ring 2 <code>rustc_public</code> MIR and Ring 1 stable <code>rust-analyzer</code> + JSON diagnostics.</p>"
                    + svg_cal_rings("en"),
                },
                {
                    "id": "borrow-repairs",
                    "title": "BorrowLoanGraph & Non-.clone() Structural Ranking",
                    "html": data_table(
                        ["Rank", "Repair Strategy", "Idiom Cost", "Penalty"],
                        [
                            ["1", "`ScopeNarrowing` (NLL drop / reborrow)", "10", "None"],
                            ["2", "`SplitFieldBorrow` (disjoint fields)", "20", "None"],
                            ["3", "`ReturnOwnedOrTake` (`mem::take` / out-param)", "30", "None"],
                            ["4", "`ArenaOrIndexHandle` (typed index / slotmap)", "40", "None"],
                            ["5", "`CowBorrow` (conditional ownership)", "50", "None"],
                            ["6", "`CloneFallback` (`.clone()` workaround)", "95", "Penalized (`idiom_penalty: true`)"],
                        ],
                    )
                    + "<p>Audited across 12 distinct real <code>rustc 1.95.0</code> errors (<code>E0382</code> x2, <code>E0499</code> x2, <code>E0502</code> x2, <code>E0505</code>, <code>E0506</code>, <code>E0507</code>, <code>E0515</code>, <code>E0597</code>, <code>E0106</code>): <strong>12/12 (100%)</strong> parsed and ranked structural repairs first.</p>",
                },
                {
                    "id": "lsp-speculate-layout",
                    "title": "Warm rust-analyzer Holes, Speculative Overlays, Layout & Impact",
                    "html": (
                        "<ul>"
                        "<li><strong>Typed-Hole Daemon:</strong> RAII-guarded <code>rust-analyzer</code> JSON-RPC client (<code>shutdown</code>/<code>exit</code> + <code>kill</code>/<code>wait</code>). Live G2 audit resolved <code>let x: Vec&lt;String&gt;</code> with <strong>248 completions</strong> and zero orphan processes.</li>"
                        "<li><strong>Speculative Overlays:</strong> Tests candidate patches in isolated temp directories sharing <code>CARGO_TARGET_DIR</code>; <code>structural_patch</code> beat <code>clone_patch</code> and <code>bad_patch</code> while leaving the workspace byte-exact unmodified.</li>"
                        "<li><strong>Layout &amp; Padding:</strong> Stable <code>offset_of!</code> probe measured <code>Padded</code> (<code>24 B</code>, <code>14 B</code> padding) vs <code>Packed</code> (<code>16 B</code>, <code>6 B</code> padding).</li>"
                        "<li><strong>Blast-Radius Impact:</strong> Reverse-BFS over <code>cargo metadata</code> narrowed a change in <code>crates/omni-rust-borrow/src/lib.rs</code> to only 5 downstream crates.</li>"
                        "</ul>"
                    ),
                },
            ],
        },
        "paradigms-and-dsa": {
            "learn_bullets": [
                "Use the 8-axis constraint vector and falsification matrix to choose paradigms scientifically.",
                "Apply the 5 Golden Synergy Chains and avoid the 5 Lethal Anti-Synergies.",
                "Enforce architectural rules via compiler-grade AST lints `OR001`-`OR010`.",
            ],
            "sections": [
                {
                    "id": "synergy-chains",
                    "title": "Multi-Scale Paradigm Routing",
                    "html": "<p>High-performing Rust systems rarely follow a single dogma. Assign OOP/Typestate + Capability Traits at the untrusted boundary, FP + ADT + Sans-IO in the domain core, DOD + SoA + Arena on the hot plane, and clean generics + derive macros in the glue layer.</p>"
                    + svg_synergy_chains("en"),
                },
                {
                    "id": "anti-synergies",
                    "title": "Five Lethal Anti-Synergies Blocked by the Router",
                    "html": data_table(
                        ["ID", "Forbidden Combination", "Failure Mode", "Preferred Replacement"],
                        [
                            ["1", "OOP pointer graph (`Rc<RefCell>`) x Hot path/SIMD", "Cache misses, borrow panics, kills vectorization", "Flat `Vec` / SoA / typed index arena"],
                            ["2", "Async executor x blocking I/O or `std::sync::Mutex` across `.await`", "Starves runtime worker threads, spikes p99", "Sans-IO core + `spawn_blocking` / bounded actor"],
                            ["3", "Heavy proc-macro DSL x Formal verifier / agent loop", "Opaque MIR spans, slow compiles, poor reasoning", "Generics/Traits > `derive` > `macro_rules!`"],
                            ["4", "Deep recursive FP x High-throughput data plane", "No guaranteed TCO, stack overflow, alloc storm", "Iterative state machine + in-place `&mut`"],
                            ["5", "Scattered `unsafe` x Multi-agent generation", "Loses memory-safety guarantee across repo", "`#![forbid(unsafe_code)]` + quarantined crate"],
                        ],
                    ),
                },
                {
                    "id": "lint-rules",
                    "title": "Design-as-Lints (OR001-OR010): 10/10 TP, 0/10 FP",
                    "html": data_table(
                        ["Rule", "Enforces", "Adversarial TP", "Clean FP"],
                        [
                            ["`OR001`", "No blocking calls (`std::fs`, `sleep`, sync `lock`) inside `async`", "3 detected", "0"],
                            ["`OR002`", "Avoid `LinkedList`; prefer `Vec` / `VecDeque` / `SmallVec`", "2 detected", "0"],
                            ["`OR003`", "Require bounded channels for backpressure", "3 detected", "0"],
                            ["`OR004`", "Flag `.clone()` churn / `Rc<RefCell>` / `Arc<Mutex>` in hot paths", "2 detected", "0"],
                            ["`OR005`", "Forbid `unsafe` outside quarantine crates", "2 detected", "0"],
                            ["`OR006`", "Forbid `.unwrap()` / `.expect()` / `panic!()` in production code", "3 detected", "0"],
                            ["`OR007`", "Forbid ambient I/O inside `*-core` crates", "2 detected", "0"],
                            ["`OR008`", "Enforce MSRV & Edition feature compatibility", "5 detected", "0"],
                            ["`OR009`", "Enforce 4-ring workspace dependency layering", "3 detected", "0"],
                            ["`OR010`", "Flag oversized unboxed enum variants & struct padding waste", "2 detected", "0"],
                        ],
                    )
                    + callout("Dogfood Result", "After reordering `clone_penalty` and `passed` to the tail of `SpeculativeCandidateV1`, `omni-rust lint .` reports **0 errors, 0 warnings, and 0 infos** across all 12 crates.", "ok"),
                },
            ],
        },
        "verification-and-silicon": {
            "learn_bullets": [
                "Combine L0-L3 progressive verification without fake-passing absent tools.",
                "Catch crash-recovery and reorder bugs with unbiased 500-seed DST and bit-exact replay.",
                "Measure real multi-arch `llvm-mca` pipelines and zero-allocation speedups.",
            ],
            "sections": [
                {
                    "id": "ladder-overview",
                    "title": "L0-L3 Ladder & Cryptographic Receipts",
                    "html": svg_verify_silicon("en"),
                },
                {
                    "id": "dst-audit",
                    "title": "Unbiased 500-Seed Deterministic Simulation Testing (G4)",
                    "html": "<p><code>omni-rust-dst</code> drives virtual time (<code>SimClock</code>), packet loss/reordering/partitions (<code>SimNet</code>), and un-fsynced power-loss/torn writes (<code>SimFs</code>) from a single <code>ChaCha8Rng</code> <code>u64</code> seed. The simulation harness is strictly blind to fault flags:</p>"
                    + data_table(
                        ["Scenario (500 seeds)", "Failures Caught", "First Seed", "Verification"],
                        [
                            ["`bug_skip_fsync_before_ack`", "477 / 500", "`1`", "Bit-exact replay BLAKE3 `1cfd5b25...de0`"],
                            ["`bug_unordered_net_apply`", "497 / 500", "`1`", "Caught under identical lossless anti-entropy loop"],
                            ["Fixed WAL store", "0 / 500", "—", "Suite BLAKE3 `dbb5f015...d71`"],
                        ],
                    ),
                },
                {
                    "id": "silicon-twin",
                    "title": "Multi-Arch llvm-mca Twin & 83.01x Release Micro-Spike (G5)",
                    "html": data_table(
                        ["Target / Variant", "Key Measured Telemetry"],
                        [
                            ["`x86_64-apple-darwin` / `skylake`", "`900` insns · `2000` uOps · `rthroughput 3.333` · `IPC 2.169` · SIMD `4/9`"],
                            ["`aarch64-apple-darwin` / `apple-m3`", "`800` insns · `1100` uOps · `rthroughput 2.000` · `IPC 1.309` · SIMD `7/8`"],
                            ["Spike A: `alloc_aos_vec`", "`66,048` allocs (`3,670,016 B`) · `type_size 48 B` · `p50 18,263 ns`"],
                            ["Spike B: `zero_alloc_soa_static`", "`0` allocs (`0 B`) · `type_size 9 B` · `p50 220 ns` (**`83.01x` faster**)"],
                        ],
                    )
                    + "<p>Live differential port oracle audit (<strong>G6</strong>): <code>rust-anything 5.1.1</code> selftest caught <strong>4/4</strong> planted bugs (<code>0</code> known gaps); Python-vs-Rust parity passed <strong>8/8</strong> clean and rejected <strong>6/8</strong> mutated (<code>total_cents=9201</code> vs <code>9742</code>); signed W3C VC v2.0 receipt rejected 1-byte tampers in both <code>credentialSubject</code> and <code>proofValue</code>.</p>",
                },
            ],
        },
        "gap-and-upstream": {
            "learn_bullets": [
                "Keep Omni-Rust lean via zero-coupling GAP NGC (`stdio://` and `0700`/`0600` `unix://`).",
                "Enforce `OR005` / `unsafe-quarantine` and upstream denials using 11 compiled Cedar policies.",
                "Stay aligned with Rust's 6-week release train and August 2026 LLM/AI Contribution Policy.",
            ],
            "sections": [
                {
                    "id": "gap-ngc-mcp",
                    "title": "Zero-Coupling GAP v2.2.0 NGC & Compact Static MCP",
                    "html": data_table(
                        ["Surface", "Transport / Security", "Exposed Endpoints"],
                        [
                            ["GAP NGC (`gap-ngc/2.1`)", "`stdio://` (SHA-256 pinned) or owner-only `unix://` (`0700` dir, `0600` socket, symlink refused, `16 MiB` cap)", "`omni_rustc`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`"],
                            ["Static MCP (`2024-11-05`)", "NDJSON stdio · **`2402 B` (~`600` tokens)** fixed schema", "`omni_rust_{toolchain,architect,compiler,verify,silicon,upstream}`"],
                            ["Cedar Policies (`11` compiled)", "Default-deny · Dual approval for `unsafe-quarantine` · Hard deny on submit/auto-PR", "`policies/omni-rust.cedar`"],
                        ],
                    ),
                },
                {
                    "id": "upstream-policy",
                    "title": "Co-Evolution Watchdog & Rust Aug 2026 AI Policy",
                    "html": (
                        "<p><code>omni-rustup</code> tracks installed toolchains (<code>matrix</code>) and version-tagged migration recipes (<code>watch --from 1.80.0 --to 1.88.0</code> → 6 recipes) without overwriting legacy MSRV guidance. "
                        "When a compiler bug or ICE occurs, the built-in <code>ddmin</code> delta reducer shrinks a 40-line <code>E0308</code> reproducer down to <strong>4 lines</strong> in 76 iterations inside <code>.omni-rust/upstream-inbox/</code>.</p>"
                        + callout("Human-in-the-Loop Upstream Lock", "Automated PR/issue submission is unconditionally forbidden (`AUTO_SUBMIT_FORBIDDEN = true`, CLI exit `3`, NGC error `-32003`, MCP `isError: true`, Cedar forbid) in compliance with the rust-lang/rust LLM/AI Contribution Policy (August 2026).", "warn")
                    ),
                },
            ],
        },
        "playground": {
            "custom_html": (
                '<div class="pg-workbench" id="pg-workbench">'
                '<div class="sr-only" aria-hidden="true">'
                '<span id="borrow"></span><span id="xray"></span><span id="layout"></span>'
                '<span id="dst"></span><span id="silicon"></span><span id="trust"></span>'
                '</div>'
                '<header class="pg-hero">'
                '<span class="hero-badge">Interactive Visual Workbench · 6 Live Labs · Static + Loopback</span>'
                '<h1>Omni-Rust Visual Playground</h1>'
                '<p class="hero-lead mb-0">Don\'t read claims — see them. Manipulate borrow loan graphs, expose AI-slop lints, pack struct bytes into 64B cache lines, time-travel a 500-seed distributed crash, race SoA against AoS at 83.01x, and break a signed W3C receipt with a single byte.</p>'
                '</header>'
                '<div id="pg-engine-bar" class="pg-engine-bar" aria-live="polite"></div>'
                '<div id="pg-tablist" class="tablist pg-tablist" role="tablist" aria-label="Omni-Rust Visual Labs"></div>'
                '<section id="pg-stage" class="pg-stage" aria-live="polite"></section>'
                '</div>'
            ),
        },
        "primers": {
            "learn_bullets": [
                "Step visually through CAL borrow repairs, 500-seed DST crash replay, multi-arch `llvm-mca`, and VC tamper checks.",
                "Click diagram nodes to inspect exact canonical JSON payloads and wire-level evidence.",
            ],
            "sections": [
                {
                    "id": "primer-stage",
                    "title": "4 Interactive Visual Primers",
                    "html": '<div id="primer-stage-root" class="primer-stage widget-panel"></div>',
                },
            ],
        },
        "tour": {
            "learn_bullets": [
                "Walk through 8 real Omni-Rust commands from toolchain doctor to offline receipt verification.",
                "Compare `Response JSON`, `Execution Trace`, and `Check Result` inside the WAI-ARIA tabbed sandbox.",
            ],
            "sections": [
                {
                    "id": "tour-sandbox",
                    "title": "Interactive 8-Lesson Tour Sandbox",
                    "html": '<div id="tour-workspace" class="tour-workspace"></div>',
                },
            ],
        },
        "agent-skill": {
            "learn_bullets": [
                "Download the self-contained `omni-rust.zip` bundle (`agentskills.io` compatible).",
                "Preview `SKILL.md` directly and copy the install snippet for your coding agent.",
            ],
            "sections": [
                {
                    "id": "skill-hub",
                    "title": "Download & Install Omni-Rust Skill",
                    "html": """<div id="skill-download-hub" class="skill-hub-box">
  <div class="skill-hub-stats">
    <div class="kpi-item"><span class="kpi-val">1 + 4</span><span class="kpi-label">SKILL.md + playbooks</span></div>
    <div class="kpi-item"><span class="kpi-val">10/10</span><span class="kpi-label">OR001-OR010 TPR</span></div>
    <div class="kpi-item"><span class="kpi-val">~600 tok</span><span class="kpi-label">MCP schema budget</span></div>
    <div class="kpi-item"><span class="kpi-val">Apache-2.0</span><span class="kpi-label">Open specification</span></div>
  </div>
  <div class="cta-row mb-0">
    <a class="btn btn-primary" href="../skills/omni-rust.zip" download>Download omni-rust.zip</a>
    <a class="btn" href="../skills/omni-rust/SKILL.md">Open raw SKILL.md</a>
  </div>
</div>"""
                    + code_block(
                        """mkdir -p ~/.agents/skills
unzip -o omni-rust.zip -d ~/.agents/skills/
# Or copy directly from repo:
cp -R skills/omni-rust ~/.agents/skills/omni-rust""",
                        "bash",
                    ),
                },
                {
                    "id": "skill-preview",
                    "title": "SKILL.md Live Preview",
                    "html": '<div id="skill-md-preview" class="code-wrap"><div class="code-head"><span>skills/omni-rust/SKILL.md</span><button type="button" class="copy-btn" data-copy>Copy</button></div><pre class="code-pre-capped"><code>__SKILL_MD_PREVIEW__</code></pre></div>',
                },
            ],
        },
        "wiki": {
            "learn_bullets": [
                "Filter 12 crates, 10 `OR001`-`OR010` rules, 19 version-tagged Rust capabilities, and `G0`-`G7` gates.",
                "Click nodes on the interactive knowledge graph SVG to narrow concepts instantly.",
            ],
            "sections": [
                {
                    "id": "knowledge-graph",
                    "title": "Interactive Knowledge Graph & Index",
                    "html": """<div class="widget-panel">
  <div class="diagram-scroll">
    <svg id="wiki-graph-svg" viewBox="0 0 820 120" width="820" height="120" role="img" aria-label="Filterable Omni-Rust knowledge categories" font-family="Geist, system-ui, sans-serif">
      <title>Omni-Rust Wiki Topic Filter</title>
      <desc>Interactive topic chips filtering crates, lint rules, version catalog entries, and audit gates.</desc>
      <line x1="120" y1="60" x2="700" y2="60" stroke="var(--border)" stroke-width="2"/>
      <g class="wiki-node" data-wiki-topic="all" tabindex="0" role="button" aria-label="Show all topics" style="cursor:pointer"><rect x="20" y="34" width="120" height="52" rx="8" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="2"/><text x="80" y="65" text-anchor="middle" fill="var(--accent)" font-size="12.5" font-weight="700">All (49)</text></g>
      <g class="wiki-node" data-wiki-topic="crate" tabindex="0" role="button" aria-label="Filter crates" style="cursor:pointer"><rect x="175" y="34" width="130" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="240" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Crates (12)</text></g>
      <g class="wiki-node" data-wiki-topic="lint" tabindex="0" role="button" aria-label="Filter lint rules" style="cursor:pointer"><rect x="340" y="34" width="130" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="405" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Lints (10)</text></g>
      <g class="wiki-node" data-wiki-topic="version" tabindex="0" role="button" aria-label="Filter Rust versions" style="cursor:pointer"><rect x="505" y="34" width="140" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="575" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Catalog (19)</text></g>
      <g class="wiki-node" data-wiki-topic="gate" tabindex="0" role="button" aria-label="Filter audit gates" style="cursor:pointer"><rect x="680" y="34" width="120" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="740" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Gates (8)</text></g>
    </svg>
  </div>
  <div class="chip-row" id="wiki-topic-chips" aria-label="Filter wiki category">
    <button type="button" class="chip is-active" data-wiki-topic="all">All (49)</button>
    <button type="button" class="chip" data-wiki-topic="crate">Crates (12)</button>
    <button type="button" class="chip" data-wiki-topic="lint">Lints (10)</button>
    <button type="button" class="chip" data-wiki-topic="version">Catalog (19)</button>
    <button type="button" class="chip" data-wiki-topic="gate">Gates (8)</button>
  </div>
  <div class="wiki-toolbar">
    <label for="wiki-filter-input" class="sr-only">Filter wiki entries</label>
    <input id="wiki-filter-input" class="filter-input" type="search" placeholder="Filter crates, OR001-OR010, MSRV 1.80, G5, llvm-mca...">
    <span id="wiki-count" class="badge" aria-live="polite">49 / 49</span>
  </div>
  <div id="wiki-concept-grid" class="wiki-grid"></div>
</div>""",
                },
            ],
        },
        "cli-and-audit": {
            "learn_bullets": [
                "Reference every subcommand of `omni-rust`, `omni-rustup`, and `omni-rustc`.",
                "Reproduce all `G0`-`G7` scientific audits with one command.",
            ],
            "sections": [
                {
                    "id": "cli-matrix",
                    "title": "Binary & Subcommand Matrix",
                    "html": data_table(
                        ["Binary", "Subcommands", "Output"],
                        [
                            ["`omni-rustup`", "`doctor`, `resolve [--msrv|--channel]`, `matrix`, `watch --from --to`, `upstream {draft,submit}`", "`--json` supported; `submit` exits `3`"],
                            ["`omni-rustc`", "`check`, `borrow`, `hole`, `speculate`, `mir`, `layout`, `impact`", "`--json` canonical `v1.0.0`"],
                            ["`omni-rust`", "All above + `arch`, `lint`, `verify`, `dst`, `silicon {inspect,spike}`, `port {selftest,branches}`, `receipt verify`, `serve-ngc`, `serve-mcp`", "Exit `0` ok / `3` policy denied"],
                        ],
                    ),
                },
                {
                    "id": "reproduce-audit",
                    "title": "Reproduce Gates G0-G7 Locally",
                    "html": code_block(
                        """# Fast gate (88/88 nextest + clippy + safety scan + GAP check + receipt verify)
./scripts/run_full_audit.sh --fast

# Full gate (all 91 tests incl. live rust-anything, rust-analyzer, llvm-mca spike)
./scripts/run_full_audit.sh --full

# Validate GAP mount and 11 Cedar policies
gap config check gap.toml
gap doctor --config gap.toml
gap policy check --schema ../GraphProtocol/policies/schema.cedarschema --policy policies/omni-rust.cedar""",
                        "bash",
                    ),
                },
            ],
        },
    }

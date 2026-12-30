/* Omni-Rust 8-Lesson Interactive Tour Sandbox */
(() => {
  "use strict";
  const root = document.getElementById("tour-workspace");
  if (!root) return;
  const lang = document.documentElement.lang === "vi" ? "vi" : "en";
  const esc = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

  const lessons = [
    {
      title_en: "1. Toolchain Doctor",
      title_vi: "1. Khám máy host (Doctor)",
      cmd: "omni-rustup doctor --json",
      resp: '{\n  "path_shadowing_detected": true,\n  "installed_toolchains": ["stable (1.100.0)", "1.95.0", "1.98.1"],\n  "installed_targets_count": 12,\n  "llvm_tools": 9,\n  "gap": "gap 2.2.0"\n}',
      trace: "1. Scan $PATH entries\n2. Detect /usr/local/bin/rustc (Homebrew 1.100.1) > ~/.cargo/bin/rustc\n3. Query rustup toolchains & sysroots\n4. Probe /usr/local/opt/llvm/bin/llvm-mca & companion SHA-256",
      check: "PASS (G1 / H1): Shadowing neutralized via explicit RUSTC/CARGO overrides.",
    },
    {
      title_en: "2. 8-Axis Arch Router",
      title_vi: "2. Định tuyến Kiến trúc 8 trục",
      cmd: "omni-rust arch --preset performance --msrv 1.88.0 --edition 2024 --json",
      resp: '{\n  "primary_paradigms": ["DOD / SoA", "FP / ADT"],\n  "anti_synergy_warnings": ["Block Rc<RefCell> on hot path"],\n  "recommended_verifier_tier": "L2"\n}',
      trace: "1. Load 8-axis constraint vector\n2. Score 2 competing designs in falsification matrix\n3. Filter features through version catalog (MSRV 1.88.0)",
      check: "PASS (G3): Deterministic ADR JSON emitted before code generation.",
    },
    {
      title_en: "3. Design-as-Lints",
      title_vi: "3. Quét lint kiến trúc OR001-OR010",
      cmd: "omni-rust lint . --json",
      resp: '{\n  "findings": [],\n  "summary": { "active_errors": 0, "active_warns": 0, "active_infos": 0, "suppressed_count": 0 }\n}',
      trace: "1. Parse Cargo.toml workspace ring graph (OR009)\n2. Walk AST via syn 2.x across all 12 crates\n3. Validate OR001-OR010 with inline // omni-rust:allow() support",
      check: "PASS (G3 / H3): 10/10 TPR, 0/10 FPR on adversarial corpus; 0 workspace findings.",
    },
    {
      title_en: "4. Borrow & Speculate",
      title_vi: "4. Borrow Graph & Speculate",
      cmd: "omni-rustc check . --json",
      resp: '{\n  "active_ring": "Ring1StableSurface",\n  "borrow_corpus": "12/12 structural #1",\n  "speculate_winner": "structural_patch",\n  "clone_penalty": false\n}',
      trace: "1. Invoke rustup cargo check --message-format=json\n2. Build BorrowLoanGraphV1\n3. Rank ScopeNarrowing (10) < SplitFieldBorrow (20) < ... < CloneFallback (95)",
      check: "PASS (G2 / H2): Original workspace untouched byte-for-byte.",
    },
    {
      title_en: "5. Live LSP Typed-Hole",
      title_vi: "5. Typed-Hole qua rust-analyzer",
      cmd: "omni-rustc hole src/main.rs 4 12 --json",
      resp: '{\n  "expected_type": "let x: Vec<String>",\n  "completions_count": 248,\n  "clean_shutdown_no_orphan": true\n}',
      trace: "1. Spawn rust-analyzer with RAII Drop guard\n2. Send initialize + didOpen + hover + completion\n3. Send shutdown + exit + wait()",
      check: "PASS (G2): Zero orphan rust-analyzer processes.",
    },
    {
      title_en: "6. 500-Seed DST",
      title_vi: "6. Kiểm thử DST 500 Seed",
      cmd: "omni-rust dst --seeds 500 --buggy --json",
      resp: '{\n  "buggy_skip_fsync_failures": "477/500",\n  "first_failing_seed": 1,\n  "replay_bit_exact_match": true,\n  "fixed_failures": "0/500"\n}',
      trace: "1. Seed ChaCha8Rng(1)\n2. Inject partition + packet reorder + power_loss_crash()\n3. Replay seed 1 twice -> identical BLAKE3 digest",
      check: "PASS (G4 / H4): Blind harness confirms deterministic bug reproduction.",
    },
    {
      title_en: "7. Silicon Twin Spike",
      title_vi: "7. Silicon Twin llvm-mca & Spike",
      cmd: "omni-rust silicon spike --json",
      resp: '{\n  "winner": "zero_alloc_soa_static",\n  "speedup_ratio": 83.01,\n  "alloc_aos_vec": "66048 allocs / 18263ns p50",\n  "zero_alloc_soa_static": "0 allocs / 220ns p50"\n}',
      trace: "1. Emit rustup ASM for x86_64 skylake & aarch64 apple-m3\n2. Pipe stripped symbol bodies to llvm-mca -json\n3. Execute --release harness with omni-rust-alloc-gate CountingAllocator",
      check: "PASS (G5 / H5): zero_alloc_advantage = true.",
    },
    {
      title_en: "8. Receipt & Policy Lock",
      title_vi: "8. Receipt W3C VC & Khóa Submit",
      cmd: "omni-rust receipt verify docs/audit/evidence/self-receipt.vc.json --pubkey docs/audit/evidence/self-pubkey.pem --json",
      resp: '{\n  "id": "urn:omni-rust:receipt:9024799b6d8fac07",\n  "issuer": "did:key:omni-rust",\n  "valid": true\n}',
      trace: "1. Canonicalize JSON keys recursively\n2. Verify BLAKE3 digest matches payload\n3. Verify strict Ed25519 signature offline",
      check: "PASS (G6 / G7): 1-byte tamper fails closed; upstream submit exits 3.",
    },
  ];

  let curLesson = 0;
  let curTab = "json";
  const tabOrder = ["json", "trace", "check"];
  const tabLabels = lang === "vi"
    ? { json: "JSON Phản hồi", trace: "Dấu vết thực thi", check: "Kết quả kiểm tra" }
    : { json: "Response JSON", trace: "Execution Trace", check: "Check Result" };

  function render(focusTab = null) {
    const l = lessons[curLesson];
    const copyLbl = lang === "vi" ? "Sao chép" : "Copy";
    const prevLbl = lang === "vi" ? "Bài trước" : "Prev";
    const nextLbl = lang === "vi" ? "Bài tiếp" : "Next";
    const lessonLbl = lang === "vi" ? `Bài ${curLesson + 1} / ${lessons.length}` : `Lesson ${curLesson + 1} / ${lessons.length}`;
    const listHtml = lessons
      .map((item, idx) => `<li><button type="button" class="tour-lesson-btn ${idx === curLesson ? "is-active" : ""}" data-lesson="${idx}">${esc(lang === "vi" ? item.title_vi : item.title_en)}</button></li>`)
      .join("");
    const tabContent = curTab === "json" ? l.resp : curTab === "trace" ? l.trace : l.check;
    root.innerHTML =
      `<ul class="tour-list" aria-label="${lang === "vi" ? "Danh sách bài học" : "Lessons"}">${listHtml}</ul>` +
      `<div class="widget-panel mt-0 mb-0">` +
      `<div class="tour-pane-head">` +
      `<div><span class="badge badge-acc">${esc(lessonLbl)}</span> <strong style="margin-inline-start:0.4rem">${esc(lang === "vi" ? l.title_vi : l.title_en)}</strong></div>` +
      `<div class="primer-step-nav">` +
      `<button type="button" class="btn" data-lesson-step="-1"${curLesson === 0 ? " disabled" : ""}>${esc(prevLbl)}</button>` +
      `<button type="button" class="btn" data-lesson-step="1"${curLesson === lessons.length - 1 ? " disabled" : ""}>${esc(nextLbl)}</button>` +
      `</div></div>` +
      `<div class="code-wrap"><div class="code-head"><span>command</span><button type="button" class="copy-btn" data-copy>${esc(copyLbl)}</button></div><pre><code>${esc(l.cmd)}</code></pre></div>` +
      `<div class="tablist" role="tablist" aria-label="${lang === "vi" ? "Kết quả bài học" : "Lesson output"}">` +
      tabOrder.map((t) => `<button type="button" role="tab" class="tab-btn" id="tour-tab-${t}" tabindex="${curTab === t ? "0" : "-1"}" aria-selected="${curTab === t}" data-tab="${t}">${esc(tabLabels[t])}</button>`).join("") +
      `</div>` +
      `<div class="tabpanel" role="tabpanel" aria-labelledby="tour-tab-${curTab}" tabindex="0">` +
      `<div class="code-wrap"><div class="code-head"><span>${esc(tabLabels[curTab])}</span><button type="button" class="copy-btn" data-copy>${esc(copyLbl)}</button></div><pre><code>${esc(tabContent)}</code></pre></div></div></div>`;

    root.querySelectorAll("[data-lesson]").forEach((b) =>
      b.addEventListener("click", () => {
        curLesson = Number(b.dataset.lesson);
        render();
      })
    );
    root.querySelectorAll("[data-lesson-step]").forEach((b) =>
      b.addEventListener("click", () => {
        const next = Math.max(0, Math.min(lessons.length - 1, curLesson + Number(b.dataset.lessonStep)));
        if (next !== curLesson) {
          curLesson = next;
          render();
        }
      })
    );
    root.querySelectorAll("[data-tab]").forEach((b) => {
      b.addEventListener("click", () => {
        curTab = b.dataset.tab;
        render();
      });
      b.addEventListener("keydown", (ev) => {
        const i = tabOrder.indexOf(b.dataset.tab);
        let nextIdx = -1;
        if (ev.key === "ArrowRight") nextIdx = (i + 1) % tabOrder.length;
        else if (ev.key === "ArrowLeft") nextIdx = (i - 1 + tabOrder.length) % tabOrder.length;
        else if (ev.key === "Home") nextIdx = 0;
        else if (ev.key === "End") nextIdx = tabOrder.length - 1;
        if (nextIdx >= 0) {
          ev.preventDefault();
          curTab = tabOrder[nextIdx];
          render(curTab);
        }
      });
    });
    if (focusTab) {
      root.querySelector(`#tour-tab-${focusTab}`)?.focus();
    }
  }
  render();
})();

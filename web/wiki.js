/* Omni-Rust Interactive Deep-Wiki (12 crates + 10 lints + 19 version entries + 8 gates) */
(() => {
  "use strict";
  const grid = document.getElementById("wiki-concept-grid");
  const filterInput = document.getElementById("wiki-filter-input");
  const countBadge = document.getElementById("wiki-count");
  const nodes = document.querySelectorAll("#wiki-graph-svg [data-wiki-topic]");
  const chips = document.querySelectorAll("#wiki-topic-chips [data-wiki-topic]");
  if (!grid) return;
  const lang = document.documentElement.lang === "vi" ? "vi" : "en";
  const esc = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

  const entries = [
    // 12 Crates
    { t: "crate", k: "omni-rust-core", d: "Ring 0 · Schemas v1.0.0, HardwareProfile, Version Catalog, Ed25519+BLAKE3 VC" },
    { t: "crate", k: "omni-rust-ports", d: "Ring 1 · Clock/Fs/Process/Rng capability traits and OS adapters" },
    { t: "crate", k: "omni-rust-architect", d: "Ring 2 · 8-axis router, 10 playbooks, OR001-OR010 syn AST linter" },
    { t: "crate", k: "omni-rust-borrow", d: "Ring 2 · BorrowLoanGraph parser, structural repair ranker, MIR parser" },
    { t: "crate", k: "omni-rust-dst", d: "Ring 2 · Seeded SimClock/SimNet/SimFs crash injection + WAL fixture" },
    { t: "crate", k: "omni-rust-alloc-gate", d: "Quarantine · Test-only CountingAllocator GlobalAlloc (only unsafe crate)" },
    { t: "crate", k: "omni-rust-up", d: "Ring 3 · PATH-shadowing-proof rustup resolver, LLVM finder, watchdog, ddmin, Inbox" },
    { t: "crate", k: "omni-rust-compiler", d: "Ring 3 · CAL 3-ring, warm rust-analyzer holes, speculate, layout, impact" },
    { t: "crate", k: "omni-rust-silicon", d: "Ring 3 · Multi-arch llvm-mca twin (skylake/apple-m3) + Micro-Spike" },
    { t: "crate", k: "omni-rust-verify", d: "Ring 3 · L0-L3 ladder, rust-anything 5.1.1 / REA branches, VC receipt builder" },
    { t: "crate", k: "omni-rust-protocol", d: "Ring 4 · GAP NGC gap-ngc/2.1 (stdio/UDS 0700+0600) & static 6-tool MCP" },
    { t: "crate", k: "omni-rust-cli", d: "Ring 4 · Unified binaries: omni-rust, omni-rustup, omni-rustc" },
    // 10 Lints
    { t: "lint", k: "OR001", d: "Forbid blocking std::fs/sleep/Mutex::lock inside async fn" },
    { t: "lint", k: "OR002", d: "Avoid LinkedList; prefer Vec/VecDeque/SmallVec" },
    { t: "lint", k: "OR003", d: "Require bounded channels for backpressure" },
    { t: "lint", k: "OR004", d: "Flag .clone() churn or Rc<RefCell>/Arc<Mutex> in hot paths" },
    { t: "lint", k: "OR005", d: "Forbid unsafe outside quarantine crates" },
    { t: "lint", k: "OR006", d: "Forbid unwrap/expect/panic in production code" },
    { t: "lint", k: "OR007", d: "Forbid ambient I/O inside *-core crates" },
    { t: "lint", k: "OR008", d: "Check MSRV and Edition feature compatibility" },
    { t: "lint", k: "OR009", d: "Enforce 4-ring workspace dependency layering" },
    { t: "lint", k: "OR010", d: "Flag large unboxed enum variants & struct alignment padding" },
    // 19 Version-Tagged Catalog Entries
    { t: "version", k: "once_lock (1.70)", d: "std::sync::OnceLock replaces once_cell::sync::OnceCell" },
    { t: "version", k: "offset_of (1.77)", d: "core::mem::offset_of! stable layout probe" },
    { t: "version", k: "async_fn_in_trait (1.75)", d: "Native async fn in traits without async_trait macro" },
    { t: "version", k: "c_str_literals (1.77)", d: "c\"...\" CStr literals built into syntax" },
    { t: "version", k: "div_ceil (1.73)", d: "Integer unsigned div_ceil helper" },
    { t: "version", k: "is_some_and (1.70)", d: "Option::is_some_and idiomatic predicate" },
    { t: "version", k: "inline_const (1.79)", d: "const { ... } inline constant expressions" },
    { t: "version", k: "lazy_lock (1.80)", d: "std::sync::LazyLock replaces once_cell::sync::Lazy" },
    { t: "version", k: "expect_lint_attr (1.81)", d: "#[expect(lint)] self-verifying suppression" },
    { t: "version", k: "error_in_core (1.81)", d: "core::error::Error usable in no_std crates" },
    { t: "version", k: "use_precise_capture (1.82)", d: "use<...> RPIT precise lifetime capture" },
    { t: "version", k: "edition_2024_rpit (1.85)", d: "Edition 2024 default RPIT lifetime capture" },
    { t: "version", k: "unsafe_extern_blocks (1.85)", d: "unsafe extern \"C\" required in Edition 2024" },
    { t: "version", k: "unsafe_no_mangle (1.85)", d: "#[unsafe(no_mangle)] required in Edition 2024" },
    { t: "version", k: "unsigned_is_multiple_of (1.87)", d: "usize::is_multiple_of readability helper" },
    { t: "version", k: "let_chains (1.88)", d: "if let Some(a) = x && let Some(b) = y (E2024)" },
    { t: "version", k: "cargo_resolver_3 (1.85)", d: "MSRV-aware Cargo resolver = \"3\"" },
    { t: "version", k: "rustc_public_mir (1.90+)", d: "SemVer-compliant public MIR compiler surface" },
    { t: "version", k: "cargo_unused_deps (1.98+)", d: "Native Cargo unused_dependencies diagnostics" },
    // 8 Gates
    { t: "gate", k: "G0 · Workspace Integrity", d: "0 clippy & manifest warns, 13/13 forbid(unsafe), 0 lint findings" },
    { t: "gate", k: "G1 · Toolchain Isolation", d: "PATH shadowing caught, 9 LLVM tools, ddmin 40->4 lines" },
    { t: "gate", k: "G2 · Borrow & Live LSP", d: "12/12 structural #1, RA let x: Vec<String> + 248 completions" },
    { t: "gate", k: "G3 · Design-as-Lints", d: "OR001-OR010 10/10 TP (TPR=1.0), 0/10 FP (FPR=0.0)" },
    { t: "gate", k: "G4 · DST Determinism", d: "500 seeds: 477/500 fsync, 497/500 net, bit-exact replay, 0/500 fixed" },
    { t: "gate", k: "G5 · Silicon Twin", d: "skylake + apple-m3 llvm-mca, 83.01x zero-alloc SoA micro-spike" },
    { t: "gate", k: "G6 · Port Oracle & VC", d: "rust-anything 4/4 caught, 8/8 vs 6/8 parity, 1-byte tamper rejected" },
    { t: "gate", k: "G7 · GAP NGC & MCP", d: "4 NGC branches (0700/0600 UDS), 6 MCP tools (~600 tok), 11 Cedar policies" },
  ];

  const topicLabels = lang === "vi"
    ? { crate: "Crate", lint: "Lint", version: "Catalog", gate: "Gate" }
    : { crate: "Crate", lint: "Lint", version: "Catalog", gate: "Gate" };

  let activeTopic = "all";
  function syncActiveTopic(topic) {
    activeTopic = topic;
    nodes.forEach((m) => {
      const r = m.querySelector("rect");
      const t = m.querySelector("text");
      if (!r) return;
      const on = (m.dataset.wikiTopic ?? "all") === activeTopic;
      r.setAttribute("fill", on ? "var(--accent-soft)" : "var(--surface-alt)");
      r.setAttribute("stroke", on ? "var(--accent)" : "var(--border)");
      r.setAttribute("stroke-width", on ? "2" : "1.5");
      if (t) t.setAttribute("fill", on ? "var(--accent)" : "var(--text)");
    });
    chips.forEach((c) => c.classList.toggle("is-active", (c.dataset.wikiTopic ?? "all") === activeTopic));
  }

  function render() {
    const q = (filterInput?.value ?? "").trim().toLowerCase();
    const list = entries.filter(
      (e) => (activeTopic === "all" || e.t === activeTopic) && (!q || `${e.k} ${e.d} ${e.t}`.toLowerCase().includes(q))
    );
    if (countBadge) {
      countBadge.textContent = lang === "vi" ? `${list.length} / ${entries.length}` : `${list.length} / ${entries.length}`;
    }
    if (!list.length) {
      grid.innerHTML = `<p class="search-empty" style="grid-column:1/-1">${esc(
        lang === "vi" ? "Không có mục nào khớp bộ lọc hiện tại." : "No entries match your current filter."
      )}</p>`;
      return;
    }
    grid.innerHTML = list
      .map(
        (e) =>
          `<article class="wiki-card"><h3><code>${esc(e.k)}</code> <span class="badge">${esc(topicLabels[e.t] ?? e.t)}</span></h3><p>${esc(e.d)}</p></article>`
      )
      .join("");
  }

  nodes.forEach((n) => {
    const activate = () => {
      syncActiveTopic(n.dataset.wikiTopic ?? "all");
      render();
    };
    n.addEventListener("click", activate);
    n.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter" || ev.key === " ") {
        ev.preventDefault();
        activate();
      }
    });
  });
  chips.forEach((c) => {
    c.addEventListener("click", () => {
      syncActiveTopic(c.dataset.wikiTopic ?? "all");
      render();
    });
  });
  filterInput?.addEventListener("input", render);
  render();
})();

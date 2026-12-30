/* Omni-Rust Portal: Zero-Dependency CSP-Safe Client Interactivity
 * Implements Modern Web Guidance patterns:
 *  - Two-state system/override dark-mode toggle (<meta name="color-scheme">)
 *  - Modal <dialog> scroll-snap mobile drawer with IntersectionObserver + fallbacks
 *  - popover="hint" toggletip ARIA sync + Safari beforetoggle auto fallback
 *  - Live search dialog (/ or Ctrl+K), copy buttons, 8-axis router, 12-crate explorer
 */
(() => {
  "use strict";

  const lang = document.documentElement.lang === "vi" ? "vi" : "en";
  const esc = (s) =>
    String(s ?? "")
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#39;");

  // 1. Two-state dark-mode toggle (modern-web-guidance)
  const metaScheme = document.querySelector('meta[name="color-scheme"]');
  const themeBtn = document.getElementById("theme-toggle");
  const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

  function getStoredScheme() {
    try {
      const v = localStorage.getItem("color-scheme");
      return v === "light" || v === "dark" ? v : null;
    } catch {
      return null;
    }
  }
  function effectiveScheme() {
    return getStoredScheme() ?? (systemDark.matches ? "dark" : "light");
  }
  function syncThemeLabel() {
    if (!themeBtn) return;
    const isDark = effectiveScheme() === "dark";
    themeBtn.setAttribute(
      "aria-label",
      lang === "vi"
        ? isDark ? "Chuyển giao diện sáng" : "Chuyển giao diện tối"
        : isDark ? "Switch to light theme" : "Switch to dark theme"
    );
  }
  function applySchemeMeta(stored) {
    if (metaScheme) metaScheme.setAttribute("content", stored ?? "light dark");
    syncThemeLabel();
  }
  themeBtn?.addEventListener("click", () => {
    const target = effectiveScheme() === "dark" ? "light" : "dark";
    const sys = systemDark.matches ? "dark" : "light";
    try {
      if (target === sys) localStorage.removeItem("color-scheme");
      else localStorage.setItem("color-scheme", target);
    } catch {
      // Ignore storage failures in restricted contexts.
    }
    applySchemeMeta(target === sys ? null : target);
  });
  window.addEventListener("storage", (e) => {
    if (e.key === "color-scheme") applySchemeMeta(getStoredScheme());
  });
  systemDark.addEventListener("change", syncThemeLabel);
  syncThemeLabel();

  // 2. popover="hint" toggletip fallback + ARIA sync (modern-web-guidance)
  const probe = document.createElement("div");
  probe.setAttribute("popover", "hint");
  if ("popover" in probe && probe.popover !== "hint") {
    document.addEventListener(
      "beforetoggle",
      (ev) => {
        const t = ev.target;
        if (!(t instanceof HTMLElement)) return;
        const isToggletip =
          t.getAttribute("popover") === "hint" &&
          t.id &&
          document.querySelector(`[popovertarget="${CSS.escape(t.id)}"]`);
        if (ev.newState === "open" && isToggletip) {
          t.setAttribute("popover", "auto");
        }
      },
      true
    );
  }
  const ownedToggletips = new Set();
  document.querySelectorAll("[interestfor]").forEach((trigger) => {
    const id = trigger.getAttribute("interestfor");
    const target = id ? document.getElementById(id) : null;
    if (!target || target.getAttribute("popover") !== "hint") return;
    if (!target.hasAttribute("role")) target.setAttribute("role", "tooltip");
    if (trigger.hasAttribute("popovertarget")) {
      if (!trigger.hasAttribute("aria-expanded")) {
        trigger.setAttribute("aria-expanded", String(target.matches(":popover-open")));
      }
      ownedToggletips.add(trigger);
    } else if (!trigger.hasAttribute("aria-describedby")) {
      trigger.setAttribute("aria-describedby", id);
    }
  });
  document.addEventListener(
    "toggle",
    (ev) => {
      const target = ev.target;
      if (!(target instanceof HTMLElement) || !target.id) return;
      document
        .querySelectorAll(`[interestfor="${CSS.escape(target.id)}"]`)
        .forEach((tr) => {
          if (ownedToggletips.has(tr)) {
            tr.setAttribute("aria-expanded", String(ev.newState === "open"));
          }
        });
    },
    true
  );

  // 3. Mobile <dialog> scroll-snap drawer with IntersectionObserver + fallbacks
  const drawer = document.getElementById("mobile-drawer");
  const openBtn = document.getElementById("drawer-open");
  const closeBtn = document.getElementById("drawer-close");
  if (drawer instanceof HTMLDialogElement && openBtn && closeBtn) {
    const scroller = drawer.querySelector(".Drawer-scroller");
    const sheet = drawer.querySelector(".Drawer-sheet");
    if (scroller && sheet) {
      async function openDrawer() {
        drawer.showModal();
        openBtn.setAttribute("aria-expanded", "true");
        if (!CSS.supports("scroll-initial-target", "nearest")) {
          scroller.scrollTo({ left: scroller.offsetWidth, behavior: "instant" });
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        }
        scroller.scrollTo({ left: 0, behavior: "auto" });
      }
      function closeDrawer() {
        scroller.scrollTo({ left: scroller.offsetWidth, behavior: "auto" });
        openBtn.setAttribute("aria-expanded", "false");
      }
      const visibleThreshold = 1 / Math.max(window.innerWidth, 1);
      const observer = new IntersectionObserver(
        (entries) => {
          const entry = entries.at(-1);
          if (!entry) return;
          if (entry.intersectionRatio < visibleThreshold && drawer.open) {
            drawer.close();
            openBtn.setAttribute("aria-expanded", "false");
          }
          if (entry.intersectionRatio >= 0.99) {
            openBtn.setAttribute("aria-expanded", "true");
          }
        },
        { root: drawer, threshold: [visibleThreshold, 0.99] }
      );
      observer.observe(sheet);
      if (!CSS.supports("animation-timeline: scroll()")) {
        scroller.addEventListener("scroll", () => {
          const ratio = 1 - scroller.scrollLeft / Math.max(sheet.offsetWidth, 1);
          drawer.style.setProperty("--drawer-backdrop", String(Math.max(0, Math.min(1, ratio))));
        });
      }
      openBtn.addEventListener("click", openDrawer);
      closeBtn.addEventListener("click", closeDrawer);
      drawer.addEventListener("click", (ev) => {
        if (!sheet.contains(ev.target)) closeDrawer();
      });
      drawer.addEventListener("cancel", (ev) => {
        if (ev.cancelable) {
          ev.preventDefault();
          closeDrawer();
        }
      });
    }
  }

  // 4. Copy buttons (supports [data-copy] code blocks and [data-copy-text] inline strings)
  document.addEventListener("click", (ev) => {
    const btn = ev.target instanceof Element ? ev.target.closest("[data-copy], [data-copy-text]") : null;
    if (!btn) return;
    let text = "";
    if (btn.hasAttribute("data-copy-text")) {
      text = btn.getAttribute("data-copy-text") ?? "";
    } else {
      const pre = btn.closest(".code-wrap")?.querySelector("pre code");
      if (!pre) return;
      text = pre.textContent ?? "";
    }
    navigator.clipboard?.writeText(text).then(() => {
      if (!btn.dataset.origLabel) btn.dataset.origLabel = btn.textContent ?? "";
      btn.textContent = lang === "vi" ? "Đã chép" : "Copied";
      btn.classList.add("is-copied");
      clearTimeout(Number(btn.dataset.copyTimer || 0));
      const tid = setTimeout(() => {
        btn.textContent = btn.dataset.origLabel;
        btn.classList.remove("is-copied");
      }, 1400);
      btn.dataset.copyTimer = String(tid);
    }).catch(() => {});
  });

  // 5. Search dialog (/ or Ctrl+K) with keyboard navigation
  const searchDialog = document.getElementById("search-dialog");
  const searchOpen = document.getElementById("search-open");
  const searchClose = document.getElementById("search-close");
  const searchInput = document.getElementById("search-input");
  const searchResults = document.getElementById("search-results");
  const rootPrefix = document.body.dataset.rootPrefix ?? "";
  let searchIdx = -1;

  function syncSearchSelection() {
    if (!searchResults) return;
    const links = Array.from(searchResults.querySelectorAll(".search-item"));
    links.forEach((a, i) => a.classList.toggle("is-selected", i === searchIdx));
    if (searchIdx >= 0 && links[searchIdx]) {
      links[searchIdx].scrollIntoView({ block: "nearest" });
    }
  }

  function renderSearch(q) {
    if (!searchResults) return;
    const items = Array.isArray(window.OMNI_SEARCH_INDEX) ? window.OMNI_SEARCH_INDEX : [];
    const term = q.trim().toLowerCase();
    const hits = items
      .filter((it) => !term || `${it.title} ${it.summary} ${it.text}`.toLowerCase().includes(term))
      .slice(0, 12);
    if (!hits.length) {
      searchIdx = -1;
      searchResults.innerHTML = `<p class="search-empty">${esc(
        lang === "vi" ? "Không tìm thấy mục phù hợp." : "No matching topics found."
      )}</p>`;
      return;
    }
    searchIdx = 0;
    searchResults.innerHTML = hits
      .map(
        (h, i) =>
          `<a class="search-item${i === 0 ? " is-selected" : ""}" href="${esc(rootPrefix + h.url)}"><strong>${esc(h.title)}</strong><span>${esc(h.summary)}</span></a>`
      )
      .join("");
  }
  function openSearch() {
    if (!(searchDialog instanceof HTMLDialogElement)) return;
    if (!searchDialog.open) searchDialog.showModal();
    renderSearch(searchInput?.value ?? "");
    searchInput?.focus();
  }
  searchOpen?.addEventListener("click", openSearch);
  searchClose?.addEventListener("click", () => searchDialog?.close());
  searchInput?.addEventListener("input", () => renderSearch(searchInput.value));
  searchInput?.addEventListener("keydown", (ev) => {
    if (!searchResults) return;
    const links = Array.from(searchResults.querySelectorAll(".search-item"));
    if (!links.length) return;
    if (ev.key === "ArrowDown") {
      ev.preventDefault();
      searchIdx = (searchIdx + 1) % links.length;
      syncSearchSelection();
    } else if (ev.key === "ArrowUp") {
      ev.preventDefault();
      searchIdx = (searchIdx - 1 + links.length) % links.length;
      syncSearchSelection();
    } else if (ev.key === "Enter" && searchIdx >= 0 && links[searchIdx]) {
      ev.preventDefault();
      links[searchIdx].click();
    } else if (ev.key === "Escape") {
      ev.preventDefault();
      searchDialog?.close();
    }
  });
  searchDialog?.addEventListener("click", (ev) => {
    if (ev.target === searchDialog) searchDialog.close();
  });
  document.addEventListener("keydown", (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "k") {
      ev.preventDefault();
      openSearch();
    } else if (ev.key === "/" && !["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName ?? "")) {
      ev.preventDefault();
      openSearch();
    }
  });

  // 6. Interactive 8-Axis Constraint Router (Home)
  const routerRoot = document.getElementById("router-calc");
  if (routerRoot) {
    const presets = {
      performance: { ext: "fixed", own: "cyclic", hot: "hot", share: "pure", trust: "internal", exec: "cpu", life: "compile", rep: "behavior" },
      security: { ext: "fixed", own: "tree", hot: "cold", share: "pure", trust: "untrusted", exec: "cpu", life: "compile", rep: "behavior" },
      distributed: { ext: "fixed", own: "tree", hot: "cold", share: "multi", trust: "untrusted", exec: "io", life: "runtime", rep: "behavior" },
      "legacy-migration": { ext: "open", own: "cyclic", hot: "hot", share: "read", trust: "untrusted", exec: "io", life: "runtime", rep: "schema" },
      "mega-repo": { ext: "open", own: "tree", hot: "cold", share: "read", trust: "internal", exec: "io", life: "compile", rep: "schema" },
    };
    const presetLabels = {
      en: {
        performance: "Performance",
        security: "Security",
        distributed: "Distributed",
        "legacy-migration": "Legacy Migration",
        "mega-repo": "Mega-Repo",
      },
      vi: {
        performance: "Hiệu năng",
        security: "Bảo mật",
        distributed: "Phân tán",
        "legacy-migration": "Di trú Legacy",
        "mega-repo": "Mega-Repo",
      },
    };
    const fields = ["ext", "own", "hot", "share", "trust", "exec", "life", "rep"];
    const out = document.getElementById("router-output");
    const modeBadge = document.getElementById("router-mode-badge");
    const presetBtns = Array.from(routerRoot.querySelectorAll("[data-preset]"));

    function matchPreset(v) {
      for (const [id, p] of Object.entries(presets)) {
        if (fields.every((k) => v[k] === p[k])) return id;
      }
      return null;
    }

    function applyPresetValues(id) {
      const p = presets[id];
      if (!p) return;
      fields.forEach((k) => {
        const el = document.getElementById(`ax-${k}`);
        if (el) el.value = p[k];
      });
    }

    function evaluateRouter() {
      const v = Object.fromEntries(fields.map((k) => [k, document.getElementById(`ax-${k}`)?.value]));
      const matched = matchPreset(v);
      presetBtns.forEach((b) => b.classList.toggle("is-active", b.dataset.preset === matched));
      if (modeBadge) {
        if (matched) {
          modeBadge.textContent = lang === "vi" ? `Mẫu: ${presetLabels.vi[matched]}` : `Preset: ${presetLabels.en[matched]}`;
          modeBadge.className = "badge badge-acc";
        } else {
          modeBadge.textContent = lang === "vi" ? "Tùy chỉnh" : "Custom";
          modeBadge.className = "badge badge-warn";
        }
      }

      const primary = [];
      const dsa = [];
      const warns = [];
      if (v.hot === "hot" || v.own === "cyclic") {
        primary.push("DOD / SoA");
        dsa.push("Flat Vec + typed index / slotmap");
      }
      if (v.ext === "fixed") primary.push("FP / ADT (enum + match)");
      else primary.push("Trait Objects (dyn Trait)");
      if (v.life === "compile") primary.push("Typestate");
      else primary.push("Sans-IO State Machine");
      if (v.trust === "untrusted") dsa.push("Parse-Don't-Validate + SipHash + #![forbid(unsafe_code)]");
      else dsa.push("FxHashMap / AHashMap");
      if (v.share === "read") dsa.push("RCU (arc-swap)");
      if (v.share === "multi") dsa.push("Bounded Actor / sharded map");
      if (v.rep === "schema") primary.push("#[derive] / build.rs");
      else primary.push("Generics + Traits");
      if (v.own === "cyclic" && v.hot === "hot") {
        warns.push(lang === "vi" ? "Chặn xung khắc #1: Không dùng Rc<RefCell>/Arc<Mutex> trong hot path. Dùng Arena/SoA." : "Anti-pattern #1 blocked: avoid Rc<RefCell>/Arc<Mutex> on hot paths; use Arena/SoA.");
      }
      if (v.exec === "io" && v.hot === "hot") {
        warns.push(lang === "vi" ? "Chặn xung khắc #2: Tách CPU nặng khỏi Tokio executor bằng spawn_blocking hoặc rayon." : "Anti-pattern #2 guarded: isolate heavy CPU from Tokio via spawn_blocking or rayon.");
      }
      const tier = v.trust === "untrusted" && (v.exec === "io" || v.exec === "rt")
        ? "L2-L3 (DST + Miri/Kani)"
        : v.hot === "hot"
          ? "L1-L2 (Alloc Gate + llvm-mca)"
          : "L0-L1 (OR001-OR010 + nextest)";

      const cliCmd = matched
        ? `omni-rust arch --preset ${matched} --msrv 1.88.0 --edition 2024 --json`
        : `omni-rust arch --ext ${v.ext} --own ${v.own} --hot ${v.hot} --share ${v.share} --trust ${v.trust} --exec ${v.exec} --life ${v.life} --rep ${v.rep} --msrv 1.88.0 --edition 2024 --json`;
      const copyLbl = lang === "vi" ? "Sao chép" : "Copy";

      if (out) {
        out.innerHTML =
          `<div class="router-summary-grid">` +
          `<div class="router-out-cell"><span class="router-out-label">${lang === "vi" ? "Paradigm chính" : "Primary paradigms"}</span><div class="badge-list">${primary.map((p) => `<span class="badge badge-acc">${esc(p)}</span>`).join("")}</div></div>` +
          `<div class="router-out-cell"><span class="router-out-label">${lang === "vi" ? "DSA & biên bảo vệ" : "DSA & boundary"}</span><div class="badge-list">${dsa.map((d) => `<span class="dsa-pill">${esc(d)}</span>`).join("")}</div></div>` +
          `<div class="router-out-cell"><span class="router-out-label">${lang === "vi" ? "Bậc kiểm chứng" : "Recommended tier"}</span><div class="badge-list"><span class="badge badge-ok">${esc(tier)}</span></div></div>` +
          `</div>` +
          (warns.length ? `<div class="router-warn">${warns.map((w) => esc(w)).join("<br>")}</div>` : "") +
          `<div class="router-cli-bar"><code class="router-cli-cmd">$ ${esc(cliCmd)}</code><button type="button" class="copy-btn" data-copy-text="${esc(cliCmd)}">${esc(copyLbl)}</button></div>`;
      }
    }

    presetBtns.forEach((btn) => {
      btn.addEventListener("click", () => {
        applyPresetValues(btn.dataset.preset);
        evaluateRouter();
      });
    });
    fields.forEach((k) => document.getElementById(`ax-${k}`)?.addEventListener("change", evaluateRouter));
    evaluateRouter();
  }

  // 7. Interactive 12-Crate Ring Explorer (Architecture)
  const ringGrid = document.getElementById("ring-crates-grid");
  if (ringGrid) {
    const crates = [
      { ring: "0", name: "omni-rust-core", role_en: "Canonical v1 schemas, HardwareProfile, 19-entry version catalog, W3C VC v2.0 Ed25519+BLAKE3 receipts.", role_vi: "Schema v1 chuẩn, HardwareProfile, catalog 19 tính năng Rust, receipt W3C VC v2.0." },
      { ring: "1", name: "omni-rust-ports", role_en: "Clock/Fs/Process/Rng capability traits and scrubbed direct-argv OS adapters.", role_vi: "Capability traits Clock/Fs/Process/Rng và OS adapter gọi argv trực tiếp." },
      { ring: "2", name: "omni-rust-architect", role_en: "8-axis router, 5 proven chains, 10 playbooks, and OR001-OR010 syn AST linter.", role_vi: "Router 8 trục, 5 chuỗi vàng, 10 playbook và lint AST OR001-OR010." },
      { ring: "2", name: "omni-rust-borrow", role_en: "rustc JSON borrow loan-graph parser, structural repair ranker, and MIR summary parser.", role_vi: "Phân tích đồ thị borrow JSON, xếp hạng sửa cấu trúc và parser MIR." },
      { ring: "2", name: "omni-rust-dst", role_en: "Seeded SimClock, SimNet, SimFs crash/torn-write simulation & reference WAL store.", role_vi: "Mô phỏng tất định SimClock/SimNet/SimFs crash & WAL chuẩn." },
      { ring: "Q", name: "omni-rust-alloc-gate", role_en: "Isolated test-only CountingAllocator GlobalAlloc (only crate permitted unsafe).", role_vi: "Vùng cách ly duy nhất chứa unsafe: CountingAllocator đo cấp phát heap." },
      { ring: "3", name: "omni-rust-up", role_en: "PATH-shadowing-proof rustup resolver, LLVM finder, watchdog matrix, ddmin, Upstream Inbox.", role_vi: "Resolver rustup chống shadowing, tìm LLVM, watchdog, ddmin và Upstream Inbox." },
      { ring: "3", name: "omni-rust-compiler", role_en: "CAL 3-ring orchestrator, warm rust-analyzer typed-hole daemon, speculative overlays, layout, impact.", role_vi: "CAL 3 vòng, daemon rust-analyzer, speculative overlay, layout và impact." },
      { ring: "3", name: "omni-rust-silicon", role_en: "Multi-arch llvm-mca Silicon Twin (skylake, apple-m3) and release Micro-Spike arena.", role_vi: "Silicon Twin llvm-mca đa kiến trúc và đấu trường Micro-Spike release." },
      { ring: "3", name: "omni-rust-verify", role_en: "L0-L3 ladder, rust-anything 5.1.1 / static branch oracle, and VC receipt builder.", role_vi: "Thang L0-L3, oracle rust-anything 5.1.1/REA và bộ tạo VC receipt." },
      { ring: "4", name: "omni-rust-protocol", role_en: "GAP NGC gap-ngc/2.1 (stdio & 0700/0600 UDS) and compact 6-tool static MCP server.", role_vi: "GAP NGC (stdio & UDS 0700/0600) và MCP tĩnh 6 tool (~600 token)." },
      { ring: "4", name: "omni-rust-cli", role_en: "Three unified clap binaries: omni-rust, omni-rustup, and omni-rustc.", role_vi: "3 binary hợp nhất: omni-rust, omni-rustup và omni-rustc." },
    ];
    function drawRings(filter) {
      ringGrid.innerHTML = crates
        .filter((c) => filter === "all" || c.ring === filter)
        .map(
          (c) =>
            `<article class="wiki-card"><h3><code>${esc(c.name)}</code> <span class="badge ${c.ring === "Q" ? "badge-warn" : "badge-acc"}">${c.ring === "Q" ? "Quarantine" : "Ring " + c.ring}</span></h3><p>${esc(lang === "vi" ? c.role_vi : c.role_en)}</p></article>`
        )
        .join("");
    }
    document.querySelectorAll("#ring-chips [data-ring]").forEach((btn) => {
      btn.addEventListener("click", () => {
        document.querySelectorAll("#ring-chips [data-ring]").forEach((b) => b.classList.remove("is-active"));
        btn.classList.add("is-active");
        drawRings(btn.dataset.ring);
      });
    });
    drawRings("all");
  }

  // 8. Taste-Skill Landing: Headline you can type, cycling crate proof, & scroll reveal
  const intentInput = document.getElementById("ts-intent-input");
  const intentOut = document.getElementById("ts-intent-output");
  if (intentInput && intentOut) {
    const intents = [
      {
        match: /e0502|e0382|e0499|borrow|clone/i,
        tag_en: "BorrowLoanGraph · 14 ms",
        tag_vi: "BorrowLoanGraph · 14 ms",
        ans_en: "ScopeNarrowing ranked #1 (cost 10, zero heap copy). CloneFallback penalized at cost 95.",
        ans_vi: "ScopeNarrowing xếp #1 (cost 10, 0 sao chép heap). CloneFallback bị phạt ở cost 95.",
        cmd: "omni-rustc borrow diag.json --json",
        href: "learn/playground.html#borrow",
      },
      {
        match: /async|block|fs|or001|tokio|lint/i,
        tag_en: "OR001-OR010 X-Ray · 14 ms",
        tag_vi: "X-Ray OR001-OR010 · 14 ms",
        ans_en: "OR001 blocks std::fs inside async fn. Replace with tokio::fs or spawn_blocking before merge.",
        ans_vi: "OR001 chặn std::fs trong async fn. Đổi sang tokio::fs hoặc spawn_blocking trước khi merge.",
        cmd: "omni-rust lint . --json",
        href: "learn/playground.html#xray",
      },
      {
        match: /cache|pad|struct|64|layout|or010|ddmin/i,
        tag_en: "64B Byte-Ruler · OR010",
        tag_vi: "Thước byte 64B · OR010",
        ans_en: "BadLayout drops from 32 B (14 B dead padding) to 24 B when fields sort largest-to-smallest.",
        ans_vi: "BadLayout giảm từ 32 B (14 B padding chết) xuống 24 B khi xếp trường từ lớn xuống nhỏ.",
        cmd: "omni-rustc layout src/lib.rs --json",
        href: "learn/playground.html#layout",
      },
      {
        match: /dst|crash|seed|wal|replay|fsync|500/i,
        tag_en: "500-Seed DST · 26 ms",
        tag_vi: "DST 500 seed · 26 ms",
        ans_en: "Caught skip_fsync in 477/500 seeds (first seed 1) with bit-exact BLAKE3 replay.",
        ans_vi: "Bắt lỗi skip_fsync ở 477/500 seed (seed đầu 1) với replay BLAKE3 khớp bit-exact.",
        cmd: "omni-rust dst --seeds 500 --buggy --json",
        href: "learn/playground.html#dst",
      },
      {
        match: /simd|mca|silicon|soa|aos|speed|83/i,
        tag_en: "Silicon Twin · 1.4 s",
        tag_vi: "Silicon Twin · 1.4 s",
        ans_en: "zero_alloc_soa_static ran at 220 ns p50 (0 allocs) vs 18,263 ns (66,048 allocs), 83.01x faster.",
        ans_vi: "zero_alloc_soa_static đạt 220 ns p50 (0 alloc) so với 18,263 ns (66,048 alloc), nhanh hơn 83.01x.",
        cmd: "omni-rust silicon spike --json",
        href: "learn/playground.html#silicon",
      },
      {
        match: /vc|receipt|tamper|cedar|submit|policy|gap|mcp/i,
        tag_en: "W3C VC & Cedar · 13 ms",
        tag_vi: "W3C VC & Cedar · 13 ms",
        ans_en: "1-byte edit breaks Ed25519 + BLAKE3 offline (exit 3). Automated upstream submit stays forbidden.",
        ans_vi: "Sửa 1 byte làm vỡ Ed25519 + BLAKE3 offline (exit 3). Tự động submit upstream bị khóa cứng.",
        cmd: "omni-rust receipt verify self-receipt.vc.json",
        href: "learn/playground.html#trust",
      },
    ];
    function updateIntent(val) {
      const hit = intents.find((it) => it.match.test(val)) || intents[0];
      intentOut.innerHTML =
        `<div class="ts-io-head"><strong>${esc(lang === "vi" ? hit.tag_vi : hit.tag_en)}</strong>` +
        `<a href="${esc(hit.href)}">${lang === "vi" ? "Mở lab" : "Open lab"}</a></div>` +
        `<p>${esc(lang === "vi" ? hit.ans_vi : hit.ans_en)}</p>` +
        `<pre class="ts-io-cmd"><code>$ ${esc(hit.cmd)}</code></pre>`;
    }
    intentInput.addEventListener("input", () => updateIntent(intentInput.value));
    document.querySelectorAll(".ts-ex-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        intentInput.value = btn.dataset.intent || "";
        updateIntent(intentInput.value);
      });
    });
    updateIntent(intentInput.value);
  }

  const crateSentence = document.getElementById("ts-proof-crates");
  if (crateSentence && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const items = Array.from(crateSentence.querySelectorAll(".ts-crate-item"));
    let idx = 0;
    setInterval(() => {
      items[idx]?.classList.remove("is-lit");
      idx = (idx + 1) % items.length;
      items[idx]?.classList.add("is-lit");
    }, 2000);
  }

  // Choreographed entrance layer (transform & opacity only, prefers-reduced-motion safe)
  const reveals = Array.from(document.querySelectorAll(".ts-reveal"));
  if (reveals.length && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    reveals.forEach((el, i) => {
      el.style.setProperty("--ts-delay", `${(i % 4) * 65}ms`);
    });
    if ("IntersectionObserver" in window) {
      const io = new IntersectionObserver(
        (entries) => {
          entries.forEach((en) => {
            if (en.isIntersecting) {
              en.target.classList.add("is-in");
              io.unobserve(en.target);
            }
          });
        },
        { threshold: 0.08, rootMargin: "0px 0px -24px 0px" }
      );
      reveals.forEach((el) => {
        el.classList.add("ts-will-reveal");
        io.observe(el);
      });
    } else {
      reveals.forEach((el) => el.classList.add("is-in"));
    }
  }
  // Apple-keynote hero video, lightbox theater, chaptered feature demo & Stage.js
  const heroVideo = document.getElementById("launch-film-video");
  const playToggle = document.getElementById("hero-play-toggle");
  const soundToggle = document.getElementById("hero-sound-toggle");
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (heroVideo && reducedMotion) {
    heroVideo.removeAttribute("autoplay");
    heroVideo.pause();
    if (playToggle) {
      playToggle.textContent = lang === "vi" ? "Phát" : "Play";
      playToggle.setAttribute("aria-pressed", "true");
    }
  }
  playToggle?.addEventListener("click", () => {
    if (!heroVideo) return;
    if (heroVideo.paused) {
      heroVideo.play().catch(() => {});
      playToggle.textContent = lang === "vi" ? "Tạm dừng" : "Pause";
      playToggle.setAttribute("aria-pressed", "false");
    } else {
      heroVideo.pause();
      playToggle.textContent = lang === "vi" ? "Phát" : "Play";
      playToggle.setAttribute("aria-pressed", "true");
    }
  });
  soundToggle?.addEventListener("click", () => {
    if (!heroVideo) return;
    heroVideo.muted = !heroVideo.muted;
    if (!heroVideo.muted && heroVideo.paused) heroVideo.play().catch(() => {});
    soundToggle.textContent = heroVideo.muted
      ? (lang === "vi" ? "Bật tiếng" : "Sound on")
      : (lang === "vi" ? "Tắt tiếng" : "Mute");
    soundToggle.setAttribute("aria-pressed", String(!heroVideo.muted));
  });

  const lightbox = document.getElementById("film-lightbox");
  const lbVideo = document.getElementById("lightbox-video");
  const lbOpenBtn = document.getElementById("open-launch-film");
  const lbCloseBtn = document.getElementById("lb-close");
  const lbTabs = Array.from(document.querySelectorAll(".ts-lb-tab"));
  function loadLightboxSource(src, poster) {
    if (!lbVideo) return;
    lbVideo.src = src;
    if (poster) lbVideo.poster = poster;
    lbVideo.currentTime = 0;
    lbVideo.muted = false;
    lbVideo.play().catch(() => {});
  }
  lbOpenBtn?.addEventListener("click", () => {
    if (!lightbox || !lbVideo) return;
    heroVideo?.pause();
    const first = lbTabs[0];
    if (first) {
      lbTabs.forEach((t) => t.classList.remove("is-active"));
      first.classList.add("is-active");
      loadLightboxSource(first.dataset.lbSrc || "", first.dataset.lbPoster || "");
    }
    lightbox.showModal();
  });
  lbTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      lbTabs.forEach((t) => t.classList.remove("is-active"));
      tab.classList.add("is-active");
      loadLightboxSource(tab.dataset.lbSrc || "", tab.dataset.lbPoster || "");
    });
  });
  function closeLightbox() {
    if (!lightbox) return;
    lbVideo?.pause();
    lightbox.close();
    if (heroVideo && !reducedMotion && playToggle?.getAttribute("aria-pressed") !== "true") {
      heroVideo.play().catch(() => {});
    }
  }
  lbCloseBtn?.addEventListener("click", closeLightbox);
  lightbox?.addEventListener("cancel", (ev) => {
    ev.preventDefault();
    closeLightbox();
  });
  lightbox?.addEventListener("click", (ev) => {
    if (ev.target === lightbox) closeLightbox();
  });

  const demoVideo = document.getElementById("demo-video");
  const demoCli = document.getElementById("demo-cli-code");
  const demoLabLink = document.getElementById("demo-open-lab");
  const chapBtns = Array.from(document.querySelectorAll("#demo-chapters .ts-chap-btn"));
  function activateChapter(btn) {
    chapBtns.forEach((b) => b.classList.toggle("is-active", b === btn));
    if (demoCli && btn.dataset.cmd) demoCli.textContent = `$ ${btn.dataset.cmd}`;
    if (demoLabLink && btn.dataset.lab) demoLabLink.href = btn.dataset.lab;
  }
  chapBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      activateChapter(btn);
      if (demoVideo) {
        demoVideo.currentTime = Number(btn.dataset.seek || 0);
        demoVideo.play().catch(() => {});
      }
    });
  });
  demoVideo?.addEventListener("timeupdate", () => {
    const t = demoVideo.currentTime;
    const hit = chapBtns.find((b) => t >= Number(b.dataset.seek || 0) && t < Number(b.dataset.end || 999));
    if (hit && !hit.classList.contains("is-active")) activateChapter(hit);
  });

  if (window.Stage && typeof window.Stage.init === "function") {
    window.Stage.smooth({ lerp: 0.11 });
    window.Stage.init();
    window.Stage.ready();
  }
})();

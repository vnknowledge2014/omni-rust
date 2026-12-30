/* Omni-Rust Visual Playground — Interactive 6-Lab Workbench Engine
 * Zero dependencies, zero raw emojis, CSP-safe (`connect-src 'self'`),
 * Modern Web Guidance accessible tabs + native range sliders + reduced-motion gating.
 * Works 100% statically on GitHub Pages AND upgrades seamlessly to live local binaries
 * via `python3 web/serve.py` (loopback Host/Origin + CSRF token).
 */
(() => {
  "use strict";

  const workbench = document.getElementById("pg-workbench");
  const engineBar = document.getElementById("pg-engine-bar");
  const tablist = document.getElementById("pg-tablist");
  const stage = document.getElementById("pg-stage");
  const DATA = window.OMNI_PLAYGROUND_DATA;
  if (!workbench || !engineBar || !tablist || !stage || !DATA) return;

  const lang = document.documentElement.lang === "vi" ? "vi" : "en";
  const T = DATA.UI[lang];
  const isVi = lang === "vi";
  const prefersReduced = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const esc = (s) =>
    String(s ?? "")
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#39;");

  const state = {
    tab: "borrow",
    live: { connected: false, csrf: null, binaries: {}, versions: {}, lastStatus: "" },
    // Lab 1: Borrow
    borrowScenario: "e0502",
    borrowMode: "broken", // "broken" or repair id
    borrowLiveOutput: null,
    // Lab 2: X-Ray
    lintPreset: "ai_slop",
    lintCrate: "demo-core",
    lintAddTokio: true,
    lintCode: DATA.LINT_PRESETS.ai_slop.code,
    lintSelectedRule: "OR001",
    lintLiveFindings: null,
    lintLiveMeta: null,
    // Lab 3: Layout & ddmin
    structPreset: "bad_layout",
    structName: DATA.STRUCT_PRESETS.bad_layout.name,
    structFields: DATA.STRUCT_PRESETS.bad_layout.fields.map((f) => ({ ...f })),
    addFieldName: "extra",
    addFieldType: "u8",
    ddminIter: 0,
    // Lab 4: DST
    dstMode: "skip_fsync",
    dstStep: 0,
    dstPlaying: false,
    dstTimer: null,
    dstSelectedSeed: 1,
    dstReplayMatch: null,
    dstLiveNote: null,
    // Lab 5: Silicon
    siliconTargets: DATA.SILICON.targets.map((t) => ({ ...t })),
    siliconSpikeKey: "g5_500",
    siliconRacePct: 100,
    siliconRacing: false,
    siliconRaf: null,
    siliconLiveNote: null,
    // Lab 6: Trust
    receiptText: JSON.stringify(DATA.TRUST.receipt, null, 2),
    receiptTamperIdx: -1,
    receiptLiveRes: null,
    portMode: "mutant",
    portBusy: false,
    portSelftestNote: null,
    cedarActionId: "submit",
    cedarLiveRes: null,
  };

  function syncRangeVars(el) {
    if (!el) return;
    el.style.setProperty("--attr-min", el.min || "0");
    el.style.setProperty("--attr-max", el.max || "100");
    el.style.setProperty("--control-value", el.value || "0");
  }

  // =========================================================================
  // Engine B (Local Companion Server) Probe & Hardened CSRF Fetch
  // =========================================================================
  async function probeLocalEngine() {
    const h = window.location.hostname;
    if (h !== "127.0.0.1" && h !== "localhost") {
      renderEngineBar();
      return;
    }
    try {
      const r = await fetch("/api/status", { method: "GET", cache: "no-store" });
      if (r.ok) {
        const j = await r.json();
        if (j && j.live && j.csrf_token) {
          state.live = {
            connected: true,
            csrf: j.csrf_token,
            binaries: j.binaries || {},
            versions: j.versions || {},
            lastStatus: "",
          };
        }
      }
    } catch {
      // Static server (no /api/status) — stay gracefully in static engine mode
    }
    renderEngineBar();
    renderActiveTab();
  }

  async function runLiveOp(payload) {
    if (!state.live.connected || !state.live.csrf) {
      return { ok: false, error: isVi ? "Chưa kết nối python3 web/serve.py" : "Not connected to python3 web/serve.py" };
    }
    try {
      const r = await fetch("/api/run", {
        method: "POST",
        cache: "no-store",
        headers: {
          "Content-Type": "application/json",
          "X-Omni-Csrf": state.live.csrf,
        },
        body: JSON.stringify(payload),
      });
      const j = await r.json();
      if (!r.ok) return { ok: false, status: r.status, error: j.error || `HTTP ${r.status}` };
      return { ok: true, ...j };
    } catch (err) {
      return { ok: false, error: String(err) };
    }
  }

  function renderEngineBar() {
    if (state.live.connected) {
      const bins = Object.entries(state.live.binaries)
        .filter(([, v]) => v)
        .map(([k]) => k.replace("_", "-"))
        .join(", ");
      engineBar.innerHTML =
        `<div class="pg-engine-status is-live">` +
        `<span class="pg-dot is-live" aria-hidden="true"></span>` +
        `<div><strong>${esc(T.engine_live_badge)}</strong>` +
        `<span class="pg-engine-sub">${esc(T.engine_live_sub)} · <code>${esc(bins || "none")}</code></span></div>` +
        `</div>` +
        `<span class="badge badge-ok">CSRF + Loopback</span>`;
    } else {
      engineBar.innerHTML =
        `<div class="pg-engine-status">` +
        `<span class="pg-dot" aria-hidden="true"></span>` +
        `<div><strong>${esc(T.engine_static_badge)}</strong>` +
        `<span class="pg-engine-sub">${esc(T.engine_static_hint)} <code>python3 web/serve.py</code></span></div>` +
        `</div>` +
        `<button type="button" class="copy-btn pg-copy-cmd" data-copy-text="python3 web/serve.py">${esc(T.copy)} cmd</button>`;
      engineBar.querySelector("[data-copy-text]")?.addEventListener("click", (ev) => {
        const btn = ev.currentTarget;
        const txt = btn.getAttribute("data-copy-text") || "";
        navigator.clipboard?.writeText(txt).catch(() => {});
        btn.textContent = T.copied;
        setTimeout(() => { btn.textContent = `${T.copy} cmd`; }, 1400);
      });
    }
  }

  // =========================================================================
  // Accessible Tablist (Modern Web Guidance)
  // =========================================================================
  function stopActiveTimers() {
    if (state.dstTimer) {
      clearInterval(state.dstTimer);
      state.dstTimer = null;
      state.dstPlaying = false;
    }
    if (state.siliconRaf) {
      cancelAnimationFrame(state.siliconRaf);
      state.siliconRaf = null;
      state.siliconRacing = false;
    }
  }

  function setTab(id, updateHash = true, focusSelected = false) {
    if (!T.tabs.some((t) => t.id === id)) id = "borrow";
    if (state.tab !== id) stopActiveTimers();
    state.tab = id;
    if (updateHash && window.location.hash !== `#${id}`) {
      history.replaceState(null, "", `#${id}`);
    }
    renderTablist(focusSelected);
    renderActiveTab();
  }

  function renderTablist(focusSelected = false) {
    tablist.innerHTML = T.tabs
      .map((t) => {
        const sel = t.id === state.tab;
        return (
          `<button type="button" role="tab" class="tab-btn pg-tab-btn" id="pg-tab-${esc(t.id)}" ` +
          `data-pg-tab="${esc(t.id)}" aria-selected="${sel}" tabindex="${sel ? "0" : "-1"}">` +
          `${esc(t.label)}</button>`
        );
      })
      .join("");

    const btns = Array.from(tablist.querySelectorAll("[data-pg-tab]"));
    btns.forEach((b, i) => {
      b.addEventListener("click", () => setTab(b.dataset.pgTab, true, false));
      b.addEventListener("keydown", (ev) => {
        let next = -1;
        if (ev.key === "ArrowRight") next = (i + 1) % btns.length;
        else if (ev.key === "ArrowLeft") next = (i - 1 + btns.length) % btns.length;
        else if (ev.key === "Home") next = 0;
        else if (ev.key === "End") next = btns.length - 1;
        if (next >= 0) {
          ev.preventDefault();
          setTab(btns[next].dataset.pgTab, true, true);
        }
      });
    });

    const activeEl = tablist.querySelector(`[data-pg-tab="${state.tab}"]`);
    if (activeEl) {
      activeEl.scrollIntoView({ block: "nearest", inline: "nearest" });
      if (focusSelected) activeEl.focus();
    }
  }

  function renderActiveTab() {
    stage.setAttribute("role", "tabpanel");
    stage.setAttribute("aria-labelledby", `pg-tab-${state.tab}`);
    stage.setAttribute("tabindex", "0");
    if (state.tab === "borrow") renderBorrowLab();
    else if (state.tab === "xray") renderXrayLab();
    else if (state.tab === "layout") renderLayoutLab();
    else if (state.tab === "dst") renderDstLab();
    else if (state.tab === "silicon") renderSiliconLab();
    else if (state.tab === "trust") renderTrustLab();
  }

  function liveRunBtnHtml(id, labelEn, labelVi) {
    if (!state.live.connected) return "";
    return `<button type="button" class="btn pg-live-btn" id="${esc(id)}"><span class="pg-dot is-live" aria-hidden="true"></span>${esc(isVi ? labelVi : labelEn)}</button>`;
  }

  // =========================================================================
  // LAB 1 — BORROW LOAN GRAPH VISUALIZER
  // =========================================================================
  function buildBorrowSvg(sc, activeRepair) {
    const isBroken = !activeRepair;
    const isClone = activeRepair && activeRepair.penalty;
    const heapBlocks = activeRepair ? activeRepair.heapBlocks : 1;
    const cost = activeRepair ? activeRepair.cost : 100;
    const accentStroke = isBroken ? "var(--danger)" : isClone ? "var(--danger)" : "var(--ok)";
    const costColor = isBroken ? "var(--danger)" : isClone ? "var(--danger)" : cost <= 20 ? "var(--ok)" : "var(--warn)";
    const costLabel = isBroken
      ? (isVi ? "COMPILE FAIL" : "COMPILE FAIL")
      : isClone
        ? `Idiom Cost ${cost}/100 (PENALTY)`
        : `Idiom Cost ${cost}/100`;
    const costBarW = Math.round((Math.min(100, cost) / 100) * 280);

    const heap2Svg = heapBlocks === 2
      ? `<g>` +
        `<rect x="308" y="138" width="206" height="58" rx="8" fill="var(--surface-alt)" stroke="var(--danger)" stroke-width="2" stroke-dasharray="5 3"/>` +
        `<text x="322" y="162" font-size="11" font-weight="700" fill="var(--danger)">HEAP #2 (DUPLICATED!)</text>` +
        `<text x="322" y="182" font-size="11" fill="var(--muted)" font-family="Geist Mono, monospace">[1, 2, 3]  +1 alloc</text>` +
        `<path d="M 196 154 L 304 166" fill="none" stroke="var(--danger)" stroke-width="2" marker-end="url(#bg-arr-red)"/>` +
        `</g>`
      : `<g>` +
        `<rect x="308" y="138" width="206" height="58" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5" stroke-dasharray="4 4"/>` +
        `<text x="411" y="164" text-anchor="middle" font-size="11" font-weight="600" fill="var(--ok)">${isVi ? "0 bản sao heap thêm" : "0 extra heap copies"}</text>` +
        `<text x="411" y="182" text-anchor="middle" font-size="10.5" fill="var(--muted)">zero-allocation repair</text>` +
        `</g>`;

    const stack2Label = isBroken
      ? (sc.id === "e0382" ? "moved_val (dead)" : sc.id === "e0499" ? "loan_b (&mut)" : "first (&buf[0])")
      : isClone
        ? "snap (clone!)"
        : "loan_ok (NLL)";

    const stack2Stroke = isBroken ? "var(--danger)" : isClone ? "var(--danger)" : "var(--ok)";

    const conflictPath = isBroken
      ? `<path d="M 196 154 L 248 154 L 248 92 L 304 92" fill="none" stroke="var(--danger)" stroke-width="2.2" marker-end="url(#bg-arr-red)"/>` +
        `<rect x="218" y="110" width="60" height="22" rx="4" fill="var(--danger)"/>` +
        `<text x="248" y="125" text-anchor="middle" font-size="10" font-weight="700" fill="#ffffff">${esc(sc.code)}</text>`
      : isClone
        ? `<path d="M 196 90 L 304 90" fill="none" stroke="var(--accent)" stroke-width="2" marker-end="url(#bg-arr-acc)"/>`
        : `<path d="M 196 90 L 304 90" fill="none" stroke="var(--ok)" stroke-width="2" marker-end="url(#bg-arr-ok)"/>` +
          `<path d="M 196 154 L 248 154 L 248 98 L 304 98" fill="none" stroke="var(--ok)" stroke-width="1.6" stroke-dasharray="4 3" marker-end="url(#bg-arr-ok)"/>`;

    return (
      `<svg viewBox="0 0 540 300" width="540" height="300" role="img" aria-label="BorrowLoanGraph stack and heap visualizer" font-family="Geist, system-ui, sans-serif">` +
      `<title>BorrowLoanGraph Memory State</title>` +
      `<defs>` +
      `<marker id="bg-arr-ok" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--ok)"/></marker>` +
      `<marker id="bg-arr-red" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--danger)"/></marker>` +
      `<marker id="bg-arr-acc" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--accent)"/></marker>` +
      `</defs>` +
      `<rect x="12" y="14" width="212" height="196" rx="10" fill="var(--surface)" stroke="var(--border)" stroke-width="1.5"/>` +
      `<text x="26" y="38" font-size="11" font-weight="700" fill="var(--muted)" letter-spacing="0.06em">STACK FRAME</text>` +
      `<rect x="28" y="56" width="168" height="58" rx="8" fill="var(--surface-alt)" stroke="${accentStroke}" stroke-width="1.8"/>` +
      `<text x="40" y="79" font-size="12" font-weight="700" fill="var(--text)" font-family="Geist Mono, monospace">${esc(sc.binding)}</text>` +
      `<text x="40" y="99" font-size="10.5" fill="var(--muted)" font-family="Geist Mono, monospace">ptr | len:3 | cap:4</text>` +
      `<rect x="28" y="128" width="168" height="56" rx="8" fill="var(--surface-alt)" stroke="${stack2Stroke}" stroke-width="1.8"/>` +
      `<text x="40" y="151" font-size="11.5" font-weight="700" fill="${stack2Stroke}" font-family="Geist Mono, monospace">${esc(stack2Label)}</text>` +
      `<text x="40" y="170" font-size="10" fill="var(--muted)">${isBroken ? (isVi ? "Xung đột lifetime" : "Lifetime overlap") : isClone ? (isVi ? "Sao chép dư thừa" : "Redundant clone") : (isVi ? "An toàn (NLL)" : "Disjoint (NLL)")}</text>` +
      `<rect x="292" y="14" width="236" height="196" rx="10" fill="var(--surface)" stroke="var(--border)" stroke-width="1.5"/>` +
      `<text x="308" y="38" font-size="11" font-weight="700" fill="var(--muted)" letter-spacing="0.06em">HEAP BUFFER</text>` +
      `<rect x="308" y="56" width="206" height="58" rx="8" fill="var(--surface-alt)" stroke="var(--accent)" stroke-width="1.8"/>` +
      `<text x="322" y="80" font-size="11" font-weight="700" fill="var(--accent)">HEAP #1 (OWNED)</text>` +
      `<text x="322" y="100" font-size="11" fill="var(--text)" font-family="Geist Mono, monospace">[1, 2, 3${!isBroken ? ", 4" : ""}]  cap=4</text>` +
      heap2Svg +
      conflictPath +
      `<rect x="12" y="226" width="516" height="60" rx="10" fill="var(--surface)" stroke="var(--border)" stroke-width="1.5"/>` +
      `<text x="28" y="251" font-size="11" font-weight="700" fill="var(--text)">OMNI-RUST SCORE</text>` +
      `<rect x="148" y="238" width="280" height="18" rx="9" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1"/>` +
      `<rect x="148" y="238" width="${costBarW}" height="18" rx="9" fill="${costColor}"/>` +
      `<text x="440" y="252" font-size="11" font-weight="700" fill="${costColor}" font-family="Geist Mono, monospace">${esc(isBroken ? "ERR" : `${cost}/100`)}</text>` +
      `<text x="28" y="276" font-size="9.5" fill="var(--muted)">${esc(costLabel)} · ${isVi ? "Ưu tiên sửa cấu trúc hơn .clone()" : "Structural repair beats .clone()"}</text>` +
      `</svg>`
    );
  }

  function renderBorrowLab() {
    const sc = DATA.BORROW_SCENARIOS[state.borrowScenario];
    const activeRepair = state.borrowMode === "broken" ? null : sc.repairs.find((r) => r.id === state.borrowMode) || null;
    const codeLines = activeRepair ? activeRepair.lines : sc.lines;

    const scenarioChips = Object.values(DATA.BORROW_SCENARIOS)
      .map((s) => `<button type="button" class="chip ${s.id === sc.id ? "is-active" : ""}" data-b-sc="${esc(s.id)}">${esc(isVi ? s.title_vi : s.title_en)}</button>`)
      .join("");

    const modeChips =
      `<button type="button" class="step-btn ${state.borrowMode === "broken" ? "is-active" : ""}" data-b-mode="broken">${esc(isVi ? "Mã gốc lỗi" : "Broken Code")}</button>` +
      sc.repairs
        .map((r) => {
          const cls = r.penalty ? "pg-btn-danger" : r.cost === 10 ? "pg-btn-ok" : "";
          return `<button type="button" class="step-btn ${cls} ${state.borrowMode === r.id ? "is-active" : ""}" data-b-mode="${esc(r.id)}">${esc(r.id)} (${r.cost})</button>`;
        })
        .join("");

    const linesHtml = codeLines
      .map((ln) => {
        const badges = ln.perms
          .map((p) => `<span class="pg-perm-pill pg-perm-${esc(p.toLowerCase())}">${esc(p)}</span>`)
          .join("");
        const railCls = ln.loan ? `pg-loan-${ln.loan}` : "";
        return (
          `<div class="pg-code-line ${railCls}">` +
          `<span class="pg-ln">${ln.n}</span>` +
          `<span class="pg-src">${esc(ln.txt)}</span>` +
          `<span class="pg-perms">${badges}</span>` +
          `</div>`
        );
      })
      .join("");

    const noteTxt = activeRepair ? (isVi ? activeRepair.note_vi : activeRepair.note_en) : (isVi ? sc.summary_vi : sc.summary_en);
    const liveOutHtml = state.borrowLiveOutput
      ? `<div class="code-wrap mt-sm"><div class="code-head"><span>${esc(T.live_badge_prefix)} · omni-rustc borrow (${esc(state.borrowLiveOutput.elapsed_ms)} ms)</span></div><pre><code>${esc(state.borrowLiveOutput.summary)}</code></pre></div>`
      : "";

    stage.innerHTML =
      `<div class="pg-lab-head">` +
      `<div><h2>${esc(isVi ? "Phòng Lab 1: Đồ thị Quyền mượn (BorrowLoanGraph)" : "Lab 1: Borrow Loan Graph & Idiom Ranking")}</h2>` +
      `<p class="muted mb-0">${esc(isVi ? "Thấy rõ vì sao Omni-Rust xếp sửa cấu trúc (cost 10) trên .clone() lười biếng (cost 95)." : "Watch why Omni-Rust ranks structural borrow fixes (cost 10) ahead of lazy .clone() workarounds (cost 95).")}</p></div>` +
      liveRunBtnHtml("pg-run-borrow", "Run Live omni-rustc borrow", "Chạy omni-rustc borrow thật") +
      `</div>` +
      `<div class="chip-row">${scenarioChips}</div>` +
      `<div class="pg-split">` +
      `<div class="pg-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "Mã nguồn & Quyền Aquascope [R W O]" : "Source & Aquascope Permissions [R W O]")}</strong><span class="badge ${activeRepair ? (activeRepair.penalty ? "badge-danger" : "badge-ok") : "badge-danger"}">${esc(activeRepair ? activeRepair.id : sc.code)}</span></div>` +
      `<div class="chip-row mt-0">${modeChips}</div>` +
      `<div class="pg-code-lines">${linesHtml}</div>` +
      `<p class="pg-explain">${esc(noteTxt)}</p>` +
      liveOutHtml +
      `</div>` +
      `<div class="pg-card pg-canvas-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "Bản đồ Stack / Heap & Điểm Idiom" : "Stack / Heap State & Idiom Score")}</strong><span class="badge">${heapCountLabel(activeRepair)}</span></div>` +
      `<div class="diagram-scroll">${buildBorrowSvg(sc, activeRepair)}</div>` +
      `</div></div>`;

    stage.querySelectorAll("[data-b-sc]").forEach((b) =>
      b.addEventListener("click", () => {
        state.borrowScenario = b.dataset.bSc;
        state.borrowMode = "broken";
        state.borrowLiveOutput = null;
        renderBorrowLab();
      })
    );
    stage.querySelectorAll("[data-b-mode]").forEach((b) =>
      b.addEventListener("click", () => {
        state.borrowMode = b.dataset.bMode;
        renderBorrowLab();
      })
    );
    stage.querySelector("#pg-run-borrow")?.addEventListener("click", async (ev) => {
      const btn = ev.currentTarget;
      btn.disabled = true;
      btn.textContent = T.live_btn_running;
      const res = await runLiveOp({ op: "borrow", scenario: state.borrowScenario });
      if (res.ok && res.data && res.data.repairs && res.data.repairs[0]) {
        const rep = res.data.repairs[0];
        const ranked = (rep.repairs || []).map((c, i) => `#${i + 1} ${c.strategy} (cost=${c.idiom_cost}${c.idiom_penalty ? ", PENALTY" : ""})`).join("\n");
        state.borrowLiveOutput = {
          elapsed_ms: res.elapsed_ms,
          summary: `error_code=${rep.error_code} | binding=${rep.graph?.primary_binding}\n${ranked}`,
        };
      } else {
        state.borrowLiveOutput = { elapsed_ms: 0, summary: res.error || "failed" };
      }
      renderBorrowLab();
    });
  }

  function heapCountLabel(activeRepair) {
    const blocks = activeRepair ? activeRepair.heapBlocks : 1;
    return isVi ? `${blocks} khối Heap` : `${blocks} Heap Block${blocks > 1 ? "s" : ""}`;
  }

  // =========================================================================
  // LAB 2 — AI-SLOP X-RAY (OR001–OR010)
  // =========================================================================
  function evaluateLintClient(code, crateName, addTokio) {
    const findings = {};
    const hit = (ruleId, msg) => {
      if (!findings[ruleId]) findings[ruleId] = [];
      findings[ruleId].push(msg);
    };
    const isCore = crateName.endsWith("-core");
    const hasAsync = /\basync\s+fn\b|\basync\s*\{/.test(code);
    const hasBlocking = /std::fs::|thread::sleep|\.lock\s*\(/.test(code);
    if (hasAsync && hasBlocking) hit("OR001", isVi ? "Phát hiện lệnh blocking trong ngữ cảnh async." : "Blocking call detected inside async context.");
    if (/LinkedList/.test(code)) hit("OR002", isVi ? "Dùng std::collections::LinkedList." : "LinkedList usage detected.");
    if (/mpsc::channel\s*(?:::<[^>]+>)?\s*\(\s*\)/.test(code)) hit("OR003", isVi ? "mpsc::channel() không giới hạn backpressure." : "Unbounded mpsc::channel() lacks backpressure.");
    const cloneCount = (code.match(/\.clone\s*\(\s*\)/g) || []).length;
    if (cloneCount >= 3 || /Rc\s*<\s*RefCell|Arc\s*<\s*Mutex/.test(code)) {
      hit("OR004", isVi ? `Phát hiện ${cloneCount}x .clone() / Rc<RefCell> / Arc<Mutex>.` : `Detected ${cloneCount}x .clone() / Rc<RefCell> / Arc<Mutex>.`);
    }
    if (/\bunsafe\s*\{|\bunsafe\s+fn\b/.test(code)) hit("OR005", isVi ? "Khối unsafe nằm ngoài crate quarantine." : "unsafe block outside quarantine crate.");
    if (/\.unwrap\s*\(|\.expect\s*\(|panic!\s*\(/.test(code)) hit("OR006", isVi ? "Phát hiện .unwrap()/.expect()/panic! trong code production." : "Production .unwrap()/.expect()/panic! detected.");
    if (isCore && /std::fs::|std::net::|SystemTime::now|Instant::now/.test(code)) hit("OR007", isVi ? "I/O trực tiếp trong crate *-core." : "Direct ambient I/O inside *-core crate.");
    if (/\blet\s+Some\([^)]+\)\s*=.*&&|\bunsafe_op_in_unsafe_fn\b/.test(code)) hit("OR008", isVi ? "Cú pháp yêu cầu Edition/MSRV cao hơn." : "Syntax requires newer MSRV/Edition.");
    if (isCore && addTokio) hit("OR009", isVi ? "demo-core kéo runtime bị cấm 'tokio'." : "demo-core depends on forbidden runtime 'tokio'.");
    // Struct padding check (simplified exact align estimator)
    const structRe = /struct\s+(\w+)\s*\{([^}]+)\}/g;
    let m;
    while ((m = structRe.exec(code)) !== null) {
      const sName = m[1];
      const fields = [...m[2].matchAll(/:\s*([A-Za-z0-9_&<>]+)/g)].map((x) => x[1]);
      if (fields.length >= 2) {
        const res = computeLayout(fields.map((t, idx) => ({ name: `f${idx}`, type: t })));
        if (res.padBytes >= 12) {
          hit("OR010", isVi ? `Struct ${sName} lãng phí ${res.padBytes}B padding (${res.recoverable}B thu hồi được).` : `Struct ${sName} wastes ${res.padBytes}B padding (${res.recoverable}B recoverable).`);
        }
      }
    }
    return findings;
  }

  function buildFailureVizSvg(rule) {
    const v = rule.viz;
    if (v === "tokio") {
      return `<svg viewBox="0 0 460 176" width="460" height="176" role="img" aria-label="OR001 Tokio worker starvation diagram" font-family="Geist, system-ui, sans-serif"><title>Tokio Starvation</title>` +
        `<text x="16" y="24" font-size="11" font-weight="700" fill="var(--danger)">OR001: WORKER THREAD STALL</text>` +
        [0, 1, 2, 3].map((i) => {
          const y = 40 + i * 32;
          const blocked = i === 1;
          return `<text x="16" y="${y + 15}" font-size="10.5" fill="var(--muted)" font-family="Geist Mono, monospace">W${i}</text>` +
            `<rect x="44" y="${y}" width="396" height="22" rx="5" fill="var(--surface-alt)" stroke="${blocked ? "var(--danger)" : "var(--border)"}" stroke-width="1.2"/>` +
            (blocked
              ? `<rect x="48" y="${y + 3}" width="340" height="16" rx="3" fill="var(--danger)"/><text x="218" y="${y + 15}" text-anchor="middle" font-size="10" font-weight="700" fill="#fff">std::fs::read BLOCKED (p99 spike!)</text>`
              : `<rect x="48" y="${y + 3}" width="90" height="16" rx="3" fill="var(--ok)"/><rect x="150" y="${y + 3}" width="80" height="16" rx="3" fill="var(--ok)"/><rect x="242" y="${y + 3}" width="110" height="16" rx="3" fill="var(--ok)"/>`);
        }).join("") + `</svg>`;
    }
    if (v === "queue") {
      return `<svg viewBox="0 0 460 176" width="460" height="176" role="img" aria-label="OR003 unbounded queue OOM diagram" font-family="Geist, system-ui, sans-serif"><title>Queue Overflow</title>` +
        `<text x="16" y="24" font-size="11" font-weight="700" fill="var(--warn)">OR003: UNBOUNDED OOM QUEUE</text>` +
        `<rect x="16" y="54" width="90" height="64" rx="8" fill="var(--surface-alt)" stroke="var(--accent)" stroke-width="1.8"/><text x="61" y="90" text-anchor="middle" font-size="11" font-weight="700" fill="var(--text)">Producer</text>` +
        `<rect x="134" y="48" width="194" height="76" rx="8" fill="var(--surface-alt)" stroke="var(--danger)" stroke-width="1.8" stroke-dasharray="5 3"/>` +
        [0,1,2,3,4,5,6,7,8].map((i) => `<rect x="${142 + i * 20}" y="60" width="16" height="52" rx="3" fill="${i > 5 ? "var(--danger)" : "var(--warn)"}"/>`).join("") +
        `<text x="231" y="144" text-anchor="middle" font-size="10.5" font-weight="700" fill="var(--danger)">cap = ∞ (RAM Exhaustion!)</text>` +
        `<rect x="354" y="54" width="90" height="64" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.8"/><text x="399" y="90" text-anchor="middle" font-size="11" font-weight="700" fill="var(--muted)">Slow Rx</text></svg>`;
    }
    if (v === "unsafe" || v === "ring" || v === "coreio") {
      return `<svg viewBox="0 0 460 176" width="460" height="176" role="img" aria-label="Architecture ring breach diagram" font-family="Geist, system-ui, sans-serif"><title>Ring Breach</title>` +
        `<text x="16" y="24" font-size="11" font-weight="700" fill="var(--danger)">${esc(rule.id)}: BOUNDARY BREACH</text>` +
        `<rect x="20" y="42" width="186" height="106" rx="10" fill="var(--surface-alt)" stroke="var(--ok)" stroke-width="2"/><text x="113" y="68" text-anchor="middle" font-size="11" font-weight="700" fill="var(--ok)">RING 0 (*-core)</text><text x="113" y="92" text-anchor="middle" font-size="10.5" fill="var(--muted)">forbid(unsafe_code)</text><text x="113" y="110" text-anchor="middle" font-size="10.5" fill="var(--muted)">no I/O · no tokio</text>` +
        `<rect x="254" y="42" width="186" height="106" rx="10" fill="var(--surface-alt)" stroke="var(--danger)" stroke-width="2"/><text x="347" y="68" text-anchor="middle" font-size="11" font-weight="700" fill="var(--danger)">${v === "unsafe" ? "RAW UNSAFE" : "RING 3 RUNTIME"}</text><text x="347" y="96" text-anchor="middle" font-size="10.5" fill="var(--text)">${v === "unsafe" ? "UB / memory leak" : "tokio / std::fs"}</text>` +
        `<line x1="254" y1="95" x2="188" y2="95" stroke="var(--danger)" stroke-width="3"/><text x="230" y="84" text-anchor="middle" font-size="10" font-weight="700" fill="var(--danger)">LEAK</text></svg>`;
    }
    return `<svg viewBox="0 0 460 176" width="460" height="176" role="img" aria-label="Rule impact visual" font-family="Geist, system-ui, sans-serif"><title>${esc(rule.id)}</title>` +
      `<text x="16" y="24" font-size="11" font-weight="700" fill="${rule.sev === "ERR" ? "var(--danger)" : "var(--warn)"}">${esc(rule.id)}: ${esc(isVi ? rule.title_vi : rule.title_en)}</text>` +
      `<rect x="16" y="44" width="204" height="104" rx="10" fill="var(--surface-alt)" stroke="${rule.sev === "ERR" ? "var(--danger)" : "var(--warn)"}" stroke-width="2"/>` +
      `<text x="118" y="76" text-anchor="middle" font-size="12" font-weight="700" fill="${rule.sev === "ERR" ? "var(--danger)" : "var(--warn)"}">${isVi ? "NGUY CƠ KHI CHẠY" : "RUNTIME RISK"}</text>` +
      `<text x="118" y="102" text-anchor="middle" font-size="10.5" fill="var(--text)">${v === "panic" ? "thread panicked!" : v === "clone" ? "alloc storm (3x+)" : v === "padding" ? "14B dead gap/struct" : v === "cache" ? "L1 cache miss" : "MSRV break"}</text>` +
      `<text x="118" y="122" text-anchor="middle" font-size="10" fill="var(--muted)">severity: ${esc(rule.sev)}</text>` +
      `<rect x="240" y="44" width="204" height="104" rx="10" fill="var(--surface-alt)" stroke="var(--ok)" stroke-width="2"/>` +
      `<text x="342" y="76" text-anchor="middle" font-size="12" font-weight="700" fill="var(--ok)">${isVi ? "CÁCH SỬA CHUẨN" : "IDIOMATIC FIX"}</text>` +
      `<text x="342" y="102" text-anchor="middle" font-size="10.5" fill="var(--text)">${v === "panic" ? "Result<T, E> + ?" : v === "clone" ? "&T / &[T] borrow" : v === "padding" ? "largest -> smallest" : v === "cache" ? "Vec / VecDeque" : "gate via omni-rustup"}</text>` +
      `<text x="342" y="122" text-anchor="middle" font-size="10" fill="var(--ok)">0 errors · 0 warns</text></svg>`;
  }

  function renderXrayLab() {
    const clientFindings = evaluateLintClient(state.lintCode, state.lintCrate, state.lintAddTokio);
    const activeFindings = state.lintLiveFindings || clientFindings;
    const totalHits = Object.values(activeFindings).reduce((a, b) => a + b.length, 0);
    const ruleObj = DATA.OR_RULES.find((r) => r.id === state.lintSelectedRule) || DATA.OR_RULES[0];

    const ledsHtml = DATA.OR_RULES.map((r) => {
      const hits = activeFindings[r.id] || [];
      const active = r.id === state.lintSelectedRule;
      const stCls = hits.length > 0 ? (r.sev === "ERR" ? "is-err" : "is-warn") : "is-ok";
      const badgeTxt = hits.length > 0 ? `${hits.length} ${r.sev}` : "PASS";
      return (
        `<button type="button" class="pg-led ${stCls} ${active ? "is-selected" : ""}" data-rule="${esc(r.id)}">` +
        `<span class="pg-led-id">${esc(r.id)}</span>` +
        `<span class="pg-led-state">${esc(badgeTxt)}</span>` +
        `</button>`
      );
    }).join("");

    const presetChips = Object.values(DATA.LINT_PRESETS)
      .map((p) => `<button type="button" class="chip ${p.id === state.lintPreset ? "is-active" : ""}" data-lp="${esc(p.id)}">${esc(isVi ? p.label_vi : p.label_en)}</button>`)
      .join("");

    const selectedHits = activeFindings[ruleObj.id] || [];
    const liveTag = state.lintLiveMeta
      ? `<span class="badge badge-ok">${esc(T.live_badge_prefix)} · ${esc(state.lintLiveMeta.elapsed_ms)} ms</span>`
      : `<span class="badge">${isVi ? "Phân tích AST tức thì" : "Live client X-Ray"}</span>`;

    stage.innerHTML =
      `<div class="pg-lab-head">` +
      `<div><h2>${esc(isVi ? "Phòng Lab 2: X-Ray Chống AI-Slop (OR001–OR010)" : "Lab 2: AI-Slop X-Ray (OR001–OR010)")}</h2>` +
      `<p class="muted mb-0">${esc(isVi ? "Dán hoặc sửa trực tiếp mã Rust bên dưới. 10 đèn LED phát hiện lỗi kiến trúc ngay tức thì — bấm vào từng đèn để xem hậu quả runtime." : "Edit or paste Rust code below. All 10 rule LEDs light up live — click any tile to visualize its exact production failure mode.")}</p></div>` +
      liveRunBtnHtml("pg-run-lint", "Verify with Live omni-rust lint", "Kiểm bằng omni-rust lint thật") +
      `</div>` +
      `<div class="pg-rule-grid">${ledsHtml}</div>` +
      `<div class="pg-split">` +
      `<div class="pg-card">` +
      `<div class="pg-card-head"><div class="chip-row mt-0 mb-0">${presetChips}</div>${liveTag}</div>` +
      `<div class="pg-inline-opts">` +
      `<label class="pg-check"><input type="checkbox" id="pg-lint-core"${state.lintCrate === "demo-core" ? " checked" : ""}> <code>name = "demo-core"</code></label>` +
      `<label class="pg-check"><input type="checkbox" id="pg-lint-tokio"${state.lintAddTokio ? " checked" : ""}> <code>tokio = "1"</code></label>` +
      `<span class="badge ${totalHits === 0 ? "badge-ok" : "badge-danger"}">${totalHits === 0 ? "0 FINDINGS" : `${totalHits} ${isVi ? "LỖI/CẢNH BÁO" : "FINDINGS"}`}</span>` +
      `</div>` +
      `<label for="pg-lint-editor" class="sr-only">Rust source code editor</label>` +
      `<textarea id="pg-lint-editor" class="pg-editor" spellcheck="false">${esc(state.lintCode)}</textarea>` +
      `</div>` +
      `<div class="pg-card pg-canvas-card">` +
      `<div class="pg-card-head"><strong>${esc(ruleObj.id)} · ${esc(isVi ? ruleObj.title_vi : ruleObj.title_en)}</strong><span class="badge ${selectedHits.length ? (ruleObj.sev === "ERR" ? "badge-danger" : "badge-warn") : "badge-ok"}">${selectedHits.length ? `${selectedHits.length} HIT` : "PASS"}</span></div>` +
      `<div class="diagram-scroll">${buildFailureVizSvg(ruleObj)}</div>` +
      `<p class="pg-explain"><strong>${esc(isVi ? "Hậu quả:" : "Impact:")}</strong> ${esc(isVi ? ruleObj.fail_vi : ruleObj.fail_en)}</p>` +
      `<p class="pg-explain pg-explain-ok"><strong>${esc(isVi ? "Sửa chuẩn:" : "Fix:")}</strong> ${esc(isVi ? ruleObj.fix_vi : ruleObj.fix_en)}</p>` +
      (selectedHits.length ? `<ul class="pg-hit-list">${selectedHits.map((h) => `<li>${esc(h)}</li>`).join("")}</ul>` : "") +
      `</div></div>`;

    stage.querySelectorAll("[data-rule]").forEach((b) =>
      b.addEventListener("click", () => {
        state.lintSelectedRule = b.dataset.rule;
        renderXrayLab();
      })
    );
    stage.querySelectorAll("[data-lp]").forEach((b) =>
      b.addEventListener("click", () => {
        const p = DATA.LINT_PRESETS[b.dataset.lp];
        state.lintPreset = p.id;
        state.lintCode = p.code;
        state.lintCrate = p.crateName;
        state.lintAddTokio = p.addTokio;
        state.lintLiveFindings = null;
        state.lintLiveMeta = null;
        renderXrayLab();
      })
    );
    stage.querySelector("#pg-lint-core")?.addEventListener("change", (ev) => {
      state.lintCrate = ev.currentTarget.checked ? "demo-core" : "demo-app";
      state.lintLiveFindings = null;
      renderXrayLab();
    });
    stage.querySelector("#pg-lint-tokio")?.addEventListener("change", (ev) => {
      state.lintAddTokio = ev.currentTarget.checked;
      state.lintLiveFindings = null;
      renderXrayLab();
    });
    let debounceTimer = null;
    stage.querySelector("#pg-lint-editor")?.addEventListener("input", (ev) => {
      state.lintCode = ev.currentTarget.value;
      state.lintLiveFindings = null;
      state.lintLiveMeta = null;
      clearTimeout(debounceTimer);
      debounceTimer = setTimeout(() => {
        const sel = stage.querySelector("#pg-lint-editor");
        const start = sel?.selectionStart ?? 0;
        const end = sel?.selectionEnd ?? 0;
        renderXrayLab();
        const nextEd = stage.querySelector("#pg-lint-editor");
        if (nextEd) {
          nextEd.focus();
          nextEd.setSelectionRange(start, end);
        }
      }, 220);
    });
    stage.querySelector("#pg-run-lint")?.addEventListener("click", async (ev) => {
      const btn = ev.currentTarget;
      btn.disabled = true;
      btn.textContent = T.live_btn_running;
      const res = await runLiveOp({
        op: "lint",
        code: state.lintCode,
        crate_name: state.lintCrate,
        add_tokio_dep: state.lintAddTokio,
      });
      if (res.ok && res.data && Array.isArray(res.data.findings)) {
        const map = {};
        for (const f of res.data.findings) {
          if (!map[f.rule_id]) map[f.rule_id] = [];
          map[f.rule_id].push(`${f.file}:${f.line} — ${f.message}`);
        }
        state.lintLiveFindings = map;
        state.lintLiveMeta = { elapsed_ms: res.elapsed_ms };
        const firstHit = res.data.findings[0]?.rule_id;
        if (firstHit) state.lintSelectedRule = firstHit;
      }
      renderXrayLab();
    });
  }

  // =========================================================================
  // LAB 3 — STRUCT BYTE-RULER (OR010) + ddmin COMPRESSOR
  // =========================================================================
  function typeInfo(tName) {
    const clean = tName.trim();
    const found = DATA.FIELD_TYPES.find((t) => t.name === clean);
    if (found) return found;
    if (clean === "i64" || clean === "f64" || clean === "isize") return { name: clean, size: 8, align: 8, color: "warn" };
    if (clean === "i32") return { name: clean, size: 4, align: 4, color: "accent" };
    if (clean === "i16") return { name: clean, size: 2, align: 2, color: "info" };
    if (clean === "i8") return { name: clean, size: 1, align: 1, color: "ok" };
    return { name: clean, size: 8, align: 8, color: "steel" };
  }

  function computeLayout(fields) {
    let offset = 0;
    let maxAlign = 1;
    let dataBytes = 0;
    const slots = [];
    for (const f of fields) {
      const ti = typeInfo(f.type);
      maxAlign = Math.max(maxAlign, ti.align);
      const pad = (ti.align - (offset % ti.align)) % ti.align;
      for (let i = 0; i < pad; i++) slots.push({ kind: "pad", offset: offset + i });
      offset += pad;
      slots.push({ kind: "field", name: f.name, type: ti.name, start: offset, size: ti.size, color: ti.color });
      offset += ti.size;
      dataBytes += ti.size;
    }
    const tailPad = (maxAlign - (offset % maxAlign)) % maxAlign;
    for (let i = 0; i < tailPad; i++) slots.push({ kind: "pad", offset: offset + i });
    const total = offset + tailPad;
    const padBytes = total - dataBytes;
    const sorted = [...fields].sort((a, b) => typeInfo(b.type).align - typeInfo(a.type).align);
    let optOff = 0;
    for (const f of sorted) {
      const ti = typeInfo(f.type);
      optOff += (ti.align - (optOff % ti.align)) % ti.align;
      optOff += ti.size;
    }
    const optTotal = optOff + ((maxAlign - (optOff % maxAlign)) % maxAlign);
    return {
      total,
      dataBytes,
      padBytes,
      maxAlign,
      optTotal,
      recoverable: Math.max(0, total - optTotal),
      perCacheLine: total > 0 ? Math.floor(64 / total) : 0,
      slots,
    };
  }

  function buildByteRulerSvg(layout) {
    const cellW = 11.2;
    const startX = 24;
    const maxBytes = Math.max(64, Math.ceil(layout.total / 64) * 64);
    const rows = Math.min(2, Math.ceil(maxBytes / 64));
    const h = rows === 1 ? 148 : 228;
    const colorMap = {
      ok: "var(--ok)",
      accent: "var(--accent)",
      warn: "var(--warn)",
      info: "#64748b",
      steel: "#71717a",
    };

    let body = `<defs><pattern id="pad-hatch" width="6" height="6" patternTransform="rotate(45)" patternUnits="userSpaceOnUse"><line x1="0" y1="0" x2="0" y2="6" stroke="var(--danger)" stroke-width="2"/></pattern></defs>`;
    for (let r = 0; r < rows; r++) {
      const y = 34 + r * 82;
      body += `<text x="${startX}" y="${y - 10}" font-size="10.5" font-weight="700" fill="var(--muted)" font-family="Geist Mono, monospace">L1 CACHE LINE #${r + 1} (bytes ${r * 64}..${r * 64 + 63})</text>`;
      body += `<rect x="${startX}" y="${y}" width="${64 * cellW}" height="46" rx="4" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.2"/>`;
      for (let b = 0; b <= 64; b += 8) {
        const tx = startX + b * cellW;
        body += `<line x1="${tx}" y1="${y + 46}" x2="${tx}" y2="${y + 52}" stroke="var(--border)"/><text x="${tx}" y="${y + 64}" text-anchor="middle" font-size="9" fill="var(--muted)" font-family="Geist Mono, monospace">${r * 64 + b}</text>`;
      }
    }

    for (const s of layout.slots) {
      if (s.kind === "pad") {
        if (s.offset >= 128) continue;
        const r = Math.floor(s.offset / 64);
        const col = s.offset % 64;
        body += `<rect x="${startX + col * cellW + 0.5}" y="${34 + r * 82 + 2}" width="${cellW - 1}" height="42" rx="2" fill="url(#pad-hatch)" stroke="var(--danger)" stroke-width="0.7"/>`;
      } else {
        let rem = s.size;
        let pos = s.start;
        while (rem > 0 && pos < 128) {
          const r = Math.floor(pos / 64);
          const col = pos % 64;
          const take = Math.min(rem, 64 - col);
          const rw = take * cellW - 1;
          const rx = startX + col * cellW + 0.5;
          const ry = 34 + r * 82 + 2;
          const fill = colorMap[s.color] || "var(--accent)";
          body += `<rect x="${rx}" y="${ry}" width="${rw}" height="42" rx="3" fill="${fill}" opacity="0.88"/>`;
          if (rw >= 30) {
            body += `<text x="${rx + rw / 2}" y="${ry + 20}" text-anchor="middle" font-size="10" font-weight="700" fill="#fff" font-family="Geist Mono, monospace">${esc(s.type)}</text>`;
            body += `<text x="${rx + rw / 2}" y="${ry + 34}" text-anchor="middle" font-size="9" fill="#fff" font-family="Geist Mono, monospace">${esc(s.name)}</text>`;
          }
          pos += take;
          rem -= take;
        }
      }
    }
    return `<svg viewBox="0 0 768 ${h}" width="768" height="${h}" role="img" aria-label="Struct 64-byte L1 cache line layout ruler" font-family="Geist, system-ui, sans-serif"><title>64-Byte Cache Line Layout</title>${body}</svg>`;
  }

  function ddminLinesAtIter(iter) {
    if (iter >= DATA.DDMIN.maxIterations) return DATA.DDMIN.minimal;
    const orig = DATA.DDMIN.original;
    const keep = new Set(DATA.DDMIN.keepIndices);
    const removable = [];
    for (let i = 0; i < orig.length; i++) if (!keep.has(i)) removable.push(i);
    const frac = iter / DATA.DDMIN.maxIterations;
    const dropCount = Math.floor(removable.length * frac);
    const dropped = new Set(removable.slice(0, dropCount));
    return orig.filter((_, idx) => !dropped.has(idx));
  }

  function renderLayoutLab() {
    const layout = computeLayout(state.structFields);
    const ddLines = ddminLinesAtIter(state.ddminIter);
    const ddTokens = Math.round(ddLines.join("\n").length / 4);
    const origTokens = Math.round(DATA.DDMIN.original.join("\n").length / 4);
    const pctSaved = Math.round((1 - ddTokens / origTokens) * 100);

    const presetChips = Object.values(DATA.STRUCT_PRESETS)
      .map((p) => `<button type="button" class="chip ${p.id === state.structPreset ? "is-active" : ""}" data-sp="${esc(p.id)}">${esc(isVi ? p.label_vi : p.label_en)}</button>`)
      .join("");

    const fieldsHtml = state.structFields
      .map((f, idx) => {
        const ti = typeInfo(f.type);
        return (
          `<div class="pg-field-row">` +
          `<code>${esc(f.name)}: ${esc(f.type)}</code>` +
          `<span class="muted num">${ti.size}B / align ${ti.align}</span>` +
          `<div class="pg-field-btns">` +
          `<button type="button" class="icon-btn" data-fm="${idx}:-1"${idx === 0 ? " disabled" : ""} aria-label="Move up">&#8593;</button>` +
          `<button type="button" class="icon-btn" data-fm="${idx}:1"${idx === state.structFields.length - 1 ? " disabled" : ""} aria-label="Move down">&#8595;</button>` +
          `<button type="button" class="icon-btn" data-fd="${idx}" aria-label="Remove">&times;</button>` +
          `</div></div>`
        );
      })
      .join("");

    const typeOptions = DATA.FIELD_TYPES.map((t) => `<option value="${esc(t.name)}"${t.name === state.addFieldType ? " selected" : ""}>${esc(t.name)} (${t.size}B)</option>`).join("");

    stage.innerHTML =
      `<div class="pg-lab-head">` +
      `<div><h2>${esc(isVi ? "Phòng Lab 3: Thước đo Byte Struct (OR010) & Thu gọn ddmin" : "Lab 3: Struct Byte-Ruler (OR010) & ddmin Compressor")}</h2>` +
      `<p class="muted mb-0">${esc(isVi ? "Kéo sắp xếp trường struct để thấy từng byte padding chết (gạch đỏ) trong cache line 64B, và kéo thanh ddmin thu gọn lỗi 40 dòng xuống 4 dòng." : "Reorder struct fields to watch dead padding bytes vanish inside a 64B L1 cache line, then scrub ddmin from 40 lines down to 4.")}</p></div>` +
      `</div>` +
      `<div class="pg-card">` +
      `<div class="pg-card-head"><div class="chip-row mt-0 mb-0">${presetChips}</div>` +
      `<button type="button" class="btn btn-primary" id="pg-opt-struct">${esc(isVi ? "Tối ưu tự động (Lớn → Nhỏ)" : "Auto-Optimize (Largest → Smallest)")}</button></div>` +
      `<div class="pg-kpi-row">` +
      `<div class="kpi-item"><span class="kpi-val">${layout.total} B</span><span class="kpi-label">size_of::&lt;${esc(state.structName)}&gt;()</span></div>` +
      `<div class="kpi-item"><span class="kpi-val">${layout.padBytes} B</span><span class="kpi-label">${esc(isVi ? "Padding chết" : "Wasted Padding")} (${layout.recoverable}B ${isVi ? "cứu được" : "recoverable"})</span></div>` +
      `<div class="kpi-item"><span class="kpi-val">${layout.perCacheLine}x</span><span class="kpi-label">${esc(isVi ? "struct / L1 64B" : "structs / 64B L1")}</span></div>` +
      `<div class="kpi-item"><span class="kpi-val"><span class="badge ${layout.padBytes >= 12 ? "badge-warn" : "badge-ok"}">${layout.padBytes >= 12 ? "OR010 WARN" : "PASS"}</span></span><span class="kpi-label">OR010 gate</span></div>` +
      `</div>` +
      `<div class="diagram-scroll">${buildByteRulerSvg(layout)}</div>` +
      `<div class="pg-field-editor">${fieldsHtml}</div>` +
      `<div class="pg-inline-opts">` +
      `<input type="text" class="filter-input pg-mini-input" id="pg-fn" value="${esc(state.addFieldName)}" placeholder="field_name" aria-label="Field name">` +
      `<select class="router-select pg-mini-select" id="pg-ft" aria-label="Field type">${typeOptions}</select>` +
      `<button type="button" class="btn" id="pg-add-field">${esc(isVi ? "+ Thêm trường" : "+ Add field")}</button>` +
      `</div></div>` +
      `<div class="pg-card mt-md">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "Bộ nén lỗi ddmin (G1): 40 dòng → 4 dòng" : "ddmin Diagnostic Reducer (G1): 40 Lines → 4 Lines")}</strong>` +
      `<span class="badge badge-acc">${ddLines.length} ${isVi ? "dòng" : "lines"} · ~${ddTokens} tok (-${pctSaved}%)</span></div>` +
      `<div class="pg-range-row">` +
      `<label for="pg-ddmin-range">${esc(isVi ? `Vòng lặp ${state.ddminIter} / ${DATA.DDMIN.maxIterations}` : `Iteration ${state.ddminIter} / ${DATA.DDMIN.maxIterations}`)}</label>` +
      `<input type="range" class="pg-range" id="pg-ddmin-range" min="0" max="${DATA.DDMIN.maxIterations}" value="${state.ddminIter}" aria-valuetext="${ddLines.length} lines">` +
      `</div>` +
      `<div class="code-wrap"><div class="code-head"><span>reproducer.rs (${ddLines.length} lines · E0308 preserved)</span></div><pre><code>${esc(ddLines.join("\n"))}</code></pre></div>` +
      `</div>`;

    syncRangeVars(stage.querySelector("#pg-ddmin-range"));

    stage.querySelectorAll("[data-sp]").forEach((b) =>
      b.addEventListener("click", () => {
        const p = DATA.STRUCT_PRESETS[b.dataset.sp];
        state.structPreset = p.id;
        state.structName = p.name;
        state.structFields = p.fields.map((f) => ({ ...f }));
        renderLayoutLab();
      })
    );
    stage.querySelector("#pg-opt-struct")?.addEventListener("click", () => {
      state.structFields.sort((a, b) => typeInfo(b.type).align - typeInfo(a.type).align);
      renderLayoutLab();
    });
    stage.querySelectorAll("[data-fm]").forEach((b) =>
      b.addEventListener("click", () => {
        const [idxS, dirS] = b.dataset.fm.split(":");
        const idx = Number(idxS);
        const target = idx + Number(dirS);
        if (target >= 0 && target < state.structFields.length) {
          const tmp = state.structFields[idx];
          state.structFields[idx] = state.structFields[target];
          state.structFields[target] = tmp;
          renderLayoutLab();
        }
      })
    );
    stage.querySelectorAll("[data-fd]").forEach((b) =>
      b.addEventListener("click", () => {
        const idx = Number(b.dataset.fd);
        if (state.structFields.length > 1) {
          state.structFields.splice(idx, 1);
          renderLayoutLab();
        }
      })
    );
    stage.querySelector("#pg-add-field")?.addEventListener("click", () => {
      const n = (stage.querySelector("#pg-fn")?.value || "f").trim().slice(0, 18);
      const t = stage.querySelector("#pg-ft")?.value || "u8";
      state.addFieldName = n;
      state.addFieldType = t;
      state.structFields.push({ name: n || "f", type: t });
      renderLayoutLab();
    });
    stage.querySelector("#pg-ddmin-range")?.addEventListener("input", (ev) => {
      const el = ev.currentTarget;
      state.ddminIter = Number(el.value);
      syncRangeVars(el);
      const next = ddminLinesAtIter(state.ddminIter);
      const nt = Math.round(next.join("\n").length / 4);
      const ot = Math.round(DATA.DDMIN.original.join("\n").length / 4);
      el.setAttribute("aria-valuetext", `${next.length} lines`);
      stage.querySelector(".pg-range-row label").textContent = isVi ? `Vòng lặp ${state.ddminIter} / ${DATA.DDMIN.maxIterations}` : `Iteration ${state.ddminIter} / ${DATA.DDMIN.maxIterations}`;
      stage.querySelector(".mt-md .badge-acc").textContent = `${next.length} ${isVi ? "dòng" : "lines"} · ~${nt} tok (-${Math.round((1 - nt / ot) * 100)}%)`;
      stage.querySelector(".mt-md pre code").textContent = next.join("\n");
    });
  }

  // =========================================================================
  // LAB 4 — 500-SEED DST HEATMAP + TIME-TRAVEL REPLAY
  // =========================================================================
  function buildSeedHeatmapSvg(ds) {
    const cols = 25;
    const cell = 13;
    const gap = 2;
    const cells = ds.mask.map((fail, i) => {
      const r = Math.floor(i / cols);
      const c = i % cols;
      const x = c * (cell + gap) + 4;
      const y = r * (cell + gap) + 4;
      const sel = state.dstSelectedSeed === i + 1;
      const fill = fail ? "var(--danger)" : "var(--ok)";
      return `<rect x="${x}" y="${y}" width="${cell}" height="${cell}" rx="2" fill="${fill}" opacity="${sel ? "1" : "0.78"}" stroke="${sel ? "var(--text)" : "none"}" stroke-width="${sel ? "2" : "0"}" data-seed="${i + 1}" class="pg-seed-cell"/>`;
    }).join("");
    const w = cols * (cell + gap) + 8;
    const h = 20 * (cell + gap) + 8;
    return `<svg viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="500-seed DST pass/fail matrix" class="pg-heatmap">${cells}</svg>`;
  }

  function buildDstTopologySvg(ev) {
    const isCrash = ev.kind === "crash" || ev.kind === "invariant_violation";
    const isWall = ev.wire.includes("WALL");
    const isDrop = ev.wire.includes("DROP") || ev.wire.includes("REORDERED");
    const isOk = ev.kind === "scenario_end" && !ev.detail.includes("violation=true");
    const pColor = isCrash ? "var(--danger)" : isOk ? "var(--ok)" : "var(--accent)";
    const rColor = ev.replica.includes("DIVERGED") || ev.replica.includes("seq=4!") || ev.replica.includes("seq=10") ? "var(--danger)" : ev.replica.includes("EXACT") ? "var(--ok)" : "var(--border)";

    return (
      `<svg viewBox="0 0 760 228" width="760" height="228" role="img" aria-label="Distributed WAL crash and replication topology" font-family="Geist, system-ui, sans-serif">` +
      `<title>DST Virtual Topology</title>` +
      `<text x="20" y="24" font-size="11" font-weight="700" fill="var(--accent)" font-family="Geist Mono, monospace">t = ${ev.time_ns.toLocaleString()} ns · seq=${ev.seq} · ${esc(ev.kind)}</text>` +
      // Client
      `<rect x="20" y="54" width="150" height="114" rx="10" fill="var(--surface)" stroke="var(--border)" stroke-width="1.8"/>` +
      `<text x="95" y="80" text-anchor="middle" font-size="12" font-weight="700" fill="var(--text)">CLIENT</text>` +
      `<text x="95" y="110" text-anchor="middle" font-size="11" font-weight="700" fill="${isCrash ? "var(--danger)" : isOk ? "var(--ok)" : "var(--accent)"}" font-family="Geist Mono, monospace">${esc(ev.client)}</text>` +
      `<text x="95" y="144" text-anchor="middle" font-size="10" fill="var(--muted)">SimClock</text>` +
      // Primary
      `<rect x="234" y="42" width="196" height="138" rx="10" fill="var(--surface)" stroke="${pColor}" stroke-width="2.2"/>` +
      `<text x="332" y="66" text-anchor="middle" font-size="12" font-weight="700" fill="${pColor}">PRIMARY NODE</text>` +
      `<rect x="250" y="78" width="164" height="38" rx="6" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1"/>` +
      `<text x="260" y="94" font-size="9.5" font-weight="700" fill="var(--muted)">VOLATILE RAM</text>` +
      `<text x="260" y="109" font-size="10.5" fill="var(--text)" font-family="Geist Mono, monospace">${esc(ev.primary_ram)}</text>` +
      `<rect x="250" y="124" width="164" height="42" rx="6" fill="var(--surface-alt)" stroke="${ev.primary_disk.includes("NO fsync") || ev.primary_disk.includes("LOST") ? "var(--danger)" : "var(--ok)"}" stroke-width="1.4"/>` +
      `<text x="260" y="141" font-size="9.5" font-weight="700" fill="var(--muted)">SIMFS WAL DISK</text>` +
      `<text x="260" y="157" font-size="10.5" fill="var(--text)" font-family="Geist Mono, monospace">${esc(ev.primary_disk)}</text>` +
      // Wire
      `<line x1="170" y1="111" x2="234" y2="111" stroke="var(--accent)" stroke-width="2.2"/>` +
      `<line x1="430" y1="111" x2="578" y2="111" stroke="${isWall || isDrop ? "var(--danger)" : "var(--ok)"}" stroke-width="2.4" stroke-dasharray="${isWall || isDrop ? "6 4" : "none"}"/>` +
      `<rect x="454" y="91" width="102" height="38" rx="6" fill="${isWall || isDrop ? "var(--danger)" : "var(--surface-alt)"}" stroke="${isWall || isDrop ? "var(--danger)" : "var(--border)"}" stroke-width="1.5"/>` +
      `<text x="505" y="108" text-anchor="middle" font-size="9.5" font-weight="700" fill="${isWall || isDrop ? "#fff" : "var(--muted)"}">SIMNET</text>` +
      `<text x="505" y="122" text-anchor="middle" font-size="10" font-weight="700" fill="${isWall || isDrop ? "#fff" : "var(--text)"}" font-family="Geist Mono, monospace">${esc(ev.wire)}</text>` +
      // Replica
      `<rect x="578" y="54" width="162" height="114" rx="10" fill="var(--surface)" stroke="${rColor}" stroke-width="2"/>` +
      `<text x="659" y="80" text-anchor="middle" font-size="12" font-weight="700" fill="var(--text)">REPLICA NODE</text>` +
      `<text x="659" y="112" text-anchor="middle" font-size="10.5" font-weight="700" fill="${rColor === "var(--border)" ? "var(--muted)" : rColor}" font-family="Geist Mono, monospace">${esc(ev.replica)}</text>` +
      `<text x="659" y="144" text-anchor="middle" font-size="10" fill="var(--muted)">Anti-Entropy</text>` +
      // Event bar
      `<rect x="20" y="190" width="720" height="28" rx="6" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1"/>` +
      `<text x="34" y="208" font-size="10.5" fill="var(--text)" font-family="Geist Mono, monospace">${esc(ev.detail.slice(0, 96))}</text>` +
      `</svg>`
    );
  }

  function renderDstLab() {
    const ds = DATA.DST[state.dstMode];
    const maxIdx = ds.events.length - 1;
    state.dstStep = Math.max(0, Math.min(maxIdx, state.dstStep));
    const ev = ds.events[state.dstStep];
    const selFail = ds.mask[state.dstSelectedSeed - 1];

    const modeChips = Object.values(DATA.DST)
      .map((m) => `<button type="button" class="chip ${m.id === state.dstMode ? "is-active" : ""}" data-dm="${esc(m.id)}">${esc(isVi ? m.label_vi : m.label_en)}</button>`)
      .join("");

    stage.innerHTML =
      `<div class="pg-lab-head">` +
      `<div><h2>${esc(isVi ? "Phòng Lab 4: Ma trận DST 500 Seed & Tua ngược Sự cố" : "Lab 4: 500-Seed DST Heatmap & Time-Travel Replay")}</h2>` +
      `<p class="muted mb-0">${esc(isVi ? "Tua từng nanosecond trong vết lỗi thật của omni-rust dst (ChaCha8Rng, SimNet, SimFs). Bật chế độ Replay để chứng minh trùng khớp BLAKE3 bit-exact." : "Scrub nanosecond by nanosecond through a real omni-rust dst crash trace. Replay seed #1 to verify bit-exact BLAKE3 determinism.")}</p></div>` +
      liveRunBtnHtml("pg-run-dst", "Run Live 500-Seed DST", "Chạy DST 500 seed thật") +
      `</div>` +
      `<div class="chip-row">${modeChips}</div>` +
      `<div class="pg-split pg-split-dst">` +
      `<div class="pg-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "500 Seed Độc lập (25x20)" : "500 Blind Seeds (25x20)")}</strong><span class="badge ${ds.failures > 0 ? "badge-danger" : "badge-ok"}">${ds.failures} / ${ds.seeds} FAIL</span></div>` +
      `<div class="diagram-scroll">${buildSeedHeatmapSvg(ds)}</div>` +
      `<p class="pg-explain">Seed #${state.dstSelectedSeed}: <strong class="${selFail ? "txt-danger" : "txt-ok"}">${selFail ? "FAIL" : "PASS"}</strong> · <code>BLAKE3 ${esc(ds.hash.slice(0, 16))}...</code></p>` +
      `<div class="chip-row mb-0">` +
      `<button type="button" class="btn" id="pg-dst-replay">${esc(isVi ? "Replay Seed #1 (BLAKE3)" : "Replay Seed #1 (BLAKE3)")}</button>` +
      (state.dstReplayMatch ? `<span class="badge badge-ok">Run 1 == Run 2 EXACT</span>` : "") +
      `</div>` +
      (state.dstLiveNote ? `<p class="pg-explain mt-sm">${esc(state.dstLiveNote)}</p>` : "") +
      `</div>` +
      `<div class="pg-card pg-canvas-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "Tua ngược Topology (Seed #1)" : "Time-Travel Topology (Seed #1)")}</strong>` +
      `<div class="primer-step-nav">` +
      `<button type="button" class="btn" id="pg-dst-prev"${state.dstStep === 0 ? " disabled" : ""}>${esc(isVi ? "Trước" : "Prev")}</button>` +
      `<button type="button" class="btn btn-primary" id="pg-dst-play">${state.dstPlaying ? (isVi ? "Dừng" : "Pause") : (isVi ? "Phát" : "Play")}</button>` +
      `<button type="button" class="btn" id="pg-dst-next"${state.dstStep === maxIdx ? " disabled" : ""}>${esc(isVi ? "Tiếp" : "Next")}</button>` +
      `</div></div>` +
      `<div class="diagram-scroll">${buildDstTopologySvg(ev)}</div>` +
      `<div class="pg-range-row">` +
      `<label for="pg-dst-range">${state.dstStep + 1} / ${ds.events.length}</label>` +
      `<input type="range" class="pg-range" id="pg-dst-range" min="0" max="${maxIdx}" value="${state.dstStep}" aria-valuetext="event ${ev.seq} ${ev.kind}">` +
      `</div>` +
      `<p class="pg-explain mb-0">${esc(isVi ? ds.reason_vi : ds.reason_en)}</p>` +
      `</div></div>`;

    syncRangeVars(stage.querySelector("#pg-dst-range"));

    stage.querySelectorAll("[data-dm]").forEach((b) =>
      b.addEventListener("click", () => {
        stopActiveTimers();
        state.dstMode = b.dataset.dm;
        state.dstStep = 0;
        state.dstReplayMatch = null;
        renderDstLab();
      })
    );
    stage.querySelectorAll("[data-seed]").forEach((r) =>
      r.addEventListener("click", () => {
        state.dstSelectedSeed = Number(r.getAttribute("data-seed"));
        renderDstLab();
      })
    );
    stage.querySelector("#pg-dst-prev")?.addEventListener("click", () => {
      stopActiveTimers();
      state.dstStep = Math.max(0, state.dstStep - 1);
      renderDstLab();
    });
    stage.querySelector("#pg-dst-next")?.addEventListener("click", () => {
      stopActiveTimers();
      state.dstStep = Math.min(maxIdx, state.dstStep + 1);
      renderDstLab();
    });
    stage.querySelector("#pg-dst-range")?.addEventListener("input", (ev) => {
      stopActiveTimers();
      state.dstStep = Number(ev.currentTarget.value);
      syncRangeVars(ev.currentTarget);
      renderDstLab();
    });
    stage.querySelector("#pg-dst-play")?.addEventListener("click", () => {
      if (state.dstPlaying) {
        stopActiveTimers();
        renderDstLab();
        return;
      }
      if (state.dstStep >= maxIdx) state.dstStep = 0;
      state.dstPlaying = true;
      renderDstLab();
      state.dstTimer = setInterval(() => {
        if (state.dstStep >= maxIdx) {
          stopActiveTimers();
          renderDstLab();
          return;
        }
        state.dstStep++;
        renderDstLab();
      }, prefersReduced() ? 250 : 750);
    });
    stage.querySelector("#pg-dst-replay")?.addEventListener("click", () => {
      state.dstReplayMatch = true;
      state.dstStep = Math.min(maxIdx, state.dstMode === "skip_fsync" ? 12 : state.dstMode === "unordered_net" ? 13 : maxIdx);
      renderDstLab();
    });
    stage.querySelector("#pg-run-dst")?.addEventListener("click", async (ev) => {
      const btn = ev.currentTarget;
      btn.disabled = true;
      btn.textContent = T.live_btn_running;
      const res = await runLiveOp({ op: "dst", mode: state.dstMode, seeds: 500 });
      if (res.ok && res.data) {
        state.dstLiveNote = `${T.live_badge_prefix} (${res.elapsed_ms} ms): ${res.data.failures}/${res.data.seeds_run} failures · BLAKE3 ${res.data.trace_hash}`;
      } else {
        state.dstLiveNote = res.error || "failed";
      }
      renderDstLab();
    });
  }

  // =========================================================================
  // LAB 5 — SILICON TWIN (llvm-mca + 83.01x SoA vs AoS RACE)
  // =========================================================================
  function buildMcaSvg(targets) {
    const metrics = [
      { key: "ipc", label: "IPC", max: 3.0, fmt: (v) => v.toFixed(2) },
      { key: "simd_ratio", label: "SIMD Ratio", max: 1.0, fmt: (v) => `${Math.round(v * 100)}%` },
      { key: "block_rthroughput", label: "Block RThroughput", max: 4.0, fmt: (v) => v.toFixed(2) },
      { key: "uops", label: "Total uOps", max: 2200, fmt: (v) => String(Math.round(v)) },
    ];
    const t0 = targets[0];
    const t1 = targets[1] || targets[0];
    let rows = `<text x="20" y="24" font-size="11" font-weight="700" fill="var(--muted)" letter-spacing="0.05em">LLVM-MCA SYMBOL: ${esc(DATA.SILICON.symbol)}</text>` +
      `<rect x="468" y="12" width="12" height="12" rx="3" fill="var(--accent)"/><text x="486" y="22" font-size="11" fill="var(--text)">${esc(t0.label)}</text>` +
      `<rect x="610" y="12" width="12" height="12" rx="3" fill="var(--ok)"/><text x="628" y="22" font-size="11" fill="var(--text)">${esc(t1.label)}</text>`;

    metrics.forEach((m, i) => {
      const y = 44 + i * 42;
      const v0 = t0[m.key] ?? 0;
      const v1 = t1[m.key] ?? 0;
      const w0 = Math.min(490, Math.max(8, Math.round((v0 / m.max) * 490)));
      const w1 = Math.min(490, Math.max(8, Math.round((v1 / m.max) * 490)));
      rows += `<text x="20" y="${y + 18}" font-size="11.5" font-weight="600" fill="var(--text)">${esc(m.label)}</text>` +
        `<rect x="172" y="${y}" width="490" height="13" rx="4" fill="var(--surface-alt)"/>` +
        `<rect x="172" y="${y}" width="${w0}" height="13" rx="4" fill="var(--accent)"/>` +
        `<text x="${180 + w0}" y="${y + 11}" font-size="10.5" font-weight="700" fill="var(--accent)" font-family="Geist Mono, monospace">${esc(m.fmt(v0))}</text>` +
        `<rect x="172" y="${y + 17}" width="490" height="13" rx="4" fill="var(--surface-alt)"/>` +
        `<rect x="172" y="${y + 17}" width="${w1}" height="13" rx="4" fill="var(--ok)"/>` +
        `<text x="${180 + w1}" y="${y + 28}" font-size="10.5" font-weight="700" fill="var(--ok)" font-family="Geist Mono, monospace">${esc(m.fmt(v1))}</text>`;
    });
    return `<svg viewBox="0 0 760 218" width="760" height="218" role="img" aria-label="Dual-architecture llvm-mca pipeline comparison" font-family="Geist, system-ui, sans-serif"><title>Multi-Arch llvm-mca</title>${rows}</svg>`;
  }

  function buildRaceSvg(spike, pct) {
    // Lane B finishes in 1/speedup of Lane A's race time
    const progB = Math.min(100, pct * 12);
    const progA = Math.min(100, pct);
    const xB = Math.round((progB / 100) * 480);
    const xA = Math.round((progA / 100) * 480);
    const allocTicker = Math.round((progA / 100) * spike.a.allocs);
    const misses = [0, 1, 2, 3, 4, 5, 6].map((i) => {
      const mx = 196 + i * 64;
      if (mx > 188 + xA) return "";
      return `<rect x="${mx}" y="124" width="12" height="24" rx="2" fill="var(--danger)"/>`;
    }).join("");

    return (
      `<svg viewBox="0 0 760 218" width="760" height="218" role="img" aria-label="Zero-alloc SoA vs AoS Vec cache race" font-family="Geist, system-ui, sans-serif">` +
      `<title>SoA vs AoS Race</title>` +
      // Lane B (SoA winner)
      `<text x="20" y="54" font-size="11.5" font-weight="700" fill="var(--ok)" font-family="Geist Mono, monospace">zero_alloc_soa_static</text>` +
      `<text x="20" y="70" font-size="10" fill="var(--muted)">0 allocs · ${spike.b.typeSize}B/elem</text>` +
      `<rect x="184" y="38" width="480" height="40" rx="6" fill="var(--surface-alt)" stroke="var(--border)"/>` +
      `<rect x="184" y="42" width="${xB}" height="32" rx="5" fill="var(--ok)"/>` +
      `<text x="676" y="58" font-size="12" font-weight="700" fill="var(--ok)" font-family="Geist Mono, monospace">${spike.b.p50} ns</text>` +
      `<text x="676" y="73" font-size="10" font-weight="700" fill="var(--ok)">${spike.speedup.toFixed(2)}x FASTER</text>` +
      // Lane A (AoS loser)
      `<text x="20" y="132" font-size="11.5" font-weight="700" fill="var(--danger)" font-family="Geist Mono, monospace">alloc_aos_vec</text>` +
      `<text x="20" y="148" font-size="10" fill="var(--muted)">${allocTicker.toLocaleString()} allocs · ${spike.a.typeSize}B</text>` +
      `<rect x="184" y="116" width="480" height="40" rx="6" fill="var(--surface-alt)" stroke="var(--border)"/>` +
      `<rect x="184" y="120" width="${xA}" height="32" rx="5" fill="var(--accent)" opacity="0.72"/>` +
      misses +
      `<text x="676" y="136" font-size="12" font-weight="700" fill="var(--danger)" font-family="Geist Mono, monospace">${spike.a.p50.toLocaleString()} ns</text>` +
      `<text x="676" y="151" font-size="10" fill="var(--muted)">p99 ${spike.a.p99.toLocaleString()} ns</text>` +
      `<text x="20" y="188" font-size="10.5" fill="var(--muted)">${isVi ? "Vạch đỏ = cache miss / cấp phát heap rải rác trong alloc_aos_vec · Dải xanh liền mạch = quét SIMD 64B L1" : "Red notches = scattered heap allocs / L1 misses · Solid emerald bar = contiguous 64B L1 SIMD sweep"}</text>` +
      `</svg>`
    );
  }

  function renderSiliconLab() {
    const spike = DATA.SILICON.spikes[state.siliconSpikeKey];
    const spikeChips = Object.entries(DATA.SILICON.spikes)
      .map(([k, sp]) => `<button type="button" class="chip ${k === state.siliconSpikeKey ? "is-active" : ""}" data-sk="${esc(k)}">${esc(isVi ? sp.label_vi : sp.label_en)}</button>`)
      .join("");

    stage.innerHTML =
      `<div class="pg-lab-head">` +
      `<div><h2>${esc(isVi ? "Phòng Lab 5: Silicon Twin llvm-mca & Đua 83.01x" : "Lab 5: Silicon Twin llvm-mca & 83.01x Race")}</h2>` +
      `<p class="muted mb-0">${esc(isVi ? "So sánh pipeline vi kiến trúc x86_64 skylake vs aarch64 apple-m3 và thấy trực quan cách loại bỏ 66.048 lần cấp phát heap." : "Compare real x86_64 skylake vs aarch64 apple-m3 pipelines and watch eliminating 66,048 heap allocations deliver an 83.01x p50 speedup.")}</p></div>` +
      `<div class="primer-step-nav">` +
      liveRunBtnHtml("pg-run-mca", "Run Live llvm-mca", "Chạy llvm-mca thật") +
      liveRunBtnHtml("pg-run-spike", "Run Live Hardware Spike", "Chạy đo Spike thật") +
      `</div></div>` +
      `<div class="pg-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "Đối sánh Đa Kiến trúc (LLVM 23.1.8 llvm-mca)" : "Dual-Arch Pipeline Comparator (LLVM 23.1.8 llvm-mca)")}</strong>` +
      `<span class="badge">axpy_f32_8</span></div>` +
      `<div class="diagram-scroll">${buildMcaSvg(state.siliconTargets)}</div>` +
      (state.siliconLiveNote ? `<p class="pg-explain mb-0">${esc(state.siliconLiveNote)}</p>` : "") +
      `</div>` +
      `<div class="pg-card mt-md">` +
      `<div class="pg-card-head"><div class="chip-row mt-0 mb-0">${spikeChips}</div>` +
      `<button type="button" class="btn btn-primary" id="pg-start-race">${esc(isVi ? "Chạy Đua Micro-Spike" : "Run Micro-Spike Race")}</button></div>` +
      `<div class="diagram-scroll" id="pg-race-wrap">${buildRaceSvg(spike, state.siliconRacePct)}</div>` +
      `</div>`;

    stage.querySelectorAll("[data-sk]").forEach((b) =>
      b.addEventListener("click", () => {
        stopActiveTimers();
        state.siliconSpikeKey = b.dataset.sk;
        state.siliconRacePct = 100;
        renderSiliconLab();
      })
    );
    stage.querySelector("#pg-start-race")?.addEventListener("click", () => {
      stopActiveTimers();
      if (prefersReduced()) {
        state.siliconRacePct = 100;
        renderSiliconLab();
        return;
      }
      state.siliconRacing = true;
      const start = performance.now();
      const dur = 1800;
      const tick = (now) => {
        const pct = Math.min(100, ((now - start) / dur) * 100);
        state.siliconRacePct = pct;
        const wrap = stage.querySelector("#pg-race-wrap");
        if (wrap) wrap.innerHTML = buildRaceSvg(spike, pct);
        if (pct < 100 && state.tab === "silicon") state.siliconRaf = requestAnimationFrame(tick);
        else state.siliconRacing = false;
      };
      state.siliconRaf = requestAnimationFrame(tick);
    });
    stage.querySelector("#pg-run-mca")?.addEventListener("click", async (ev) => {
      ev.currentTarget.disabled = true;
      ev.currentTarget.textContent = T.live_btn_running;
      const res = await runLiveOp({ op: "silicon_inspect" });
      if (res.ok && res.data && Array.isArray(res.data.target_reports)) {
        state.siliconTargets = res.data.target_reports.map((t) => ({
          id: t.mcpu,
          label: `${t.target_triple.split("-")[0]} ${t.mcpu}`,
          ipc: t.ipc,
          simd_ratio: t.simd_instruction_ratio,
          block_rthroughput: t.block_rthroughput,
          uops: t.total_uops,
        }));
        state.siliconLiveNote = `${T.live_badge_prefix} · llvm-mca live (${res.elapsed_ms} ms)`;
      }
      renderSiliconLab();
    });
    stage.querySelector("#pg-run-spike")?.addEventListener("click", async (ev) => {
      ev.currentTarget.disabled = true;
      ev.currentTarget.textContent = T.live_btn_running;
      const res = await runLiveOp({ op: "silicon_spike" });
      if (res.ok && res.data && res.data.variant_a && res.data.variant_b) {
        DATA.SILICON.spikes.live_50 = {
          label_en: `Live Host Run (${res.data.speedup_ratio.toFixed(2)}x)`,
          label_vi: `Đo trực tiếp trên máy (${res.data.speedup_ratio.toFixed(2)}x)`,
          speedup: res.data.speedup_ratio,
          a: { name: res.data.variant_a.name, allocs: res.data.variant_a.alloc_count, bytes: res.data.variant_a.alloc_bytes, typeSize: res.data.variant_a.type_size_bytes, p50: res.data.variant_a.p50_ns, p95: res.data.variant_a.p95_ns, p99: res.data.variant_a.p99_ns },
          b: { name: res.data.variant_b.name, allocs: res.data.variant_b.alloc_count, bytes: res.data.variant_b.alloc_bytes, typeSize: res.data.variant_b.type_size_bytes, p50: res.data.variant_b.p50_ns, p95: res.data.variant_b.p95_ns, p99: res.data.variant_b.p99_ns },
        };
        state.siliconSpikeKey = "live_50";
        state.siliconRacePct = 100;
        state.siliconLiveNote = `${T.live_badge_prefix} · silicon spike (${res.elapsed_ms} ms): ${res.data.rationale}`;
      }
      renderSiliconLab();
    });
  }

  // =========================================================================
  // LAB 6 — TRUST, PORT ORACLE & CEDAR POLICY ARENA
  // =========================================================================
  const CANONICAL_VC_STR = JSON.stringify(DATA.TRUST.receipt, null, 2);

  function firstDiffPos(a, b) {
    const n = Math.min(a.length, b.length);
    for (let i = 0; i < n; i++) if (a[i] !== b[i]) return i;
    return a.length === b.length ? -1 : n;
  }

  function buildSealSvg(valid, diffPos, liveExit) {
    const color = valid ? "var(--ok)" : "var(--danger)";
    const heading = valid ? "VERIFIED · exit 0" : `TAMPERED · exit ${liveExit ?? 3}`;
    const line1 = valid
      ? "BLAKE3 + Ed25519 JCS proof intact"
      : `Offset #${diffPos} altered`;
    const line2 = valid
      ? "Offline cryptographic seal valid"
      : "BLAKE3 / Ed25519 -> FAIL CLOSED";
    return (
      `<svg viewBox="0 0 440 136" width="440" height="136" role="img" aria-label="Cryptographic verification seal" font-family="Geist, system-ui, sans-serif">` +
      `<title>W3C VC Seal</title>` +
      `<rect x="12" y="12" width="416" height="112" rx="12" fill="var(--surface-alt)" stroke="${color}" stroke-width="2.4" stroke-dasharray="${valid ? "none" : "8 4"}"/>` +
      `<polygon points="60,38 86,49 86,77 60,94 34,77 34,49" fill="none" stroke="${color}" stroke-width="2.5"/>` +
      (valid
        ? `<polyline points="48,66 57,75 73,56" fill="none" stroke="${color}" stroke-width="3" stroke-linecap="round"/>`
        : `<line x1="49" y1="55" x2="71" y2="77" stroke="${color}" stroke-width="3"/><line x1="71" y1="55" x2="49" y2="77" stroke="${color}" stroke-width="3"/>`) +
      `<text x="110" y="56" font-size="16" font-weight="800" fill="${color}" font-family="Geist Mono, monospace">${esc(heading)}</text>` +
      `<text x="110" y="78" font-size="11" fill="var(--muted)">${esc(line1)}</text>` +
      `<text x="110" y="96" font-size="11" fill="var(--muted)">${esc(line2)}</text>` +
      `</svg>`
    );
  }

  function buildPortOracleSvg(isMutant) {
    const boxes = DATA.TRUST.portCases.map((c, i) => {
      const ok = isMutant ? c.mutantOk : true;
      const x = 18 + i * 51;
      return `<rect x="${x}" y="40" width="44" height="48" rx="6" fill="${ok ? "var(--ok)" : "var(--danger)"}" opacity="0.9"/>` +
        `<text x="${x + 22}" y="68" text-anchor="middle" font-size="11" font-weight="700" fill="#fff" font-family="Geist Mono, monospace">#${i}</text>` +
        `<text x="${x + 22}" y="106" text-anchor="middle" font-size="9.5" fill="${ok ? "var(--muted)" : "var(--danger)"}" font-family="Geist Mono, monospace">${ok ? "OK" : "DIFF"}</text>`;
    }).join("");
    return `<svg viewBox="0 0 440 124" width="440" height="124" role="img" aria-label="8-branch differential parity oracle matrix" font-family="Geist, system-ui, sans-serif"><title>Differential Oracle</title>` +
      `<text x="18" y="24" font-size="11.5" font-weight="700" fill="${isMutant ? "var(--danger)" : "var(--ok)"}">${isMutant ? "AI MUTANT: 6/8 (9742 vs 9201!)" : "CLEAN PORT: 8/8 EXACT PARITY"}</text>` +
      `${boxes}</svg>`;
  }

  function buildCedarSvg(act) {
    const color = act.verdict === "PERMIT" ? "var(--ok)" : act.verdict === "DUAL APPROVAL" ? "var(--warn)" : "var(--danger)";
    return (
      `<svg viewBox="0 0 440 136" width="440" height="136" role="img" aria-label="GAP Cedar policy wall decision" font-family="Geist, system-ui, sans-serif">` +
      `<title>Cedar Policy Decision</title>` +
      `<rect x="14" y="42" width="144" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/>` +
      `<text x="86" y="64" text-anchor="middle" font-size="10" font-weight="700" fill="var(--muted)">AGENT CALL</text>` +
      `<text x="86" y="82" text-anchor="middle" font-size="10.5" fill="var(--text)" font-family="Geist Mono, monospace">${esc(act.ring)}</text>` +
      `<rect x="206" y="16" width="26" height="104" rx="5" fill="${color}" opacity="0.9"/>` +
      `<line x1="158" y1="68" x2="${act.verdict === "PERMIT" ? "268" : "202"}" y2="68" stroke="${color}" stroke-width="3"/>` +
      `<rect x="268" y="34" width="158" height="68" rx="8" fill="var(--surface-alt)" stroke="${color}" stroke-width="2"/>` +
      `<text x="347" y="62" text-anchor="middle" font-size="12" font-weight="800" fill="${color}">${esc(act.verdict)}</text>` +
      `<text x="347" y="83" text-anchor="middle" font-size="10.5" fill="var(--muted)" font-family="Geist Mono, monospace">${esc(act.code)}</text>` +
      `</svg>`
    );
  }

  function renderTrustLab() {
    const diffPos = firstDiffPos(CANONICAL_VC_STR, state.receiptText);
    const isClientValid = diffPos === -1;
    const isValid = state.receiptLiveRes ? state.receiptLiveRes.exit_code === 0 : isClientValid;
    const act = DATA.TRUST.cedarActions.find((a) => a.id === state.cedarActionId) || DATA.TRUST.cedarActions[3];
    const cedarBtns = DATA.TRUST.cedarActions
      .map((a) => `<button type="button" class="step-btn ${a.id === act.id ? "is-active" : ""}" data-ca="${esc(a.id)}">${esc(a.action)}</button>`)
      .join("");

    stage.innerHTML =
      `<div class="pg-lab-head">` +
      `<div><h2>${esc(isVi ? "Phòng Lab 6: Chữ ký W3C VC, Oracle Port & Tường lửa Cedar" : "Lab 6: W3C VC Tamper Proof, Port Oracle & Cedar Wall")}</h2>` +
      `<p class="muted mb-0">${esc(isVi ? "Sửa thử 1 ký tự trong receipt thật bên dưới để thấy chữ ký Ed25519 sụp đổ ngay lập tức, so sánh Oracle C→Rust và thử gửi upstream submit để thấy khóa exit 3." : "Flip a single byte inside a real W3C VC receipt, inspect the differential C→Rust oracle, and test the hard-locked Rust Aug 2026 AI policy.")}</p></div>` +
      `</div>` +
      `<div class="pg-trust-grid">` +
      // Sub-panel A: VC Tamper Lab
      `<div class="pg-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "A. Phá thử Receipt W3C VC v2.0" : "A. 1-Byte W3C VC v2.0 Tamper Lab")}</strong>` +
      liveRunBtnHtml("pg-run-vc", "Verify Live", "Xác minh thật") + `</div>` +
      `<div class="diagram-scroll">${buildSealSvg(isValid, diffPos, state.receiptLiveRes?.exit_code)}</div>` +
      `<div class="chip-row">` +
      `<button type="button" class="chip" id="pg-vc-flip-subj">${esc(isVi ? "Sửa 1 byte Subject" : "Flip 1 Byte Subject")}</button>` +
      `<button type="button" class="chip" id="pg-vc-flip-proof">${esc(isVi ? "Sửa 1 byte Proof" : "Flip 1 Byte Proof")}</button>` +
      `<button type="button" class="chip" id="pg-vc-reset">${esc(isVi ? "Khôi phục gốc" : "Reset Valid")}</button>` +
      `</div>` +
      `<label for="pg-vc-editor" class="sr-only">W3C Verifiable Credential JSON</label>` +
      `<textarea id="pg-vc-editor" class="pg-editor pg-editor-sm" spellcheck="false">${esc(state.receiptText)}</textarea>` +
      (state.receiptLiveRes ? `<p class="pg-explain mb-0">Live exit=${state.receiptLiveRes.exit_code} (${state.receiptLiveRes.elapsed_ms} ms): <code>${esc((state.receiptLiveRes.stdout || state.receiptLiveRes.stderr || "").slice(0, 140))}</code></p>` : "") +
      `</div>` +
      // Sub-panel B: Port Oracle
      `<div class="pg-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "B. Oracle C→Rust (rust-anything 5.1.1)" : "B. Differential Port Oracle (5.1.1)")}</strong>` +
      (state.live.connected
        ? `<button type="button" class="btn pg-live-btn" id="pg-run-port"${state.portBusy ? " disabled" : ""}><span class="pg-dot is-live" aria-hidden="true"></span>${esc(state.portBusy ? T.live_btn_running : (isVi ? "Quét Branch thật" : "Run Live Branch Oracle"))}</button>`
        : "") + `</div>` +
      `<div class="diagram-scroll">${buildPortOracleSvg(state.portMode === "mutant")}</div>` +
      `<div class="chip-row">` +
      `<button type="button" class="chip ${state.portMode === "clean" ? "is-active" : ""}" data-pm="clean">${esc(isVi ? "Port sạch (8/8)" : "Clean Port (8/8)")}</button>` +
      `<button type="button" class="chip ${state.portMode === "mutant" ? "is-active" : ""}" data-pm="mutant">${esc(isVi ? "Mutant AI (6/8)" : "AI Mutant (6/8)")}</button>` +
      `</div>` +
      `<p class="pg-explain mb-0">${esc(state.portMode === "mutant" ? (isVi ? "Case #0 & #4 lệch total_cents: bản gốc 9201 vs bản AI 9742 — bị oracle chặn đứng!" : "Cases #0 & #4 diverged on total_cents: ref 9201 vs AI mutant 9742 — caught by oracle!") : (isVi ? "Toàn bộ 8/8 nhánh khớp từng byte; 4/4 bug cài sẵn trong selftest đều bị bắt." : "All 8/8 branches match identically; 4/4 planted selftest bugs caught."))}</p>` +
      (state.portSelftestNote ? `<p class="pg-explain mt-sm mb-0">${esc(state.portSelftestNote)}</p>` : "") +
      `</div>` +
      // Sub-panel C: Cedar Wall & MCP Gauge
      `<div class="pg-card">` +
      `<div class="pg-card-head"><strong>${esc(isVi ? "C. Tường lửa Cedar GAP v2.2.0 & MCP" : "C. GAP v2.2.0 Cedar Wall & MCP")}</strong>` +
      liveRunBtnHtml("pg-run-submit", "Test submit lock", "Thử submit thật") + `</div>` +
      `<div class="diagram-scroll">${buildCedarSvg(act)}</div>` +
      `<div class="chip-row">${cedarBtns}</div>` +
      `<p class="pg-explain">${esc(isVi ? act.note_vi : act.note_en)}</p>` +
      `<div class="pg-token-bar">` +
      `<div class="pg-tb-row"><span>Omni-Rust MCP (6 tools)</span><strong>~600 tok</strong></div>` +
      `<div class="pg-tb-track"><div class="pg-tb-fill is-ok" style="inline-size:3.5%"></div></div>` +
      `<div class="pg-tb-row"><span>Typical Bloated MCP (60 tools)</span><strong>~18,000 tok</strong></div>` +
      `<div class="pg-tb-track"><div class="pg-tb-fill is-warn" style="inline-size:100%"></div></div>` +
      `</div>` +
      (state.cedarLiveRes ? `<p class="pg-explain mt-sm mb-0">Live exit=${state.cedarLiveRes.exit_code} (${state.cedarLiveRes.elapsed_ms} ms): <code>${esc((state.cedarLiveRes.stdout || "").slice(0, 140))}</code></p>` : "") +
      `</div></div>`;

    stage.querySelector("#pg-vc-flip-subj")?.addEventListener("click", () => {
      state.receiptText = CANONICAL_VC_STR.replace('"passed": 3', '"passed": 4');
      state.receiptLiveRes = null;
      renderTrustLab();
    });
    stage.querySelector("#pg-vc-flip-proof")?.addEventListener("click", () => {
      state.receiptText = CANONICAL_VC_STR.replace('"7bffe896', '"8bffe896');
      state.receiptLiveRes = null;
      renderTrustLab();
    });
    stage.querySelector("#pg-vc-reset")?.addEventListener("click", () => {
      state.receiptText = CANONICAL_VC_STR;
      state.receiptLiveRes = null;
      renderTrustLab();
    });
    stage.querySelector("#pg-vc-editor")?.addEventListener("input", (ev) => {
      state.receiptText = ev.currentTarget.value;
      state.receiptLiveRes = null;
      const d = firstDiffPos(CANONICAL_VC_STR, state.receiptText);
      const wrap = stage.querySelector(".pg-trust-grid .pg-card .diagram-scroll");
      if (wrap) wrap.innerHTML = buildSealSvg(d === -1, d, null);
    });
    stage.querySelector("#pg-run-vc")?.addEventListener("click", async (ev) => {
      ev.currentTarget.disabled = true;
      ev.currentTarget.textContent = T.live_btn_running;
      const res = await runLiveOp({ op: "receipt_verify", receipt_json: state.receiptText });
      state.receiptLiveRes = res;
      renderTrustLab();
    });
    stage.querySelectorAll("[data-pm]").forEach((b) =>
      b.addEventListener("click", () => {
        state.portMode = b.dataset.pm;
        renderTrustLab();
      })
    );
    stage.querySelector("#pg-run-port")?.addEventListener("click", async () => {
      if (state.portBusy) return;
      state.portBusy = true;
      renderTrustLab();
      const res = await runLiveOp({ op: "port_branches" });
      state.portBusy = false;
      if (res.ok && res.data && Array.isArray(res.data.branches)) {
        const branches = res.data.branches;
        const boundaries = branches.reduce((acc, b) => acc + (Array.isArray(b.boundary_suggestions) ? b.boundary_suggestions.length : 0), 0);
        state.portSelftestNote = isVi
          ? `${T.live_badge_prefix} (${res.elapsed_ms} ms): trích xuất ${branches.length} nhánh luồng điều khiển Python + ${boundaries} vector biên từ web/serve.py`
          : `${T.live_badge_prefix} (${res.elapsed_ms} ms): ${branches.length} static Python control-flow branches + ${boundaries} boundary vectors extracted from web/serve.py`;
      } else {
        state.portSelftestNote = `${isVi ? "Lỗi live" : "Live error"}: ${res.error || `exit=${res.exit_code ?? "?"}`}`;
      }
      renderTrustLab();
    });
    stage.querySelectorAll("[data-ca]").forEach((b) =>
      b.addEventListener("click", () => {
        state.cedarActionId = b.dataset.ca;
        renderTrustLab();
      })
    );
    stage.querySelector("#pg-run-submit")?.addEventListener("click", async (ev) => {
      ev.currentTarget.disabled = true;
      ev.currentTarget.textContent = T.live_btn_running;
      const res = await runLiveOp({ op: "upstream_submit_test" });
      state.cedarActionId = "submit";
      state.cedarLiveRes = res;
      renderTrustLab();
    });
  }

  // =========================================================================
  // Init & Hash Routing
  // =========================================================================
  const initHash = window.location.hash.replace(/^#/, "");
  if (T.tabs.some((t) => t.id === initHash)) state.tab = initHash;
  renderEngineBar();
  renderTablist(false);
  renderActiveTab();
  window.addEventListener("hashchange", () => {
    const h = window.location.hash.replace(/^#/, "");
    if (T.tabs.some((t) => t.id === h)) setTab(h, false, false);
  });
  probeLocalEngine();
})();

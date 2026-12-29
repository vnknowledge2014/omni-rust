/* Omni-Rust Interactive Visual Primers (4 SVG + Wire Inspector simulations) */
(() => {
  "use strict";
  const root = document.getElementById("primer-stage-root");
  if (!root) return;
  const lang = document.documentElement.lang === "vi" ? "vi" : "en";
  const esc = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

  const primers = [
    {
      id: "borrow",
      title_en: "1. CAL Borrow Repair",
      title_vi: "1. Sửa Borrow qua CAL",
      nodes: [
        { id: "diag", label: "rustc E0502", sub: "JSON diagnostic", payload: '{\n  "code": "E0502",\n  "message": "cannot borrow `buf` as mutable because it is also borrowed as immutable"\n}' },
        { id: "graph", label: "BorrowLoanGraph", sub: "12/12 parsed", payload: '{\n  "primary_binding": "buf",\n  "loans": ["SharedBorrow(first)", "MutBorrow(buf.push)"],\n  "active_ring": "Ring1StableSurface"\n}' },
        { id: "rank", label: "Structural Rank", sub: "Cost 10 vs 95", payload: '{\n  "rank_1": { "strategy": "ScopeNarrowing", "idiom_cost": 10, "idiom_penalty": false },\n  "rank_6": { "strategy": "CloneFallback", "idiom_cost": 95, "idiom_penalty": true }\n}' },
        { id: "spec", label: "Speculate Overlay", sub: "Winner verified", payload: '{\n  "winner_id": "structural_patch",\n  "original_workspace_unmodified": true,\n  "error_count": 0,\n  "clone_penalty": false\n}' },
      ],
    },
    {
      id: "dst",
      title_en: "2. 500-Seed DST Replay",
      title_vi: "2. Tái lập DST 500 Seed",
      nodes: [
        { id: "seed", label: "Seed u64 = 1", sub: "ChaCha8Rng", payload: '{\n  "seed": 1,\n  "fault_flags": { "bug_skip_fsync_before_ack": true },\n  "harness_blind_to_flags": true\n}' },
        { id: "crash", label: "SimFs Crash", sub: "Power loss", payload: '{\n  "event": "power_loss_crash",\n  "error": "lost acknowledged write seq=1 key=delta after primary crash"\n}' },
        { id: "replay", label: "Bit-Exact Replay", sub: "Run 1 == Run 2", payload: '{\n  "buggy_failures": "477 / 500",\n  "trace_blake3": "1cfd5b25e2070007917c7b35c2681c0f86c6f39b767de8d4c7cbd7433e303de0",\n  "replay_bit_exact_match": true\n}' },
        { id: "fixed", label: "Fixed WAL", sub: "0 / 500 fails", payload: '{\n  "fixed_failures": "0 / 500",\n  "suite_blake3": "dbb5f0159823192f3afbb0f4490ee890da567ebdb0c1fe2a174ea3e8f40fed71"\n}' },
      ],
    },
    {
      id: "silicon",
      title_en: "3. Multi-Arch llvm-mca",
      title_vi: "3. llvm-mca Đa kiến trúc",
      nodes: [
        { id: "x86", label: "x86_64 skylake", sub: "IPC 2.17", payload: '{\n  "symbol": "axpy_f32_8",\n  "instructions": 900,\n  "total_uops": 2000.0,\n  "block_rthroughput": 3.3333,\n  "simd_ratio": 0.4444\n}' },
        { id: "arm", label: "aarch64 apple-m3", sub: "IPC 1.31", payload: '{\n  "symbol": "axpy_f32_8",\n  "instructions": 800,\n  "total_uops": 1100.0,\n  "block_rthroughput": 2.0,\n  "simd_ratio": 0.875\n}' },
        { id: "aos", label: "alloc_aos_vec", sub: "66,048 allocs", payload: '{\n  "alloc_count": 66048,\n  "alloc_bytes": 3670016,\n  "type_size_bytes": 48,\n  "p50_ns": 18263\n}' },
        { id: "soa", label: "zero_alloc_soa", sub: "83.01x faster", payload: '{\n  "alloc_count": 0,\n  "alloc_bytes": 0,\n  "type_size_bytes": 9,\n  "p50_ns": 220,\n  "winner": "zero_alloc_soa_static"\n}' },
      ],
    },
    {
      id: "receipt",
      title_en: "4. W3C VC v2.0 Receipt",
      title_vi: "4. Receipt W3C VC v2.0",
      nodes: [
        { id: "l0", label: "L0-L3 Audit", sub: "Truthful skips", payload: '{\n  "passed": 7,\n  "failed": 0,\n  "skipped_tool_missing": 4,\n  "or001_or010": "0 errors, 0 warns"\n}' },
        { id: "sign", label: "Ed25519 + BLAKE3", sub: "OS CSPRNG", payload: '{\n  "id": "urn:omni-rust:receipt:9024799b6d8fac07",\n  "issuer": "did:key:omni-rust",\n  "blake3Digest": "80ad5b0aabf717cbc10450106441f4015f634dfa930010cb6a2a892f570ccb29"\n}' },
        { id: "ok", label: "Offline Verify", sub: "valid: true", payload: '{\n  "pem_verified": true,\n  "hex_verified": true,\n  "valid": true\n}' },
        { id: "tamper", label: "1-Byte Tamper", sub: "FAIL CLOSED", payload: '{\n  "tampered_subject": "REJECTED (BLAKE3 digest mismatch)",\n  "tampered_proof": "REJECTED (Ed25519 signature verification failed)"\n}' },
      ],
    },
  ];

  let activePrimer = 0;
  let activeNode = 0;

  function render() {
    const p = primers[activePrimer];
    const n = p.nodes[activeNode];
    const buttons = primers
      .map((item, idx) => `<button type="button" class="step-btn ${idx === activePrimer ? "is-active" : ""}" data-primer="${idx}">${esc(lang === "vi" ? item.title_vi : item.title_en)}</button>`)
      .join("");
    const svgNodes = p.nodes
      .map((nd, idx) => {
        const x = 18 + idx * 208;
        const selected = idx === activeNode ? " is-selected" : "";
        return `<g class="primer-node${selected}" data-node="${idx}" tabindex="0" role="button" aria-label="${esc(nd.label)}">` +
          `<rect x="${x}" y="28" width="184" height="84" rx="8" fill="${idx === activeNode ? "var(--accent-soft)" : "var(--surface-alt)"}" stroke="${idx === activeNode ? "var(--accent)" : "var(--border)"}" stroke-width="${idx === activeNode ? 2.5 : 1.5}"/>` +
          `<text x="${x + 92}" y="64" text-anchor="middle" fill="${idx === activeNode ? "var(--accent)" : "var(--text)"}" font-size="13" font-weight="700">${esc(nd.label)}</text>` +
          `<text x="${x + 92}" y="88" text-anchor="middle" fill="var(--muted)" font-size="11">${esc(nd.sub)}</text></g>`;
      })
      .join("");
    const arrows = [0, 1, 2]
      .map((i) => `<line x1="${202 + i * 208}" y1="70" x2="${226 + i * 208}" y2="70" stroke="var(--accent)" stroke-width="2"/>`)
      .join("");

    root.innerHTML =
      `<div class="chip-row">${buttons}</div>` +
      `<div class="diagram-scroll"><svg viewBox="0 0 848 140" width="848" height="140" role="img" aria-label="${esc(lang === "vi" ? p.title_vi : p.title_en)}" font-family="Geist, system-ui, sans-serif"><title>${esc(p.title_en)}</title>${arrows}${svgNodes}</svg></div>` +
      `<div class="code-wrap mb-0"><div class="code-head"><span>${esc(lang === "vi" ? "Inspector bằng chứng thật" : "Real Evidence Payload Inspector")} · ${esc(n.label)}</span></div><pre><code>${esc(n.payload)}</code></pre></div>`;

    root.querySelectorAll("[data-primer]").forEach((b) =>
      b.addEventListener("click", () => {
        activePrimer = Number(b.dataset.primer);
        activeNode = 0;
        render();
      })
    );
    root.querySelectorAll("[data-node]").forEach((g) => {
      const pick = () => {
        activeNode = Number(g.dataset.node);
        render();
      };
      g.addEventListener("click", pick);
      g.addEventListener("keydown", (ev) => {
        if (ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          pick();
        }
      });
    });
  }
  render();
})();

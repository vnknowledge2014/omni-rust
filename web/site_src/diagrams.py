"""Five localized (EN/VI) editorial SVG diagrams following diagram-design rules."""
from __future__ import annotations

from .render import esc, render_svg_figure


def _defs(prefix: str) -> str:
    return f"""<defs>
      <marker id="{esc(prefix)}-arr-acc" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
        <path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--accent)"/>
      </marker>
      <marker id="{esc(prefix)}-arr-ok" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
        <path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--ok)"/>
      </marker>
      <marker id="{esc(prefix)}-arr-warn" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
        <path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--warn)"/>
      </marker>
      <marker id="{esc(prefix)}-arr-muted" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
        <path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--muted)"/>
      </marker>
    </defs>"""


def svg_mental_model(lang: str) -> str:
    if lang == "vi":
        title = "Vòng lặp text hộp đen so với Hệ sinh thái Omni-Rust 4 vòng"
        desc = "So sánh tác tử đoán lỗi cargo check với kiến trúc Omni-Rust bọc rustup, CAL, DST và llvm-mca."
        l_tag, l_h = "CÁCH CŨ", "Vòng lặp Text hộp đen"
        l_a1, l_a2 = "Sửa file rồi chạy cargo check", "Đọc stderr text và đoán mò"
        l_mid = "Dễ kẹt borrow + .clone() tràn lan"
        l_b1, l_b2 = "Không kiểm chứng DST / phần cứng", "Dính PATH shadowing trên host"
        r_tag, r_h = "OMNI-RUST", "Siêu-toolchain 4 vòng cho AI Agent"
        r_a1, r_a2 = "Router 8 trục + OR001-OR010 + rustup", "CAL 3 vòng + rust-analyzer + MIR"
        r_mid = "Ưu tiên sửa cấu trúc (12/12 ca)"
        r_b1, r_b2 = "DST 500 seed + llvm-mca đa CPU", "W3C VC v2.0 + GAP v2.2 + Cedar"
    else:
        title = "Black-Box Text Loop vs Omni-Rust 4-Ring Ecosystem"
        desc = "Comparison between guessing from cargo check stderr versus structured Omni-Rust toolchain orchestration."
        l_tag, l_h = "BEFORE", "Black-Box Text Loop"
        l_a1, l_a2 = "Edit file then run cargo check", "Parse raw stderr text and guess"
        l_mid = "Borrow ping-pong and .clone() debt"
        l_b1, l_b2 = "No DST or silicon feedback loop", "Silent PATH shadowing on host"
        r_tag, r_h = "OMNI-RUST", "4-Ring Agent-Native Toolchain"
        r_a1, r_a2 = "8-Axis Router + OR001-OR010 + rustup", "CAL 3-Ring + rust-analyzer + MIR"
        r_mid = "Structural repairs first (12/12)"
        r_b1, r_b2 = "500-seed DST + multi-arch llvm-mca", "W3C VC v2.0 + GAP v2.2 + Cedar"

    inner = f"""{_defs("om")}
    <rect x="16" y="16" width="400" height="272" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/>
    <rect x="444" y="16" width="400" height="272" rx="8" fill="var(--surface-alt)" stroke="var(--accent)" stroke-width="2"/>
    <line x1="216" y1="116" x2="216" y2="176" stroke="var(--warn)" stroke-width="2" stroke-dasharray="5 4" marker-end="url(#om-arr-warn)"/>
    <line x1="644" y1="116" x2="644" y2="176" stroke="var(--ok)" stroke-width="2" marker-end="url(#om-arr-ok)"/>
    <rect x="52" y="132" width="328" height="26" rx="4" fill="var(--surface)"/>
    <text x="216" y="149" text-anchor="middle" fill="var(--warn)" font-size="11.5" font-weight="700">{esc(l_mid)}</text>
    <rect x="480" y="132" width="328" height="26" rx="4" fill="var(--surface)"/>
    <text x="644" y="149" text-anchor="middle" fill="var(--ok)" font-size="11.5" font-weight="700">{esc(r_mid)}</text>
    <rect x="32" y="28" width="96" height="22" rx="4" fill="var(--surface)" stroke="var(--warn)"/>
    <text x="80" y="43" text-anchor="middle" fill="var(--warn)" font-size="10.5" font-weight="700">{esc(l_tag)}</text>
    <text x="140" y="44" fill="var(--text)" font-size="13" font-weight="700">{esc(l_h)}</text>
    <rect x="32" y="60" width="368" height="56" rx="6" fill="var(--surface)" stroke="var(--border)"/>
    <text x="216" y="84" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">{esc(l_a1)}</text>
    <text x="216" y="103" text-anchor="middle" fill="var(--muted)" font-size="11.5">{esc(l_a2)}</text>
    <rect x="32" y="180" width="368" height="84" rx="6" fill="var(--surface)" stroke="var(--border)"/>
    <text x="216" y="216" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="600">{esc(l_b1)}</text>
    <text x="216" y="238" text-anchor="middle" fill="var(--muted)" font-size="11.5">{esc(l_b2)}</text>
    <rect x="460" y="28" width="96" height="22" rx="4" fill="var(--accent-soft)" stroke="var(--accent)"/>
    <text x="508" y="43" text-anchor="middle" fill="var(--accent)" font-size="10.5" font-weight="700">{esc(r_tag)}</text>
    <text x="568" y="44" fill="var(--accent)" font-size="13" font-weight="700">{esc(r_h)}</text>
    <rect x="460" y="60" width="368" height="56" rx="6" fill="var(--surface)" stroke="var(--accent)"/>
    <text x="644" y="84" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">{esc(r_a1)}</text>
    <text x="644" y="103" text-anchor="middle" fill="var(--muted)" font-size="11.5">{esc(r_a2)}</text>
    <rect x="460" y="180" width="368" height="84" rx="6" fill="var(--surface)" stroke="var(--ok)"/>
    <text x="644" y="216" text-anchor="middle" fill="var(--ok)" font-size="12.5" font-weight="700">{esc(r_b1)}</text>
    <text x="644" y="238" text-anchor="middle" fill="var(--muted)" font-size="11.5">{esc(r_b2)}</text>"""
    return render_svg_figure(f"mental-model-{lang}", title, desc, "0 0 860 304", 860, 304, inner, title)


def svg_four_rings(lang: str) -> str:
    if lang == "vi":
        title = "Kiến trúc 4 Vòng Đồng tâm (12 crate + vùng cách ly unsafe)"
        desc = "Phụ thuộc một chiều từ Ring 4 xuống Ring 0; omni-rust-alloc-gate tách riêng cho test."
        r4, r4s = "Ring 4 · CLI & Wire", "omni-rust-cli (3 bins) · omni-rust-protocol (NGC / MCP)"
        r3, r3s = "Ring 3 · Adapters", "omni-rust-up · compiler · silicon · verify"
        r2, r2s = "Ring 2 · Pure Engines", "omni-rust-architect · borrow · dst"
        r1, r1s = "Ring 1 · Ports", "omni-rust-ports (Clock/Fs/Process/Rng)"
        r0, r0s = "Ring 0 · Core", "omni-rust-core (Schemas, Catalog, VC)"
        q, qs = "Test Quarantine", "alloc-gate (only unsafe)"
    else:
        title = "4-Ring Concentric Architecture (12 Crates + Unsafe Quarantine)"
        desc = "One-way dependency flow from Ring 4 down to Ring 0 with omni-rust-alloc-gate isolated for testing."
        r4, r4s = "Ring 4 · CLI & Wire", "omni-rust-cli (3 bins) · omni-rust-protocol (NGC / MCP)"
        r3, r3s = "Ring 3 · Adapters", "omni-rust-up · compiler · silicon · verify"
        r2, r2s = "Ring 2 · Pure Engines", "omni-rust-architect · borrow · dst"
        r1, r1s = "Ring 1 · Ports", "omni-rust-ports (Clock/Fs/Process/Rng)"
        r0, r0s = "Ring 0 · Core", "omni-rust-core (Schemas, Catalog, VC)"
        q, qs = "Test Quarantine", "alloc-gate (only unsafe)"

    inner = f"""{_defs("fr")}
    <line x1="316" y1="68" x2="316" y2="88" stroke="var(--accent)" stroke-width="2" marker-end="url(#fr-arr-acc)"/>
    <line x1="316" y1="136" x2="316" y2="156" stroke="var(--accent)" stroke-width="2" marker-end="url(#fr-arr-acc)"/>
    <line x1="316" y1="204" x2="316" y2="224" stroke="var(--accent)" stroke-width="2" marker-end="url(#fr-arr-acc)"/>
    <line x1="316" y1="272" x2="316" y2="292" stroke="var(--accent)" stroke-width="2" marker-end="url(#fr-arr-acc)"/>
    <line x1="600" y1="112" x2="640" y2="112" stroke="var(--warn)" stroke-width="2" stroke-dasharray="5 4" marker-end="url(#fr-arr-warn)"/>

    <rect x="28" y="20" width="572" height="48" rx="8" fill="var(--surface-alt)" stroke="var(--border)"/>
    <text x="48" y="49" fill="var(--accent)" font-size="12.5" font-weight="700">{esc(r4)}</text>
    <text x="236" y="49" fill="var(--text)" font-size="11.5">{esc(r4s)}</text>

    <rect x="28" y="88" width="572" height="48" rx="8" fill="var(--surface-alt)" stroke="var(--border)"/>
    <text x="48" y="117" fill="var(--accent)" font-size="12.5" font-weight="700">{esc(r3)}</text>
    <text x="236" y="117" fill="var(--text)" font-size="11.5">{esc(r3s)}</text>

    <rect x="28" y="156" width="572" height="48" rx="8" fill="var(--surface-alt)" stroke="var(--border)"/>
    <text x="48" y="185" fill="var(--accent)" font-size="12.5" font-weight="700">{esc(r2)}</text>
    <text x="236" y="185" fill="var(--text)" font-size="11.5">{esc(r2s)}</text>

    <rect x="28" y="224" width="572" height="48" rx="8" fill="var(--surface-alt)" stroke="var(--border)"/>
    <text x="48" y="253" fill="var(--ok)" font-size="12.5" font-weight="700">{esc(r1)}</text>
    <text x="236" y="253" fill="var(--text)" font-size="11.5">{esc(r1s)}</text>

    <rect x="28" y="292" width="572" height="48" rx="8" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="1.5"/>
    <text x="48" y="321" fill="var(--accent)" font-size="12.5" font-weight="700">{esc(r0)}</text>
    <text x="236" y="321" fill="var(--text)" font-size="11.5">{esc(r0s)}</text>

    <rect x="640" y="72" width="200" height="80" rx="8" fill="var(--surface)" stroke="var(--warn)" stroke-width="1.5" stroke-dasharray="5 3"/>
    <text x="740" y="106" text-anchor="middle" fill="var(--warn)" font-size="12.5" font-weight="700">{esc(q)}</text>
    <text x="740" y="128" text-anchor="middle" fill="var(--muted)" font-size="11">{esc(qs)}</text>"""
    return render_svg_figure(f"four-rings-{lang}", title, desc, "0 0 860 364", 860, 364, inner, title)


def svg_cal_rings(lang: str) -> str:
    if lang == "vi":
        title = "Tầng trừu tượng Compiler CAL 3 vòng & Hạ cấp êm"
        desc = "Đường đi từ Ring 3 private shim xuống Ring 2 rustc_public MIR rồi Ring 1 Stable Surface."
        b1, b1s = "Ring 3: Private Shims", "dylint / Polonius (dễ vỡ)"
        b2, b2s = "Ring 2: rustc_public MIR", "Giao diện MIR SemVer ổn định"
        b3, b3s = "Ring 1: Stable Surface", "rust-analyzer + cargo JSON"
        out, outs = "Canonical Schema v1", "BorrowLoanGraph + Ranked Repairs"
        fb = "Hạ cấp tự động"
    else:
        title = "CAL 3-Ring Compiler Abstraction & Graceful Degradation"
        desc = "Fallback chain from Ring 3 private shims to Ring 2 rustc_public MIR and Ring 1 stable surface."
        b1, b1s = "Ring 3: Private Shims", "dylint / Polonius (volatile)"
        b2, b2s = "Ring 2: rustc_public MIR", "SemVer-compliant MIR surface"
        b3, b3s = "Ring 1: Stable Surface", "rust-analyzer + cargo JSON"
        out, outs = "Canonical Schema v1", "BorrowLoanGraph + Ranked Repairs"
        fb = "Auto fallback"

    inner = f"""{_defs("cal")}
    <line x1="256" y1="76" x2="300" y2="76" stroke="var(--warn)" stroke-width="2" stroke-dasharray="5 3" marker-end="url(#cal-arr-warn)"/>
    <line x1="540" y1="76" x2="584" y2="76" stroke="var(--accent)" stroke-width="2" marker-end="url(#cal-arr-acc)"/>
    <line x1="704" y1="120" x2="704" y2="168" stroke="var(--ok)" stroke-width="2" marker-end="url(#cal-arr-ok)"/>
    <line x1="420" y1="120" x2="420" y2="196" stroke="var(--ok)" stroke-width="2"/>
    <line x1="420" y1="196" x2="576" y2="196" stroke="var(--ok)" stroke-width="2" marker-end="url(#cal-arr-ok)"/>
    <line x1="136" y1="120" x2="136" y2="196" stroke="var(--muted)" stroke-width="1.5"/>
    <line x1="136" y1="196" x2="420" y2="196" stroke="var(--muted)" stroke-width="1.5"/>

    <rect x="24" y="32" width="232" height="88" rx="8" fill="var(--surface-alt)" stroke="var(--warn)" stroke-width="1.5"/>
    <text x="140" y="68" text-anchor="middle" fill="var(--warn)" font-size="12.5" font-weight="700">{esc(b1)}</text>
    <text x="140" y="92" text-anchor="middle" fill="var(--muted)" font-size="11">{esc(b1s)}</text>

    <rect x="304" y="32" width="236" height="88" rx="8" fill="var(--surface-alt)" stroke="var(--accent)" stroke-width="1.5"/>
    <text x="422" y="68" text-anchor="middle" fill="var(--accent)" font-size="12.5" font-weight="700">{esc(b2)}</text>
    <text x="422" y="92" text-anchor="middle" fill="var(--muted)" font-size="11">{esc(b2s)}</text>

    <rect x="588" y="32" width="248" height="88" rx="8" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="2"/>
    <text x="712" y="68" text-anchor="middle" fill="var(--accent)" font-size="12.5" font-weight="700">{esc(b3)}</text>
    <text x="712" y="92" text-anchor="middle" fill="var(--text)" font-size="11">{esc(b3s)}</text>

    <rect x="580" y="168" width="256" height="56" rx="8" fill="var(--surface)" stroke="var(--ok)" stroke-width="2"/>
    <text x="708" y="192" text-anchor="middle" fill="var(--ok)" font-size="12.5" font-weight="700">{esc(out)}</text>
    <text x="708" y="211" text-anchor="middle" fill="var(--muted)" font-size="11">{esc(outs)}</text>

    <rect x="236" y="128" width="128" height="22" rx="4" fill="var(--surface)"/>
    <text x="300" y="143" text-anchor="middle" fill="var(--warn)" font-size="10.5" font-weight="700">{esc(fb)}</text>"""
    return render_svg_figure(f"cal-rings-{lang}", title, desc, "0 0 860 250", 860, 250, inner, title)


def svg_synergy_chains(lang: str) -> str:
    if lang == "vi":
        title = "Chuỗi Luận Lý Vàng đa tầng (Security -> Correctness -> Silicon -> Meta)"
        desc = "Đặt đúng paradigm vào đúng tầng thay vì ép 1 paradigm duy nhất."
        cols = [
            ("1. BIÊN NGOÀI", "Security", "Parse-Don't-Validate", "Typestate + Cap Traits"),
            ("2. LÕI NGHIỆP VỤ", "Correctness", "FP + ADT + Sans-IO", "DST + Proptest"),
            ("3. ĐƯỜNG NÓNG", "Performance", "DOD + SoA + Arena", "SIMD + llvm-mca"),
            ("4. KEO NỐI", "Scale", "Generics + Derive", "OR001-OR010 Lints"),
        ]
    else:
        title = "Multi-Scale Golden Synergy Chains"
        desc = "Assigning the right paradigm to each architectural band instead of forcing one dogma."
        cols = [
            ("1. BOUNDARY", "Security", "Parse-Don't-Validate", "Typestate + Cap Traits"),
            ("2. DOMAIN CORE", "Correctness", "FP + ADT + Sans-IO", "DST + Proptest"),
            ("3. HOT PLANE", "Performance", "DOD + SoA + Arena", "SIMD + llvm-mca"),
            ("4. GLUE LAYER", "Scale", "Generics + Derive", "OR001-OR010 Lints"),
        ]

    parts = [_defs("sc")]
    for i in range(3):
        x1 = 204 + i * 212
        x2 = x1 + 24
        parts.append(
            f'<line x1="{x1}" y1="104" x2="{x2}" y2="104" stroke="var(--accent)" stroke-width="2" marker-end="url(#sc-arr-acc)"/>'
        )
    for i, (tag, goal, line1, line2) in enumerate(cols):
        x = 20 + i * 212
        stroke = "var(--accent)" if i == 2 else "var(--border)"
        parts.append(
            f'<rect x="{x}" y="36" width="184" height="136" rx="10" fill="var(--surface-alt)" stroke="{stroke}" stroke-width="1.5"/>'
            f'<text x="{x + 92}" y="66" text-anchor="middle" fill="var(--accent)" font-size="10.5" font-weight="700">{esc(tag)}</text>'
            f'<text x="{x + 92}" y="94" text-anchor="middle" fill="var(--text)" font-size="14" font-weight="700">{esc(goal)}</text>'
            f'<text x="{x + 92}" y="122" text-anchor="middle" fill="var(--text)" font-size="11">{esc(line1)}</text>'
            f'<text x="{x + 92}" y="144" text-anchor="middle" fill="var(--muted)" font-size="11">{esc(line2)}</text>'
        )
    return render_svg_figure(f"synergy-chains-{lang}", title, desc, "0 0 860 204", 860, 204, "\n".join(parts), title)


def svg_verify_silicon(lang: str) -> str:
    if lang == "vi":
        title = "Thang Kiểm chứng L0-L3, Silicon Twin & W3C VC v2.0 Receipt"
        desc = "Đường ống đi từ kiểm tra nhanh OR001-OR010 đến DST, llvm-mca, Miri/Kani và chứng chỉ mật mã."
        boxes = [
            ("L0 · TĨNH", "OR001-OR010 + Check", "0 lỗi · 0 cảnh báo"),
            ("L1 · PARITY", "nextest + alloc-gate", "rust-anything 4/4"),
            ("L2 · THỰC THI", "DST 500 seed + Miri", "replay bit-exact"),
            ("L3 · CHỨNG MINH", "Kani / Verus / Mutants", "Skipped nếu thiếu"),
        ]
        vc_t, vc_s = "W3C VC v2.0 Verification Receipt", "Ed25519 + BLAKE3 · Từ chối sửa 1 byte"
    else:
        title = "L0-L3 Verification Ladder, Silicon Twin & W3C VC v2.0 Receipt"
        desc = "Pipeline from fast static lints through parity, 500-seed DST, optional provers, and offline-verifiable receipts."
        boxes = [
            ("L0 · STATIC", "OR001-OR010 + Check", "0 errs · 0 warns"),
            ("L1 · PARITY", "nextest + alloc-gate", "rust-anything 4/4"),
            ("L2 · RUNTIME", "500-seed DST + Miri", "bit-exact replay"),
            ("L3 · PROOF", "Kani / Verus / Mutants", "Truthful skip flag"),
        ]
        vc_t, vc_s = "W3C VC v2.0 Verification Receipt", "Ed25519 + BLAKE3 · Rejects 1-byte tamper"

    parts = [_defs("vs")]
    for i in range(3):
        x1 = 204 + i * 212
        parts.append(
            f'<line x1="{x1}" y1="74" x2="{x1 + 24}" y2="74" stroke="var(--accent)" stroke-width="2" marker-end="url(#vs-arr-acc)"/>'
        )
    for i in range(4):
        cx = 112 + i * 212
        parts.append(f'<line x1="{cx}" y1="120" x2="{cx}" y2="156" stroke="var(--ok)" stroke-width="1.5"/>')
    parts.append('<line x1="112" y1="156" x2="748" y2="156" stroke="var(--ok)" stroke-width="1.5"/>')
    parts.append('<line x1="430" y1="156" x2="430" y2="176" stroke="var(--ok)" stroke-width="2" marker-end="url(#vs-arr-ok)"/>')

    for i, (tag, line1, line2) in enumerate(boxes):
        x = 20 + i * 212
        parts.append(
            f'<rect x="{x}" y="28" width="184" height="92" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/>'
            f'<text x="{x + 92}" y="56" text-anchor="middle" fill="var(--accent)" font-size="10.5" font-weight="700">{esc(tag)}</text>'
            f'<text x="{x + 92}" y="80" text-anchor="middle" fill="var(--text)" font-size="12" font-weight="700">{esc(line1)}</text>'
            f'<text x="{x + 92}" y="102" text-anchor="middle" fill="var(--muted)" font-size="11">{esc(line2)}</text>'
        )
    parts.append(
        f'<rect x="196" y="180" width="468" height="60" rx="10" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="2"/>'
        f'<text x="430" y="206" text-anchor="middle" fill="var(--accent)" font-size="13.5" font-weight="700">{esc(vc_t)}</text>'
        f'<text x="430" y="226" text-anchor="middle" fill="var(--text)" font-size="11.5">{esc(vc_s)}</text>'
    )
    return render_svg_figure(f"verify-silicon-{lang}", title, desc, "0 0 860 264", 860, 264, "\n".join(parts), title)

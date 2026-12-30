"""Navigation tree, section labels, and bilingual URL helpers for Omni-Rust."""
from __future__ import annotations

import posixpath

SITE_BASE = "https://vnknowledge2014.github.io/omni-rust/"
REPO_URL = "https://github.com/vnknowledge2014/omni-rust"

# (section_id, label_en, label_vi)
SECTIONS: list[tuple[str, str, str]] = [
    ("start", "Start Here", "Bắt đầu"),
    ("concepts", "Core Architecture", "Kiến trúc lõi"),
    ("learn", "Interactive Lab", "Thực hành tương tác"),
    ("agents", "AI Agent Hub", "Kho AI Agent"),
    ("wiki", "Deep-Wiki & Audit", "Deep-Wiki & Kiểm chứng"),
]

SECTION_LABELS = {s: {"en": en, "vi": vi} for s, en, vi in SECTIONS}

# (slug, output_rel, section_id, title_en, title_vi, read_min, summary_en, summary_vi)
PAGES: list[tuple[str, str, str, str, str, int, str, str]] = [
    (
        "home",
        "index.html",
        "start",
        "Omni-Rust — Agent-Native Rust & Rustup Ecosystem",
        "Omni-Rust — Hệ sinh thái Rust & Rustup cho AI Agent",
        5,
        "4-ring agent-native Rust toolchain wrapper uniting CAL, Design-as-Lints, 500-seed DST, multi-arch llvm-mca, W3C VC v2.0 receipts, and GAP v2.2.0.",
        "Bộ siêu-toolchain Rust 4 vòng cho AI Agent: hợp nhất CAL, Design-as-Lints, DST 500 seed, llvm-mca đa kiến trúc, W3C VC v2.0 receipt và GAP v2.2.0.",
    ),
    (
        "install",
        "getting-started/install.html",
        "start",
        "Install & Quickstart",
        "Cài đặt & Bắt đầu nhanh",
        6,
        "Install omni-rust, omni-rustup, and omni-rustc, fix PATH shadowing, unlock optional Miri/Kani, and wire GAP or MCP.",
        "Cài omni-rust, omni-rustup, omni-rustc, khắc phục PATH shadowing, mở khóa tùy chọn Miri/Kani và nối GAP hoặc MCP.",
    ),
    (
        "architecture",
        "getting-started/architecture.html",
        "start",
        "4-Ring Concentric Architecture",
        "Kiến trúc 4 Vòng Đồng tâm",
        7,
        "How 12 crates isolate pure schemas, capability ports, domain engines, adapters, and unsafe quarantine.",
        "Cách 12 crate tách biệt schema thuần, capability ports, động cơ miền, adapter và vùng cách ly unsafe.",
    ),
    (
        "compiler-cal",
        "concepts/compiler-cal.html",
        "concepts",
        "CAL 3-Ring, Borrow Repair & Live LSP",
        "CAL 3 Vòng, Sửa Borrow & Live LSP",
        8,
        "Graceful Ring 3->2->1 degradation, structured BorrowLoanGraph repairs, warm rust-analyzer typed holes, speculative overlays, MIR, layout, and impact.",
        "Hạ cấp êm Ring 3->2->1, BorrowLoanGraph ưu tiên sửa cấu trúc không .clone(), typed hole rust-analyzer, speculative overlay, MIR, layout và impact.",
    ),
    (
        "paradigms-and-dsa",
        "concepts/paradigms-and-dsa.html",
        "concepts",
        "Paradigms, Cache-Aware DSA & OR001-OR010",
        "Paradigm, DSA Sát phần cứng & OR001-OR010",
        9,
        "8-axis constraint router, OOP/FP/DOD/Meta isomorphisms, 5 Golden Synergy Chains, 5 Lethal Anti-Synergies, and 100% TPR AST lints.",
        "Bộ định tuyến 8 trục, đẳng cấu OOP/FP/DOD/Meta, 5 Chuỗi Luận Lý Vàng, 5 Cặp Xung Khắc và lint AST đạt 100% TPR.",
    ),
    (
        "verification-and-silicon",
        "concepts/verification-and-silicon.html",
        "concepts",
        "Verification Ladder, DST & Silicon Twin",
        "Thang Kiểm chứng, DST & Silicon Twin",
        9,
        "L0-L3 ladder, unbiased 500-seed DST, rust-anything/REA oracle, multi-arch llvm-mca (skylake/apple-m3), 83.01x micro-spike, and W3C VC v2.0 receipts.",
        "Thang L0-L3, DST 500 seed không thiên lệch, oracle rust-anything/REA, llvm-mca đa kiến trúc, micro-spike 83.01x và receipt W3C VC v2.0.",
    ),
    (
        "gap-and-upstream",
        "concepts/gap-and-upstream.html",
        "concepts",
        "GAP v2.2.0, Static MCP & Upstream Policy",
        "GAP v2.2.0, MCP Tĩnh & Chính sách Upstream",
        7,
        "Zero-coupling NGC over stdio and 0700/0600 UDS, 11 Cedar policies, 6-tool ~600-token MCP, watchdog matrix, ddmin reducer, and Rust Aug 2026 AI policy.",
        "NGC không gắn chặt qua stdio và UDS 0700/0600, 11 Cedar policy, MCP 6 tool ~600 token, watchdog, ddmin và chính sách AI Rust tháng 8/2026.",
    ),
    (
        "playground",
        "learn/playground.html",
        "learn",
        "Visual Playground",
        "Sân chơi Trực quan",
        10,
        "Interactive 6-lab visual workbench: BorrowLoanGraph, OR001-OR010 AI-Slop X-Ray, 64B Struct Byte-Ruler & ddmin, 500-Seed DST Time-Travel, multi-arch llvm-mca & 83.01x race, and W3C VC / Cedar arena.",
        "Bàn thực hành 6 phòng lab trực quan: BorrowLoanGraph, X-Ray OR001-OR010, thước đo byte 64B & ddmin, tua ngược DST 500 seed, llvm-mca đa kiến trúc & đua 83.01x, và phòng lab W3C VC / Cedar.",
    ),
    (
        "primers",
        "learn/primers.html",
        "learn",
        "Interactive Visual Primers",
        "Mô phỏng Trực quan Tương tác",
        6,
        "Step through 4 interactive SVG simulations: Borrow Repair, 500-Seed DST Replay, Multi-Arch llvm-mca Spike, and VC Tamper Detection.",
        "Khám phá 4 mô phỏng SVG tương tác: sửa borrow, tái lập DST 500 seed, so sánh llvm-mca đa kiến trúc và chặn giả mạo VC.",
    ),
    (
        "tour",
        "learn/tour.html",
        "learn",
        "8-Lesson Interactive Tour",
        "Tour Tương tác 8 Bài",
        8,
        "Inspect real omni-rust CLI commands, measured JSON responses, execution traces, and pass/fail checks across 8 lessons.",
        "Xem trực tiếp lệnh omni-rust, JSON phản hồi thật, dấu vết thực thi và kiểm tra pass/fail qua 8 bài học.",
    ),
    (
        "agent-skill",
        "agents/agent-skill.html",
        "agents",
        "AI Agent Skill Hub",
        "Trung tâm Skill AI Agent",
        4,
        "Download omni-rust.zip (agentskills.io), inspect SKILL.md, and attach Omni-Rust to Antigravity, Claude Code, Cursor, OpenCode, or GAP.",
        "Tải omni-rust.zip (agentskills.io), xem SKILL.md và gắn Omni-Rust vào Antigravity, Claude Code, Cursor, OpenCode hoặc GAP.",
    ),
    (
        "wiki",
        "wiki/index.html",
        "wiki",
        "Deep-Wiki & Knowledge Graph",
        "Deep-Wiki & Đồ thị Tri thức",
        6,
        "Filterable knowledge graph across all 12 crates, OR001-OR010 rules, 19 version-tagged Rust capabilities, and G0-G7 gates.",
        "Đồ thị tri thức lọc trực tiếp qua 12 crate, luật OR001-OR010, 19 tính năng Rust theo phiên bản và các gate G0-G7.",
    ),
    (
        "cli-and-audit",
        "reference/cli-and-audit.html",
        "wiki",
        "CLI Reference & Reproducible Audit",
        "Tham chiếu CLI & Kiểm chứng Tái lập",
        7,
        "Complete command reference for omni-rust, omni-rustup, omni-rustc, gap.toml, Cedar policies, and run_full_audit.sh.",
        "Tra cứu đầy đủ lệnh omni-rust, omni-rustup, omni-rustc, gap.toml, Cedar policy và scripts/run_full_audit.sh.",
    ),
]

PAGES_BY_SLUG = {p[0]: p for p in PAGES}

TOP_LINKS = {
    "en": [
        ("start", "install", "Install"),
        ("concepts", "compiler-cal", "Concepts"),
        ("learn", "playground", "Playground"),
        ("learn", "tour", "Tour"),
        ("agents", "agent-skill", "Agent Skill"),
        ("wiki", "wiki", "Wiki"),
    ],
    "vi": [
        ("start", "install", "Cài đặt"),
        ("concepts", "compiler-cal", "Khái niệm"),
        ("learn", "playground", "Sân chơi"),
        ("learn", "tour", "Tour"),
        ("agents", "agent-skill", "Agent Skill"),
        ("wiki", "wiki", "Wiki"),
    ],
}

CHROME = {
    "en": {
        "brand": "Omni-Rust",
        "skip": "Skip to main content",
        "search_label": "Search docs",
        "search_short": "Search",
        "search_placeholder": "Search crates, commands, OR001-OR010, gates...",
        "search_empty": "No matching topics found.",
        "nav_home": "Overview",
        "menu_open": "Open navigation menu",
        "menu_close": "Close navigation menu",
        "theme_to_dark": "Switch to dark theme",
        "theme_to_light": "Switch to light theme",
        "lang_switch": "VI",
        "lang_aria": "Chuyển sang Tiếng Việt",
        "toc_title": "On this page",
        "breadcrumb_aria": "Breadcrumb",
        "home_label": "Home",
        "prev_label": "Previous",
        "next_label": "Next",
        "read_suffix": "min read",
        "copy_label": "Copy",
        "copied_label": "Copied",
        "footer_note": "Omni-Rust v0.1.0 · Apache-2.0 · Zero-unsafe control plane (13/13 roots) · Built for real rustup toolchains",
    },
    "vi": {
        "brand": "Omni-Rust",
        "skip": "Chuyển tới nội dung chính",
        "search_label": "Tìm tài liệu",
        "search_short": "Tìm",
        "search_placeholder": "Tìm crate, lệnh, OR001-OR010, gate G0-G7...",
        "search_empty": "Không tìm thấy mục phù hợp.",
        "nav_home": "Tổng quan",
        "menu_open": "Mở menu điều hướng",
        "menu_close": "Đóng menu điều hướng",
        "theme_to_dark": "Chuyển giao diện tối",
        "theme_to_light": "Chuyển giao diện sáng",
        "lang_switch": "EN",
        "lang_aria": "Switch to English",
        "toc_title": "Trong trang này",
        "breadcrumb_aria": "Đường dẫn",
        "home_label": "Trang chủ",
        "prev_label": "Trang trước",
        "next_label": "Trang tiếp",
        "read_suffix": "phút đọc",
        "copy_label": "Sao chép",
        "copied_label": "Đã chép",
        "footer_note": "Omni-Rust v0.1.0 · Apache-2.0 · Control plane không unsafe (13/13 root) · Bọc trực tiếp rustup chính chủ",
    },
}


def page_out_path(slug: str, lang: str) -> str:
    rel = PAGES_BY_SLUG[slug][1]
    return rel if lang == "en" else f"vi/{rel}"


def link_to_page(from_slug: str, to_slug: str, lang: str) -> str:
    src_dir = posixpath.dirname(page_out_path(from_slug, lang))
    dst = page_out_path(to_slug, lang)
    return posixpath.relpath(dst, start=src_dir or ".")


def link_to_asset(from_slug: str, lang: str, asset_rel: str) -> str:
    src_dir = posixpath.dirname(page_out_path(from_slug, lang))
    return posixpath.relpath(asset_rel, start=src_dir or ".")


def link_to_mirror(slug: str, lang: str) -> str:
    other = "vi" if lang == "en" else "en"
    src_dir = posixpath.dirname(page_out_path(slug, lang))
    dst = page_out_path(slug, other)
    return posixpath.relpath(dst, start=src_dir or ".")


def prev_next(slug: str) -> tuple[str | None, str | None]:
    idx = [p[0] for p in PAGES].index(slug)
    prv = PAGES[idx - 1][0] if idx > 0 else None
    nxt = PAGES[idx + 1][0] if idx + 1 < len(PAGES) else None
    return prv, nxt

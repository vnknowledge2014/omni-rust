#!/usr/bin/env python3
"""Static site generator and strict offline validator for Omni-Rust EN/VI portal."""
from __future__ import annotations

import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import posixpath
import re
import shutil
import sys
import xml.etree.ElementTree as ET
import zipfile

WEB_DIR = Path(__file__).resolve().parent
REPO_ROOT = WEB_DIR.parent

if str(WEB_DIR) not in sys.path:
    sys.path.insert(0, str(WEB_DIR))

from site_src.nav import (  # noqa: E402
    CHROME,
    PAGES,
    PAGES_BY_SLUG,
    REPO_URL,
    SECTION_LABELS,
    SECTIONS,
    SITE_BASE,
    TOP_LINKS,
    link_to_asset,
    link_to_mirror,
    link_to_page,
    page_out_path,
    prev_next,
)
from site_src.pages_en import build_pages_en  # noqa: E402
from site_src.pages_vi import build_pages_vi  # noqa: E402
from site_src.render import esc, icon, inline_md  # noqa: E402

CSP_CONTENT = (
    "default-src 'self'; "
    "script-src 'self' 'unsafe-inline'; "
    "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; "
    "img-src 'self' data:; "
    "media-src 'self'; "
    "font-src 'self' https://fonts.gstatic.com; "
    "connect-src 'self'; "
    "base-uri 'self'; "
    "object-src 'none'"
)

GOOGLE_FONTS_URL = (
    "https://fonts.googleapis.com/css2?family=Epilogue:wght@400;500;700;900"
    "&family=Public+Sans:wght@400;500;600;700&display=swap"
)
GOOGLE_FONTS_LINK = (
    '<link rel="preconnect" href="https://fonts.googleapis.com">'
    '<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>'
    f'<link rel="preload" as="style" href="{GOOGLE_FONTS_URL}">'
    f'<link href="{GOOGLE_FONTS_URL}" rel="stylesheet" media="print" onload="this.media=\'all\'">'
    f'<noscript><link href="{GOOGLE_FONTS_URL}" rel="stylesheet"></noscript>'
)

FAVICON_URI = (
    "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E"
    "%3Crect width='32' height='32' fill='%23ff6831'/%3E"
    "%3Ctext x='16' y='22' text-anchor='middle' font-family='system-ui,sans-serif' "
    "font-weight='800' font-size='17' fill='%23000000'%3EO%3C/text%3E%3C/svg%3E"
)

EXPECTED_PAGE_IDS = {
    "home": {
        "launch-film-video",
        "film-lightbox",
        "keynote-scene",
        "feature-demo",
        "demo-video",
        "demo-chapters",
        "ts-intent-input",
        "ts-intent-output",
        "router-calc",
        "router-presets",
        "router-output",
        "gates",
        "visual-labs",
    },
    "architecture": {"ring-explorer", "ring-chips", "ring-crates-grid"},
    "playground": {"pg-workbench", "pg-engine-bar", "pg-tablist", "pg-stage"},
    "primers": {"primer-stage-root"},
    "tour": {"tour-workspace"},
    "agent-skill": {"skill-download-hub", "skill-md-preview"},
    "wiki": {"wiki-graph-svg", "wiki-filter-input", "wiki-concept-grid"},
}


def root_prefix_for(out_path: str) -> str:
    return "../" * out_path.count("/")


def strip_html_text(raw: str) -> str:
    no_code = re.sub(r"<(pre|script|style)\b[^>]*>.*?</\1>", " ", raw, flags=re.S)
    text = re.sub(r"<[^>]+>", " ", no_code)
    return re.sub(r"\s+", " ", text).strip()


def first_slug_in_section(section_id: str) -> str:
    for p in PAGES:
        if p[2] == section_id:
            return p[0]
    return "home"


def render_nav_tree(current_slug: str, lang: str, prefix: str) -> str:
    t_idx = 3 if lang == "en" else 4
    groups = []
    for sec_id, en_l, vi_l in SECTIONS:
        label = en_l if lang == "en" else vi_l
        items = []
        for p in PAGES:
            if p[2] != sec_id:
                continue
            href = link_to_page(current_slug, p[0], lang)
            act = p[0] == current_slug
            cls = "nav-link is-active" if act else "nav-link"
            aria = ' aria-current="page"' if act else ""
            item_label = CHROME[lang]["nav_home"] if p[0] == "home" else p[t_idx]
            items.append(f'<li><a class="{cls}" href="{esc(href)}"{aria}>{esc(item_label)}</a></li>')
        groups.append(
            f'<div class="nav-group"><p class="nav-group-title" id="{esc(prefix)}-{esc(sec_id)}">{esc(label)}</p>'
            f'<ul aria-labelledby="{esc(prefix)}-{esc(sec_id)}">{"".join(items)}</ul></div>'
        )
    return "\n".join(groups)


def render_page(slug: str, lang: str, pdata: dict, skill_md_raw: str) -> str:
    _s, _rel, sec_id, title_en, title_vi, read_min, sum_en, sum_vi = PAGES_BY_SLUG[slug]
    c = CHROME[lang]
    title = title_en if lang == "en" else title_vi
    summary = sum_en if lang == "en" else sum_vi
    sec_label = SECTION_LABELS[sec_id][lang]
    out_path = page_out_path(slug, lang)
    root_prefix = root_prefix_for(out_path)
    mirror_href = link_to_mirror(slug, lang)
    en_alt = SITE_BASE + page_out_path(slug, "en")
    vi_alt = SITE_BASE + page_out_path(slug, "vi")

    top_links_html = []
    for t_sec, t_slug, t_label in TOP_LINKS[lang]:
        is_act = (slug == t_slug) or (
            slug != "home" and t_sec == sec_id and t_slug not in ("playground", "primers", "tour")
        ) or (slug == "primers" and t_slug == "playground")
        cls = "top-link is-active" if is_act else "top-link"
        aria = ' aria-current="true"' if is_act else ""
        top_links_html.append(f'<a class="{cls}" href="{esc(link_to_page(slug, t_slug, lang))}"{aria}>{esc(t_label)}</a>')

    search_idx_asset = link_to_asset(slug, lang, f"search-index.{lang}.js")
    extra_scripts = ""
    extra_head = ""
    pre_app_scripts = ""
    if slug == "home":
        extra_head = (
            "<script>document.documentElement.classList.add('js')</script>"
            f'<link rel="stylesheet" href="{esc(link_to_asset(slug, lang, "assets/scenes/stage.css"))}">'
        )
        pre_app_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "assets/vendor/gsap.min.js"))}"></script>'
        pre_app_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "assets/vendor/ScrollTrigger.min.js"))}"></script>'
        pre_app_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "assets/vendor/lenis.min.js"))}"></script>'
        pre_app_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "assets/scenes/stage.js"))}"></script>'
        pre_app_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "assets/scenes/keynote.js"))}"></script>'
    elif slug == "playground":
        extra_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "playground-data.js"))}"></script>'
        extra_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "playground.js"))}"></script>'
    elif slug == "primers":
        extra_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "primers.js"))}"></script>'
    elif slug == "tour":
        extra_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "tour.js"))}"></script>'
    elif slug == "wiki":
        extra_scripts += f'<script defer src="{esc(link_to_asset(slug, lang, "wiki.js"))}"></script>'

    if slug == "home":
        body_main = f'<main id="main" class="shell-landing">{pdata["custom_html"]}</main>'
        topbar_html = ""
        footer_html = ""
        body_cls = ' class="page-home"'
    elif slug == "playground":
        b_home = link_to_page(slug, "home", lang)
        b_cur = link_to_page(slug, slug, lang)
        breadcrumbs = (
            f'<nav class="breadcrumb" aria-label="{esc(c["breadcrumb_aria"])}"><ol>'
            f'<li><a href="{esc(b_home)}">{esc(c["home_label"])}</a></li>'
            f'<li><a href="{esc(b_cur)}" aria-current="page">{esc(title)}</a></li>'
            "</ol></nav>"
        )
        body_main = f'<main id="main" class="shell-playground">{breadcrumbs}{pdata["custom_html"]}</main>'
        body_cls = ' class="page-playground"'
        topbar_html = f"""  <header class="topbar">
    <button type="button" id="drawer-open" class="icon-btn menu-btn" aria-label="{esc(c["menu_open"])}" aria-expanded="false" aria-controls="mobile-drawer">{icon("menu")}</button>
    <a class="brand" href="{esc(link_to_page(slug, 'home', lang))}">{icon("crest")}<span>{esc(c["brand"])}</span></a>
    <nav class="top-links" aria-label="Primary">{"".join(top_links_html)}</nav>
    <div class="topbar-actions">
      <button type="button" id="search-open" class="icon-btn search-trigger" aria-label="{esc(c["search_short"])}: {esc(c["search_label"])}">{icon("search")}<span class="search-trigger-label">{esc(c["search_short"])}</span></button>
      <a class="icon-btn design-link" href="{esc(link_to_asset(slug, lang, 'DESIGN.md'))}" aria-label="DESIGN specification"><span>DESIGN</span></a>
      <a class="icon-btn" href="{esc(mirror_href)}" aria-label="{esc(c["lang_switch"])}: {esc(c["lang_aria"])}"><span>{esc(c["lang_switch"])}</span></a>
      <button type="button" id="theme-toggle" class="icon-btn theme-toggle" aria-label="{esc(c["theme_to_dark"])}"><span class="icon-sun">{icon("sun")}</span><span class="icon-moon">{icon("moon")}</span></button>
    </div>
  </header>"""
        footer_html = f"""  <footer class="site-footer">
    <span>{esc(c["footer_note"])}</span>
    <span><a href="{esc(REPO_URL)}" target="_blank" rel="noopener noreferrer">GitHub</a> · <a href="{esc(link_to_asset(slug, lang, 'llms.txt'))}">llms.txt</a> · <a href="{esc(link_to_asset(slug, lang, 'DESIGN.md'))}">DESIGN.md</a></span>
  </footer>"""
    else:
        b_home = link_to_page(slug, "home", lang)
        b_sec = link_to_page(slug, first_slug_in_section(sec_id), lang)
        b_cur = link_to_page(slug, slug, lang)
        breadcrumbs = (
            f'<nav class="breadcrumb" aria-label="{esc(c["breadcrumb_aria"])}"><ol>'
            f'<li><a href="{esc(b_home)}">{esc(c["home_label"])}</a></li>'
            f'<li><a href="{esc(b_sec)}">{esc(sec_label)}</a></li>'
            f'<li><a href="{esc(b_cur)}" aria-current="page">{esc(title)}</a></li>'
            "</ol></nav>"
        )
        learn_heading = "What you'll learn" if lang == "en" else "Nội dung chính"
        learn_items = "".join(f"<li>{inline_md(b)}</li>" for b in pdata["learn_bullets"])
        learn_box = (
            f'<section class="learn-card" aria-labelledby="learn-h">'
            f'<h2 id="learn-h">{esc(learn_heading)}</h2><ul>{learn_items}</ul></section>'
        )
        sec_blocks = []
        toc_items = []
        for s in pdata["sections"]:
            sh = s["html"].replace("__SKILL_MD_PREVIEW__", esc(skill_md_raw))
            sec_blocks.append(f'<section class="doc-section" id="{esc(s["id"])}"><h2>{esc(s["title"])}</h2>{sh}</section>')
            toc_items.append(f'<li><a href="#{esc(s["id"])}">{esc(s["title"])}</a></li>')
        toc_html = f'<p class="toc-title">{esc(c["toc_title"])}</p><ul class="toc-list">{"".join(toc_items)}</ul>'
        prv, nxt = prev_next(slug)
        pager_parts = []
        if prv:
            pt = PAGES_BY_SLUG[prv][3 if lang == "en" else 4]
            pager_parts.append(f'<a href="{esc(link_to_page(slug, prv, lang))}"><small>{esc(c["prev_label"])}</small><strong>{esc(pt)}</strong></a>')
        if nxt:
            nt = PAGES_BY_SLUG[nxt][3 if lang == "en" else 4]
            pager_parts.append(f'<a href="{esc(link_to_page(slug, nxt, lang))}"><small>{esc(c["next_label"])}</small><strong>{esc(nt)}</strong></a>')
        pager = f'<nav class="pager" aria-label="Pagination">{"".join(pager_parts)}</nav>'
        body_main = (
            '<div class="shell">'
            f'<aside class="sidebar" aria-label="Documentation navigation">{render_nav_tree(slug, lang, "side")}</aside>'
            '<main id="main" class="main-pane"><article class="article">'
            f"{breadcrumbs}"
            f"<h1>{esc(title)}</h1>"
            f'<p class="page-meta"><span>{esc(sec_label)}</span><span>{read_min} {esc(c["read_suffix"])}</span></p>'
            f'<div class="toc-inline">{toc_html}</div>'
            f"{learn_box}"
            f'{"".join(sec_blocks)}'
            f"{pager}</article></main>"
            f'<aside class="toc-rail" aria-label="{esc(c["toc_title"])}">{toc_html}</aside>'
            "</div>"
        )
        body_cls = ' class="page-docs"'
        topbar_html = f"""  <header class="topbar">
    <button type="button" id="drawer-open" class="icon-btn menu-btn" aria-label="{esc(c["menu_open"])}" aria-expanded="false" aria-controls="mobile-drawer">{icon("menu")}</button>
    <a class="brand" href="{esc(link_to_page(slug, 'home', lang))}">{icon("crest")}<span>{esc(c["brand"])}</span></a>
    <nav class="top-links" aria-label="Primary">{"".join(top_links_html)}</nav>
    <div class="topbar-actions">
      <button type="button" id="search-open" class="icon-btn search-trigger" aria-label="{esc(c["search_short"])}: {esc(c["search_label"])}">{icon("search")}<span class="search-trigger-label">{esc(c["search_short"])}</span></button>
      <a class="icon-btn design-link" href="{esc(link_to_asset(slug, lang, 'DESIGN.md'))}" aria-label="DESIGN specification"><span>DESIGN</span></a>
      <a class="icon-btn" href="{esc(mirror_href)}" aria-label="{esc(c["lang_switch"])}: {esc(c["lang_aria"])}"><span>{esc(c["lang_switch"])}</span></a>
      <button type="button" id="theme-toggle" class="icon-btn theme-toggle" aria-label="{esc(c["theme_to_dark"])}"><span class="icon-sun">{icon("sun")}</span><span class="icon-moon">{icon("moon")}</span></button>
    </div>
  </header>"""
        footer_html = f"""  <footer class="site-footer">
    <span>{esc(c["footer_note"])}</span>
    <span><a href="{esc(REPO_URL)}" target="_blank" rel="noopener noreferrer">GitHub</a> · <a href="{esc(link_to_asset(slug, lang, 'llms.txt'))}">llms.txt</a> · <a href="{esc(link_to_asset(slug, lang, 'DESIGN.md'))}">DESIGN.md</a></span>
  </footer>"""

    page_title = title if slug == "home" else f"{title} | Omni-Rust"
    return f"""<!doctype html>
<html lang="{esc(lang)}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <script>try{{var s=localStorage.getItem("color-scheme");document.querySelector('meta[name="color-scheme"]').content=(s==="light"||s==="dark")?s:"light dark";}}catch(e){{}}</script>
  <meta http-equiv="Content-Security-Policy" content="{esc(CSP_CONTENT)}">
  <meta name="description" content="{esc(summary)}">
  <link rel="icon" href="{FAVICON_URI}">
  <link rel="alternate" hreflang="en" href="{esc(en_alt)}">
  <link rel="alternate" hreflang="vi" href="{esc(vi_alt)}">
  {GOOGLE_FONTS_LINK}
  {extra_head}
  <link rel="stylesheet" href="{esc(link_to_asset(slug, lang, 'styles.css'))}">
  <title>{esc(page_title)}</title>
</head>
<body data-root-prefix="{esc(root_prefix)}"{body_cls}>
  <a class="skip-link" href="#main">{esc(c["skip"])}</a>
{topbar_html}
  <dialog class="Drawer" id="mobile-drawer" aria-label="Navigation drawer">
    <div class="Drawer-scroller">
      <nav class="Drawer-sheet">
        <div class="Drawer-head"><strong>Omni-Rust</strong><button type="button" id="drawer-close" class="icon-btn" aria-label="{esc(c["menu_close"])}" autofocus>{icon("close")}</button></div>
        <div class="Drawer-body">{render_nav_tree(slug, lang, "mob")}</div>
      </nav>
    </div>
  </dialog>
  <dialog class="search-dialog" id="search-dialog" aria-label="{esc(c["search_label"])}">
    <div class="search-head">
      <label for="search-input" class="sr-only">{esc(c["search_label"])}</label>
      <input id="search-input" class="search-input" type="search" placeholder="{esc(c["search_placeholder"])}">
      <button type="button" id="search-close" class="icon-btn" aria-label="Close">{icon("close")}</button>
    </div>
    <div id="search-results" class="search-results"></div>
  </dialog>
  {body_main}
{footer_html}
  <script defer src="{esc(search_idx_asset)}"></script>
  {pre_app_scripts}
  <script defer src="{esc(link_to_asset(slug, lang, 'app.js'))}"></script>
  {extra_scripts}
</body>
</html>
"""


def sync_assets_and_skill() -> str:
    root_design = REPO_ROOT / "DESIGN.md"
    if root_design.is_file():
        (WEB_DIR / "DESIGN.md").write_text(root_design.read_text(encoding="utf-8"), encoding="utf-8")

    skill_src = REPO_ROOT / "skills" / "omni-rust"
    skill_dst = WEB_DIR / "skills" / "omni-rust"
    if skill_dst.exists():
        shutil.rmtree(skill_dst)
    skill_dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(skill_src, skill_dst)

    zip_path = WEB_DIR / "skills" / "omni-rust.zip"
    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for f in sorted(skill_src.rglob("*")):
            if f.is_file():
                arc = Path("omni-rust") / f.relative_to(skill_src)
                zf.write(f, arcname=str(arc))

    return (skill_src / "SKILL.md").read_text(encoding="utf-8")


def write_site() -> int:
    skill_md_raw = sync_assets_and_skill()
    data_en = build_pages_en()
    data_vi = build_pages_vi()
    count = 0

    for lang, dataset in (("en", data_en), ("vi", data_vi)):
        search_entries = []
        for p in PAGES:
            slug = p[0]
            out_rel = page_out_path(slug, lang)
            out_file = WEB_DIR / out_rel
            out_file.parent.mkdir(parents=True, exist_ok=True)
            html_out = render_page(slug, lang, dataset[slug], skill_md_raw)
            out_file.write_text(html_out, encoding="utf-8")
            count += 1
            search_entries.append({
                "title": p[3 if lang == "en" else 4],
                "summary": p[6 if lang == "en" else 7],
                "url": out_rel,
                "text": strip_html_text(html_out)[:1600],
            })
        (WEB_DIR / f"search-index.{lang}.js").write_text(
            "window.OMNI_SEARCH_INDEX = " + json.dumps(search_entries, ensure_ascii=False) + ";\n",
            encoding="utf-8",
        )
        count += 1

    # vi.html redirect landing
    (WEB_DIR / "vi.html").write_text(
        f"""<!doctype html>
<html lang="vi"><head>
<meta charset="utf-8">
<meta name="color-scheme" content="light dark">
<meta http-equiv="Content-Security-Policy" content="{esc(CSP_CONTENT)}">
<meta http-equiv="refresh" content="0; url=vi/index.html">
<link rel="alternate" hreflang="en" href="{esc(SITE_BASE)}index.html">
<link rel="alternate" hreflang="vi" href="{esc(SITE_BASE)}vi/index.html">
<title>Omni-Rust Tiếng Việt</title>
</head><body><h1>Đang chuyển tới Omni-Rust Tiếng Việt</h1><p><a href="vi/index.html">Mở trang chủ Tiếng Việt</a> · <a href="index.html">English</a></p></body></html>
""",
        encoding="utf-8",
    )
    (WEB_DIR / "robots.txt").write_text(f"User-agent: *\nAllow: /\nSitemap: {SITE_BASE}sitemap.xml\n", encoding="utf-8")

    urls = [SITE_BASE + page_out_path(p[0], "en") for p in PAGES] + [SITE_BASE + page_out_path(p[0], "vi") for p in PAGES]
    sitemap = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        + "".join(f"  <url><loc>{esc(u)}</loc></url>\n" for u in urls)
        + "</urlset>\n"
    )
    (WEB_DIR / "sitemap.xml").write_text(sitemap, encoding="utf-8")

    llms_lines = [
        "# Omni-Rust",
        "",
        "> Agent-native Rust & rustup ecosystem wrapping official rustup/rustc/rust-analyzer with a 4-ring zero-unsafe control plane, CAL 3-ring compiler integration, 8-axis paradigm/DSA router, OR001-OR010 Design-as-Lints, 500-seed DST, multi-arch llvm-mca Silicon Twin, W3C VC v2.0 receipts, and GAP v2.2.0 NGC/MCP integration.",
        "",
        "## Documentation (EN)",
        *[f"- [{p[3]}]({SITE_BASE}{page_out_path(p[0], 'en')}): {p[6]}" for p in PAGES],
        "",
        "## Tài liệu (VI)",
        *[f"- [{p[4]}]({SITE_BASE}{page_out_path(p[0], 'vi')}): {p[7]}" for p in PAGES],
    ]
    (WEB_DIR / "llms.txt").write_text("\n".join(llms_lines) + "\n", encoding="utf-8")
    return count + 4


class HtmlAuditParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.html_lang: str | None = None
        self.has_title = False
        self.has_csp = False
        self.headings: list[int] = []
        self.ids: set[str] = set()
        self.links: list[tuple[str, str]] = []
        self.alternates: set[str] = set()
        self.unsafe_blank_links: list[str] = []
        self.nested_anchors: list[int] = []
        self._a_depth = 0

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        ad = dict(attrs)
        if tag == "html":
            self.html_lang = ad.get("lang")
        if tag == "title":
            self.has_title = True
        if tag == "meta" and (ad.get("http-equiv") or "").lower() == "content-security-policy":
            self.has_csp = True
        if tag == "link" and ad.get("rel") == "alternate" and ad.get("hreflang"):
            self.alternates.add(str(ad["hreflang"]))
        if tag in ("h1", "h2", "h3", "h4", "h5", "h6"):
            self.headings.append(int(tag[1]))
        if ad.get("id"):
            self.ids.add(str(ad["id"]))
        if tag == "a":
            if self._a_depth > 0:
                self.nested_anchors.append(self.getpos()[0])
            self._a_depth += 1
            href = ad.get("href") or ""
            self.links.append(("a", href))
            if ad.get("target") == "_blank":
                rel = set((ad.get("rel") or "").split())
                if not {"noopener", "noreferrer"}.issubset(rel):
                    self.unsafe_blank_links.append(href)
        if tag in ("script", "img") and ad.get("src"):
            self.links.append((tag, str(ad["src"])))
        if tag == "link" and ad.get("rel") == "stylesheet" and ad.get("href"):
            self.links.append(("link", str(ad["href"])))

    def handle_endtag(self, tag: str) -> None:
        if tag == "a" and self._a_depth > 0:
            self._a_depth -= 1


def audit_svg_geometry(html_text: str, rel_disp: str) -> list[str]:
    issues: list[str] = []
    for m in re.finditer(r"<svg\b[^>]*>.*?</svg>", html_text, flags=re.S):
        raw_svg = m.group(0)
        try:
            root = ET.fromstring(raw_svg)
        except ET.ParseError as exc:
            issues.append(f"{rel_disp}: invalid SVG ({exc})")
            continue
        vb = root.attrib.get("viewBox", "")
        parts = vb.split()
        if len(parts) != 4:
            continue
        vb_x, _vb_y, vb_w, _vb_h = [float(p) for p in parts]
        if vb_w <= 48:
            continue
        rects = [
            (float(el.attrib["x"]), float(el.attrib["y"]), float(el.attrib["width"]), float(el.attrib["height"]))
            for el in root.iter()
            if el.tag.endswith("rect") and all(k in el.attrib for k in ("x", "y", "width", "height"))
        ]
        for el in root.iter():
            if not el.tag.endswith("text"):
                continue
            txt = "".join(el.itertext()).strip()
            if not txt:
                continue
            tx = float(el.attrib.get("x", 0))
            ty = float(el.attrib.get("y", 0))
            fs = float(el.attrib.get("font-size", 12))
            anchor = el.attrib.get("text-anchor", "start")
            est_w = len(txt) * fs * 0.56
            if anchor == "middle":
                xl, xr = tx - est_w / 2.0, tx + est_w / 2.0
            elif anchor == "end":
                xl, xr = tx - est_w, tx
            else:
                xl, xr = tx, tx + est_w
            if xl < vb_x or xr > vb_x + vb_w:
                issues.append(f"{rel_disp}: SVG text {txt!r} ([{xl:.1f},{xr:.1f}]) exceeds viewBox [0,{vb_w:.0f}]")
                continue
            enclosing = [(rx, ry, rw, rh) for (rx, ry, rw, rh) in rects if rx <= tx <= rx + rw and ry <= ty <= ry + rh]
            if enclosing:
                rx, _ry, rw, _rh = min(enclosing, key=lambda r: r[2] * r[3])
                if xl < rx + 2.0 or xr > rx + rw - 2.0:
                    issues.append(f"{rel_disp}: SVG text {txt!r} ([{xl:.1f},{xr:.1f}]) overflows rect [{rx:.1f},{rx + rw:.1f}]")
    return issues


def validate_site() -> list[str]:
    errors: list[str] = []
    targets: list[tuple[Path, str, str | None]] = []
    for p in PAGES:
        targets.append((WEB_DIR / page_out_path(p[0], "en"), "en", p[0]))
        targets.append((WEB_DIR / page_out_path(p[0], "vi"), "vi", p[0]))
    targets.append((WEB_DIR / "vi.html", "vi", None))

    cache: dict[Path, HtmlAuditParser] = {}
    for fpath, expected_lang, slug in targets:
        if not fpath.is_file():
            errors.append(f"Missing output file: {fpath}")
            continue
        html_text = fpath.read_text(encoding="utf-8")
        p = HtmlAuditParser()
        p.feed(html_text)
        cache[fpath] = p
        rel = str(fpath.relative_to(WEB_DIR))
        if p.html_lang != expected_lang:
            errors.append(f"{rel}: expected lang={expected_lang!r}, got {p.html_lang!r}")
        if not p.has_title:
            errors.append(f"{rel}: missing <title>")
        if not p.has_csp:
            errors.append(f"{rel}: missing Content-Security-Policy")
        if p.unsafe_blank_links:
            errors.append(f"{rel}: unsafe target=_blank links {p.unsafe_blank_links}")
        if p.nested_anchors:
            errors.append(f"{rel}: nested <a> at {p.nested_anchors}")
        if any(0x2600 <= ord(ch) <= 0x27BF or 0x1F300 <= ord(ch) <= 0x1FAFF for ch in html_text):
            errors.append(f"{rel}: raw emoji/dingbat detected")
        if "en" not in p.alternates or "vi" not in p.alternates:
            errors.append(f"{rel}: missing hreflang en/vi")
        if sum(1 for h in p.headings if h == 1) != 1:
            errors.append(f"{rel}: expected exactly 1 <h1>")
        prev = 0
        for lvl in p.headings:
            if prev and lvl > prev + 1:
                errors.append(f"{rel}: skipped heading h{prev} -> h{lvl}")
            prev = lvl
        if slug and slug in EXPECTED_PAGE_IDS:
            miss = EXPECTED_PAGE_IDS[slug] - p.ids
            if miss:
                errors.append(f"{rel}: missing hook IDs {sorted(miss)}")
        stripped = re.sub(r"<(pre|code|textarea|script|style)\b[^>]*>.*?</\1>", "", html_text, flags=re.S)
        if "`" in stripped:
            errors.append(f"{rel}: stray backtick outside code/pre")
        errors.extend(audit_svg_geometry(html_text, rel))

    for fpath, _lang, _slug in targets:
        if fpath not in cache:
            continue
        rel = str(fpath.relative_to(WEB_DIR))
        cur_dir = str(fpath.parent.relative_to(WEB_DIR))
        cur_dir = "" if cur_dir == "." else cur_dir
        for tag, raw in cache[fpath].links:
            if raw.startswith(("http://", "https://", "data:", "mailto:")):
                continue
            path_part, _, frag = raw.partition("#")
            if not path_part:
                tfile = fpath
            else:
                norm = posixpath.normpath(posixpath.join(cur_dir, path_part) if cur_dir else path_part)
                if norm.startswith(".."):
                    errors.append(f"{rel}: escaping {tag} target {raw!r}")
                    continue
                tfile = WEB_DIR / norm
                if not tfile.exists():
                    errors.append(f"{rel}: broken {tag} target {raw!r} -> {norm}")
                    continue
            if frag and tfile.suffix == ".html":
                if tfile not in cache:
                    p2 = HtmlAuditParser()
                    p2.feed(tfile.read_text(encoding="utf-8"))
                    cache[tfile] = p2
                if frag not in cache[tfile].ids:
                    errors.append(f"{rel}: missing #{frag} in {tfile.relative_to(WEB_DIR)}")

    for aux in (
        "search-index.en.js",
        "search-index.vi.js",
        "llms.txt",
        "robots.txt",
        "sitemap.xml",
        "DESIGN.md",
        "assets/lab-borrow.png",
        "assets/lab-xray.png",
        "assets/lab-dst.png",
        "assets/lab-silicon.png",
        "assets/media/omni-rust-launch.mp4",
        "assets/media/omni-rust-launch-poster.jpg",
        "assets/media/omni-rust-demo.mp4",
        "assets/media/omni-rust-demo-poster.jpg",
        "assets/vendor/gsap.min.js",
        "assets/vendor/ScrollTrigger.min.js",
        "assets/vendor/lenis.min.js",
        "assets/scenes/stage.css",
        "assets/scenes/stage.js",
        "assets/scenes/keynote.js",
        "playground-data.js",
        "playground.js",
        "primers.js",
        "tour.js",
        "wiki.js",
        "skills/omni-rust.zip",
        "skills/omni-rust/SKILL.md",
    ):
        if not (WEB_DIR / aux).is_file():
            errors.append(f"Missing asset: web/{aux}")

    if (REPO_ROOT / "DESIGN.md").read_text(encoding="utf-8") != (WEB_DIR / "DESIGN.md").read_text(encoding="utf-8"):
        errors.append("web/DESIGN.md out of sync with root DESIGN.md")

    for style_rel in ("styles.css", "site_src/diagrams.py"):
        if re.search(r"font-family\s*:[^;\n]*\bInter\b", (WEB_DIR / style_rel).read_text(encoding="utf-8")):
            errors.append(f"web/{style_rel} references banned font-family Inter")

    return errors


def main() -> int:
    ap = argparse.ArgumentParser(description="Build and validate the Omni-Rust bilingual web portal.")
    ap.add_argument("--check", action="store_true", help="Validate without regenerating.")
    args = ap.parse_args()
    if not args.check:
        n = write_site()
        print(f"Generated {n} files under {WEB_DIR}")
    errs = validate_site()
    if errs:
        print(f"Validation FAILED ({len(errs)} issues):", file=sys.stderr)
        for e in errs:
            print(f"  - {e}", file=sys.stderr)
        return 1
    print(f"Validation PASSED: {len(PAGES) * 2} bilingual pages + vi.html + search + llms.txt + SVG geometry verified (0 errors).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

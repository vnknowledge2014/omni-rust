"""Safe HTML/SVG rendering helpers with zero raw emojis and inline geometric icons."""
from __future__ import annotations

import html
import re

_INLINE_CODE_RE = re.compile(r"`([^`]+)`")
_BOLD_RE = re.compile(r"\*\*([^*]+)\*\*")

ICONS: dict[str, str] = {
    "crest": (
        '<svg viewBox="0 0 28 28" aria-hidden="true" fill="none">'
        '<polygon points="14,2 25,8.5 25,19.5 14,26 3,19.5 3,8.5" stroke="currentColor" stroke-width="2" fill="var(--accent-soft)"/>'
        '<circle cx="14" cy="14" r="4.2" fill="var(--accent)"/>'
        '<path d="M14 5.5v4M14 18.5v4M6.5 9.8l3.5 2M18 16.2l3.5 2M21.5 9.8l-3.5 2M10 16.2l-3.5 2" stroke="var(--accent)" stroke-width="1.6" stroke-linecap="round"/>'
        "</svg>"
    ),
    "search": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">'
        '<circle cx="9" cy="9" r="5.5"/><path d="m13.5 13.5 4 4"/></svg>'
    ),
    "sun": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">'
        '<circle cx="10" cy="10" r="3.5"/><path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4"/></svg>'
    ),
    "moon": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round">'
        '<path d="M16 12.2A6.5 6.5 0 0 1 7.8 4a6.8 6.8 0 1 0 8.2 8.2Z"/></svg>'
    ),
    "menu": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">'
        '<path d="M3 5.5h14M3 10h14M3 14.5h14"/></svg>'
    ),
    "close": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">'
        '<path d="M5 5l10 10M15 5 5 15"/></svg>'
    ),
    "shield": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round">'
        '<path d="M10 2.2 16.5 5v4.6c0 4-2.8 7-6.5 8.2-3.7-1.2-6.5-4.2-6.5-8.2V5L10 2.2Z"/><path d="m7.2 10 2 2 3.8-4"/></svg>'
    ),
    "cpu": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round">'
        '<rect x="5" y="5" width="10" height="10" rx="2"/><rect x="8" y="8" width="4" height="4"/>'
        '<path d="M8 2.5V5M12 2.5V5M8 15v2.5M12 15v2.5M2.5 8H5M2.5 12H5M15 8h2.5M15 12h2.5"/></svg>'
    ),
    "layers": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round">'
        '<path d="m10 3 7.5 4L10 11 2.5 7 10 3Z"/><path d="m2.5 11 7.5 4 7.5-4M2.5 14.5l7.5 4 7.5-4"/></svg>'
    ),
    "bolt": (
        '<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round">'
        '<path d="M11.2 2.2 4.2 11h5.1l-.5 6.8 7-8.8h-5.1l.5-6.8Z"/></svg>'
    ),
}


def esc(value: str) -> str:
    return html.escape(str(value), quote=True)


def icon(name: str) -> str:
    return ICONS.get(name, ICONS["layers"])


def inline_md(text: str) -> str:
    """Safely escape text and convert inline `code` and **bold** spans."""
    parts: list[str] = []
    pos = 0
    for m in _INLINE_CODE_RE.finditer(text):
        before = esc(text[pos : m.start()])
        before = _BOLD_RE.sub(r"<strong>\1</strong>", before)
        parts.append(before)
        parts.append(f"<code>{esc(m.group(1))}</code>")
        pos = m.end()
    tail = esc(text[pos:])
    tail = _BOLD_RE.sub(r"<strong>\1</strong>", tail)
    parts.append(tail)
    return "".join(parts)


def code_block(code: str, lang: str = "bash", copy_label: str = "Copy") -> str:
    return (
        '<div class="code-wrap">'
        f'<div class="code-head"><span>{esc(lang)}</span>'
        f'<button type="button" class="copy-btn" data-copy>{esc(copy_label)}</button></div>'
        f"<pre><code>{esc(code.strip())}</code></pre></div>"
    )


def callout(title: str, body: str, kind: str = "info") -> str:
    cls = {"ok": "callout callout-ok", "warn": "callout callout-warn"}.get(kind, "callout")
    return f'<aside class="{cls}"><span class="callout-title">{esc(title)}</span><p class="mb-0 mt-0">{inline_md(body)}</p></aside>'


def data_table(headers: list[str], rows: list[list[str]], label: str = "Data table") -> str:
    th = "".join(f'<th scope="col">{inline_md(h)}</th>' for h in headers)
    body_rows = []
    for row in rows:
        tds = []
        for cell in row:
            if cell.strip() == "PASS":
                tds.append('<td><span class="badge badge-ok">PASS</span></td>')
            else:
                tds.append(f"<td>{inline_md(cell)}</td>")
        body_rows.append(f"<tr>{''.join(tds)}</tr>")
    return (
        f'<div class="table-scroll" tabindex="0" role="region" aria-label="{esc(label)}">'
        f'<table><thead><tr>{th}</tr></thead><tbody>{"".join(body_rows)}</tbody></table></div>'
    )


def toggletip(tip_id: str, label: str, body: str) -> str:
    return (
        f'<button type="button" class="gloss-trigger" interestfor="{esc(tip_id)}" '
        f'popovertarget="{esc(tip_id)}" popovertargetaction="show" aria-label="{esc(label)}">?</button>'
        f'<div id="{esc(tip_id)}" popover="hint" class="gloss-pop">{inline_md(body)}</div>'
    )


def render_svg_figure(
    fig_id: str, title: str, desc: str, view_box: str, width: int, height: int, inner: str, caption: str
) -> str:
    t_id = f"{fig_id}-title"
    d_id = f"{fig_id}-desc"
    return (
        f'<figure class="diagram-figure" id="{esc(fig_id)}">'
        '<div class="diagram-scroll">'
        f'<svg viewBox="{esc(view_box)}" width="{width}" height="{height}" role="img" '
        f'aria-labelledby="{esc(t_id)} {esc(d_id)}" xmlns="http://www.w3.org/2000/svg" '
        'font-family="Geist, Plus Jakarta Sans, system-ui, sans-serif">'
        f'<title id="{esc(t_id)}">{esc(title)}</title>'
        f'<desc id="{esc(d_id)}">{esc(desc)}</desc>'
        f"{inner}"
        "</svg></div>"
        f"<figcaption>{esc(caption)}</figcaption></figure>"
    )

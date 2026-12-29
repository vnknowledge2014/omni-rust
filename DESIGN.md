# DESIGN.md — Omni-Rust Bilingual Portal & Design System

Canonical visual, typographic, component, and accessibility specification for the Omni-Rust GitHub Pages Portal (`web/`), aligned with [`VoltAgent/awesome-design-md`](https://github.com/VoltAgent/awesome-design-md), `taste-skill`, `diagram-design`, and Modern Web Guidance baselines.

---

## 1. Visual Theme & Atmosphere

- **Design Archetype:** **Precision Architectural Monolith** — calm systems-engineering workbench inspired by Rust-forge clarity and GraphProtocol's drafting precision.
- **Atmosphere:** High-craft engineering reference. Crisp `1px` hairline structural borders, calibrated monospace telemetry, editorial orthogonal SVG diagrams, and tonal surface stepping instead of decorative neon glows or gradient AI tropes.
- **Bilingual Support:** English (`en`, root `/`) and Vietnamese (`vi`, `/vi/`) share identical spacing grids, asymmetric proportions, and strict diacritic-safe line-height (`1.68` body, `1.14` display).

---

## 2. Color Palette & Roles

All neutrals use cool architectural Zinc/Carbon steps mixed in `oklab`. **Purple/violet (`#6366F1`..`#A855F7`), pure `#000000`, and neon cyan (`#00FFFF`) are strictly banned.**

### Dark Mode (Obsidian Forge — System Dark)

| Role | Hex / Value | Usage | Contrast vs Base |
|---|---|---|---|
| `--bg` | `#09090B` | Main page canvas (`color-scheme: dark`) | — |
| `--surface` | `#111216` | Elevated console, Bento modules, panels | — |
| `--surface-alt` | `#181A20` | Recessed code wells, table headers, tracks | — |
| `--text` | `#F4F4F5` | Headings, body copy, metric readouts | `17.9:1` on `#09090B` (AAA) |
| `--muted` | `#A1A1AA` | Subtitles, metadata, secondary nav items | `7.9:1` on `#09090B` (AAA) |
| `--accent` | `#FB923C` | Calibrated Rust-Forge Copper highlights & active borders | `9.3:1` on `#09090B` (AAA) |
| `--accent-ink` | `#271103` | Solid CTA button text on `--accent` | `8.7:1` on `#FB923C` (AAA) |
| `--border` | `rgba(255, 255, 255, 0.11)` | Structural dividers and cell frames | — |
| `--border-refract` | `rgba(255, 255, 255, 0.09)` | `1px` `inset` specular top rim | — |

### Light Mode (Architectural Drafting Paper — System Light)

| Role | Hex / Value | Usage | Contrast vs Base |
|---|---|---|---|
| `--bg` | `#FAFAFA` | Daylight architectural drafting canvas | — |
| `--surface` | `#FFFFFF` | Bento cells, inspector panels, sidebar cards | — |
| `--surface-alt` | `#F4F4F5` | Secondary tiles, pill tracks, table stripes | — |
| `--text` | `#18181B` | Primary headings & body copy | `16.8:1` on `#FAFAFA` (AAA) |
| `--muted` | `#52525B` | Subtitles, timestamps, captions | `6.8:1` on `#FAFAFA` (AAA) |
| `--accent` | `#C2410C` | Calibrated Rust-Forge Copper links, focus rings, CTAs | `5.1:1` on `#FFFFFF` (AA+) |
| `--accent-ink` | `#FFFFFF` | Primary button label on `#C2410C` | `5.2:1` on `#C2410C` (AA+) |
| `--border` | `#E4E4E7` | Crisp architectural borders | — |

### Semantic Status Tokens

- `--ok`: `#15803D` (light) / `#4ADE80` (dark)
- `--warn`: `#B45309` (light) / `#FBBF24` (dark)
- `--danger`: `#B91C1C` (light) / `#F87171` (dark)

---

## 3. Typography Rules

- **Sans / Display Stack (Bans `Inter` explicitly):**
  `"Geist", "Plus Jakarta Sans", "Outfit", -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif`
- **Monospace / Telemetry Stack:**
  `"Geist Mono", "JetBrains Mono", ui-monospace, "SFMono-Regular", Menlo, Monaco, Consolas, monospace`
- **Numeric Discipline:** `font-variant-numeric: tabular-nums` is enforced on all KPI metrics, token counts, latencies, rule IDs, versions, and audit tables.
- **Fluid Scale & Measure:** Display `h1` `clamp(2.05rem, 1.4rem + 2.3vw, 3.05rem)` (`line-height: 1.12`), section `h2` `clamp(1.36rem, 1.16rem + 0.65vw, 1.78rem)`, prose `max-inline-size: 68ch`, `text-wrap: balance` on headings and `text-wrap: pretty` on paragraphs. Fixed height on text-bearing controls is forbidden; use `min-block-size`.

---

## 4. Component Stylings

- **Liquid-Glass Topbar (`.topbar`):** Sticky `62px` header using `backdrop-filter: blur(16px)`, `color-mix(in oklab, var(--bg) 84%, transparent)`, geometric crest SVG, `/` / `Ctrl+K` live search popover, EN/VI switcher, `DESIGN.md` link, and two-state system/override light/dark toggle (`meta[name="color-scheme"]` + FOUC-free inline script).
- **Asymmetric Split Architectural Hero (`.hero-split`):** Left `1.15fr` manifesto with dual CTAs and 4-column hairline telemetry strip; Right `0.85fr` Obsidian **Omni-Rust Console** preview card showing live CAL, DST, `llvm-mca`, and W3C VC receipt telemetry.
- **Asymmetric Bento 2.0 Grid (`.bento-grid`):** 12-column mosaic (`8 + 4` and `4 + 8` spans on desktop; single-column stack on `<= 960px`).
- **Native `<dialog>` Scroll-Snap Mobile Drawer:** Modal top-layer sheet (`100svh`), horizontal scroll-snap swipe gesture, `IntersectionObserver` state tracking, `@supports (animation-timeline: scroll())` backdrop fade, and JS fallback for older engines.
- **Glossary Toggletips (`popover="hint"`):** `interestfor` + `popovertarget` with `popovertargetaction="show"`, `role="tooltip"` / `aria-expanded` sync, `beforetoggle` Safari fallback switching to `popover="auto"`, and `@supports (position-area: block-start)` anchor positioning.
- **Editorial Diagrams (`diagram-design`):** Strict `4px` grid, orthogonal connectors drawn underneath entity rects, opaque edge-label masks, `<title>` + `<desc>` + `aria-labelledby`, zero text overflow verified by `web/build_site.py --check`.
- **Interactive Modules:** 8-Axis Constraint Router Calculator (`home`), 4-Ring & 12-Crate Explorer (`architecture`), 4 Visual Primers (`primers.js`), 8-Lesson Tour Sandbox (`tour.js`), Deep-Wiki Knowledge Graph (`wiki.js`), and AI Agent Skill Download Hub (`agents/agent-skill.html`).

---

## 5. Layout Principles

- Outer shell `max-inline-size: 1460px` centered workspace.
- Docs 3-zone grid: `268px` sticky left sidebar (`calc(100svh - 62px)`), fluid center reading lane (`min(100%, 920px)`), and `220px` sticky right `On This Page` rail.
- Viewport safety: strictly `min-block-size: 100svh` and `100%` inline sizing (no `100vh`/`100vw`). `scrollbar-gutter: stable`.

---

## 6. Depth & Elevation

- Dark mode: luminance stepping (`#09090B` → `#111216` → `#181A20`) + `1px` specular inner top rim.
- Light mode: subtle ambient elevation (`0 1px 2px rgba(24,24,27,0.05), 0 8px 24px -10px rgba(24,24,27,0.08)`).

---

## 7. Do's and Don'ts

| Do | Don't |
|---|---|
| Use **1** primary accent (`#C2410C` / `#FB923C`) + Zinc neutrals | Never use purple/indigo neon glows, multi-color card gradients, or `#000000` voids |
| Use `"Geist"` / `"Plus Jakarta Sans"` / `"JetBrains Mono"` + `tabular-nums` | Never declare `Inter` in CSS or SVG |
| Use inline `<svg aria-hidden="true">` geometric icons | Never render raw Unicode emojis or dingbats in UI chrome or content |
| Animate only `transform` and `opacity` inside `prefers-reduced-motion: no-preference` | Never animate layout properties or `scrollbar-color` |
| Enforce static CSP + `rel="noopener noreferrer"` + `esc()` DOM sanitization | Never embed unescaped dynamic HTML or third-party CDN scripts |

---

## 8. Responsive Behavior

- `> 1240px`: Full 3-column docs workspace; Home Bento `8 / 4` and `4 / 8`.
- `<= 1240px`: Right TOC collapses inline above content.
- `<= 960px`: Left sidebar switches to modal `<dialog>` scroll-snap drawer; Hero and Bento stack single-column.
- `<= 480px` & `320px`: Zero horizontal overflow; `@media (pointer: coarse)` expands targets to `min-block-size: 44px`.

---

## 9. Agent Prompt Guide

When updating `web/`, follow `DESIGN.md` ("Precision Architectural Monolith" with Rust-Forge Copper `#C2410C` / `#FB923C`, Zinc surfaces, `Geist` / `JetBrains Mono`, zero `Inter`, zero emojis, static CSP, `light-dark()` + `meta[name="color-scheme"]`, orthogonal SVGs), then validate every edit with `python3 web/build_site.py && python3 web/build_site.py --check`.

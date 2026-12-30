# DESIGN.md — Omni-Rust

## Overview
Bilingual EN/VI portal fusing a `type-only-statement` landing page (Epilogue, seed `894678834`) with a dense `Data terminal` 6-lab Playground (Public Sans, seed `942021605`).

## Colors
- Light: canvas `#ffffff`, surface `#f5f5f5`, sunk `#c5c5c5`, ink `#000000`, ink-2 `#262626`, muted `#525252`, accent `#b83a0d`, link `#1f4f8f`, ok `#15803d`, warn `#92400e`, field-mint `#a7ff9c`, field-orange `#ff6831`.
- Dark: canvas `#0b0b0d`, surface `#131217`, sunk `#171719`, ink `#f4f4f5`, ink-2 `#d4d4d8`, muted `#a1a1aa`, accent `#ff7a47`, link `#7eb0f5`, ok `#44a282`, warn `#d9a441`, danger `#f27c90`.

## Typography
- Landing and docs: Epilogue (`400`, `500`, `700`, `900`). Playground: Public Sans (`400`, `500`, `600`, `700`).
- Code blocks use system `ui-monospace` strictly in `<code>` and `<pre>`. Numerals use `tabular-nums`.
- Five steps: `13.5px`, `17px`, `22px`, `44px`, display `clamp(3.6rem, 13.8vw, 13.2rem)`.

## Layout
- 4px grid, symmetric margins (`24px` desktop, `20px` phone).
- Landing spans 7 full-bleed sections; docs use `268px / 1fr / 220px`; Playground uses dense `data-ui` (`24px` gaps, `>= 44px` mobile taps).

## Elevation & Depth
- Flat tonal stepping (`canvas -> surface -> field`), zero resting shadows, blurs, or gradients.
- Only modal `<dialog>` overlays cast shadow. Playground panels use whisper borders (`#26262a` dark, `#e4e4e7` light).

## Shapes
- Buttons `0px` landing / `6px` Playground and docs; slabs `0px` / `data-ui` panels `6px`; status pills `999px`.

## Components
- Cinema hero with 27s 1080p launch commercial + modal lightbox theater, sticky GSAP scroll-reveal keynote stage (`hold: 2.2`, `phone: rest`), 34s 6-chapter feature demo theater, editable intent input (`data-ui`), timing bar, 4 flat-slab screenshots, 50/50 split, crate sentence, CTA band, cropped-wordmark footer.

## Motion & Game-Feel
- Self-hosted GSAP 3.15 + ScrollTrigger + Lenis 1.3.26 (`prefers-reduced-motion` safe): sticky keynote frame expansion, scroll-linked wordmark scale, `IntersectionObserver` section entrances (`18px` rise, `180ms` ease-out). `transform`/`opacity` only.

## Do's and Don'ts
- Do: `<= 2`-line headings, body `>= 16px`, contrast `>= 4.5:1`, inline SVG icons only.
- Don't: eyebrow kickers, `01/02/03`, `<hr>`, gradients, emojis, glow, or mono outside code.

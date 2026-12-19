---
name: sculta-doc
description: Author, lint, preview, and export deterministic decks, technical briefs, and A1 posters in milliseconds using Sculta-Doc (pure-Rust Typst 0.15 + @sculta/doc:0.1.0 + Frame-tree structural linter + 4-tool MCP server).
---

# Sculta-Doc — Deterministic Document & Deck Skill

`sculta-doc` embeds pure-Rust Typst with curated open fonts (`IBM Plex Sans`, `IBM Plex Serif`, `JetBrains Mono`), the `@sculta/doc:0.1.0` semantic stdlib, a zero-ML Frame-tree structural linter, and copy-on-write rollback (`strict: true`).

## 1. Fast 1-Turn Workflow

1. **Fetch copy-ready patterns once (optional):** MCP `inspect({ topic: "recipes" })` or CLI `sculta-doc spec`.
2. **Author the full document once** importing `#import "@sculta/doc:0.1.0": *`.
3. **Compile, lint, and export proof in one call:**
   - MCP: `eval({ code: "...", out: ["output.pdf", "proof_grid.png"], pages: "grid", strict: true })`
   - CLI: `sculta-doc eval ./doc.typ --out ./output.pdf --out ./proof_grid.png --pages grid`
4. **Inspect `proof_grid.png` and any lint diagnostics**, fix until `ok: true, errors: 0, warnings: 0`.
5. **Finalized immutable builds:** set `version: "1.0.0", status: "final", date: "YYYY-MM-DD"` in `#doc-setup`, run `tx({ action: "finalize" })` or `sculta-doc finalize ./doc.typ`, then export.

## 2. Formats & Usable Safe-Area Budgets

| Format | Dimensions | Default Margin | Default Body | Floor | Usable Body |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `deck-16x9` | `960 × 540 pt` | `36 pt` | `13.5 pt` | `11 pt` | `888 × 365 pt` (`30.5pt` footer reserved, ~4–5 bullets/card) |
| `deck-4x3` | `800 × 600 pt` | `36 pt` | `13.5 pt` | `11 pt` | `728 × 425 pt` (`30.5pt` footer reserved) |
| `letter` | `612 × 792 pt` | `48 pt` | `10.5 pt` | `8.5 pt` | `516 × 670 pt` (`26pt` running footer reserved) |
| `a4` | `595 × 842 pt` | `48 pt` | `10.5 pt` | `8.5 pt` | `499 × 719 pt` (`26pt` running footer reserved) |
| `poster-a1` | `1684 × 2384 pt` | `56 pt` | `19 pt` | `14 pt` | `1571 × 2271 pt` (`single_sheet: true`) |

Themes (all WCAG AA `>= 4.5:1`): `slate-light`, `slate-dark`, `editorial-light`, `midnight-dark`.

## 3. Core `@sculta/doc:0.1.0` Primitives

- `#doc-setup(format:, theme:, min_font: auto, body_font: auto, safe_margin: auto, version:, status:, date:, single_sheet: auto, footer: none)[body]`
- `#doc-header(kicker:, title:, subtitle:, meta:, tag:, id:)`
- `#cover-slide(kicker:, title:, subtitle:, meta:, tag:, highlights: (), aside: none, page-num: true, id:)`
- `#slide(kicker:, title:, subtitle:, footer: auto, page-num: true, id:)[body]` — owns exactly 1 physical page.
- `#section-page(title:, subtitle:, kicker:, id:)`
- `#cols(gutter: 18pt, widths: auto, id:)[left][right]` — ratios auto-convert to `fr` so gutters never clip.
- `#grid(columns: 2, gutter: 14pt, row-gutter: 14pt, equal-height: auto)[...]` / `#stack(gap: 12pt)[...]`
- `#card(title:, density: "normal"|"compact", height: auto, accent: none, variant: "panel"|"flat"|"hero", id:)[body]`
- `#metric(value, label:, delta: none, tone: "accent", variant: "panel"|"hero", height: auto, id:)`
- `#badge(label, tone: "accent"|"success"|"warn"|"danger"|"neutral"|"hero", id:)`
- `#bar-chart(items: ((label:, value:, display:, pct:, tone:),), title:, unit:, id:)`
- `#timeline(items: ((date:, title:, detail:, tone:),), id:)`
- `#callout(tone: "info"|"warn"|"danger"|"success", title:, variant: "panel"|"hero", id:)[body]`
- `#table-clean(columns: auto, headers: (), rows: (), align: auto, variant: "minimal"|"boxed", highlight-col: none, id:)`
- `#comparison(left-title:, right-title:)[left][right]`
- `#figure-ref(path, caption:, fit: "contain", width: 100%, height: auto, frame: false, id:)`

## 4. Visual Craft & Common Pitfalls

- Always use `@sculta/doc:0.1.0` structural primitives (`#doc-header`, `#cover-slide`, `#slide`, `#card`, `#metric`, `#table-clean`) instead of hand-rolling custom headers or cards.
- Target 75–85% vertical slide fill: give `#cover-slide` 3 substantive `highlights` (value + 4–7 word label) or an `aside`, and anchor bottom-light slides with a full-width `#callout(variant: "hero")` or `#timeline`.
- For 2-page `letter` briefs, budget ~450–550 words (`#doc-header` + `#callout` + 2–3 compact tables/figures) to avoid `PAGE_COUNT_MISMATCH` repair loops.
- Prefer 1–2 restrained focal zones per slide over many small boxed fragments; percentage `#bar-chart`s auto-scale to `100%` when `max-val` is omitted (or pass `max-val: 100`), and `#grid(equal-height: auto)` auto-disables past 2 nesting levels (`equal-height: false` opts out explicitly).
- Code blocks and inline `#raw` default to AA-safe monochrome (`set raw(theme: none)`), dark-on-dark inside `variant: "hero"`, and automatically clamp to `>= min_font` floor (explicit smaller raw sizes are clamped up).
- Never override `par(leading)` below `0.65em` or `stack(gap)` below `6pt` on body text (triggers vertical font-box `COLLISION`); keep embedded SVGs wide enough that labels stay legible (`>= 240pt` on briefs, `>= 320pt` on decks).
- In markup (`[...]`), write single `\$2.4M`; inside quoted strings (`"..."`, e.g., `#metric("$2.4M")` or table cells), write plain `"$2.4M"` with **no backslash** (never `"\\$2.4M"`).
- On dark themes (`slate-dark`, `midnight-dark`), prefer dark-theme SVG/PNG variants (`*_dark.svg`) or wrap light assets with `frame: true`.
- Never shrink text below the format floor to dodge `OVERFLOW`; tighten copy or split onto a new `#slide`.
- External `@preview/*` packages are disabled in closed-world mode.

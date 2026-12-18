---
name: sculta-doc-migrate
description: Onboard legacy documents and slide decks (.pptx, .docx, .pdf, .indd exports, .md, .html, .tex) into clean, deterministic native @sculta/doc:0.1.0 Typst format with an adaptive requirements interview, semantic layout mapping, and zero-ML verification. Never use for lossless Office/PDF round-tripping; use whenever a user wants to modernize or convert existing files into sculta-doc.
---

# `sculta-doc-migrate`: Legacy Document Onboarding Workflow

Convert legacy slide decks, documents, and web exports into clean, deterministic, version-controlled `@sculta/doc:0.1.0` Typst source (`*.typ`) that passes `sculta-doc`'s zero-ML Frame-tree linter (`OVERFLOW`, `COLLISION`, `CONTRAST`, `TYPOGRAPHY`, `ALIGNMENT`, `ASSET_INTEGRITY`, `REPRODUCIBILITY`).

> **Scope Boundary:** `sculta-doc` intentionally amputates legacy binary format round-tripping (`.pptx`, `.docx`, `.indd`). The source of truth is native `@sculta/doc:0.1.0` Typst code, never mutated Office XML. If a human requires an editable Office file round-trip, use `deckcraft` / `wordcraft` / `designcraft` instead.

---

## Phase 1 — Source Intake & Read-Only Content Inventory

Inspect the legacy input read-only without modifying the original file, and extract reusable visual assets into `<workspace>/assets/`:

| Legacy Format | Deterministic Intake Recipe |
| :--- | :--- |
| **`.pptx`** | Unzip (`unzip -l`, `ppt/slides/slide*.xml`, `ppt/media/*`), extract embedded PNG/JPEG/SVG images into `assets/`, and dump slide titles, body bullets, tables, and speaker notes in slide order (or inspect via `deckcraft-cli info` if installed). |
| **`.docx` / `.odt`** | Extract headings, sections, tables, callouts, and `word/media/*` (`unzip`, `pandoc`, or `wordcraft-cli`). Preserve exact numbers, citations, and hierarchy. |
| **`.pdf` / InDesign PDF** | Run `pdftotext -layout` (`poppler-utils`) to capture reading order and `pdfimages -png` to extract embedded raster figures into `assets/`. |
| **`.md` / `.html` / `.tex`** | Read source directly; extract any referenced local images into `assets/`, flag remote URLs or LaTeX/TikZ diagrams that should be re-created cleanly as `sculta-2d` SVG + `.sculta-meta.json` or native `#table-clean`. |

Build a concise inventory before talking to the user:
- Total pages/slides, detected dense walls of text, low-res raster images (`< 96 DPI` for decks, `< 144 DPI` for print), and brand colors if recognizable.

---

## Phase 2 — Adaptive Agentic Requirements Interview

Before writing Typst code, ask **one or two crisp, structured rounds** of clarifying questions to align on intent instead of guessing silently. Skip questions already answered by the user's prompt.

Cover these five axes:
1. **Target Format & Venue:** Slide deck (`deck-16x9` or `deck-4x3`), printable report/brief (`letter` or `a4`), or large poster (`poster-a1`)?
2. **Content Fidelity vs. Tightening Freedom:** Preserve wording nearly verbatim, or tighten dense legacy slides into scannable headlines, metrics, and split slides (`>= 18%` whitespace)?
3. **Theme & Typography:** `slate-light` or `slate-dark`? Keep bundled `IBM Plex Sans` (or `IBM Plex Serif` for editorial briefs) + `JetBrains Mono` for code, or override?
4. **Embedded Diagrams & Legacy Media Policy:** Keep extracted photos/charts as `#figure-ref`, drop low-DPI screenshots (`< 48 DPI`), or mark blurry raster diagrams for clean `sculta-2d` / SVG regeneration with `.sculta-meta.json` sidecars?
5. **Lifecycle & Determinism Lock:** Active editable `"draft"` (mutable `#datetime.today()` / `--date`), or `"final"` release requiring a pinned `version` + `date: "YYYY-MM-DD"` locked via `sculta-doc finalize` (`.sculta-lock.json`)?

---

## Phase 3 — Semantic Mapping to `@sculta/doc:0.1.0`

Translate the inventoried structure into `@sculta/doc:0.1.0` semantic primitives — never replicate arbitrary raw pixel positioning (`#place`) when a semantic container fits:

```typst
#import "@sculta/doc:0.1.0": *

#doc-setup(
  format: "deck-16x9",
  theme: "slate-light",
  min_font: 11pt,
  version: "0.1.0",
  status: "draft",
)[
  // Converted content here
]
```

**Mapping Cheatsheet:**
- Title slide / chapter divider -> `#section-page(title:, subtitle:, id:)`
- Standard slide -> `#slide(title:, kicker:, id:)[...]`
- Multi-column slide or text+figure split -> `#cols(gutter: 18pt, widths: (55%, 45%))[...][...]`
- Card grids (2x2, 3-up) -> `#grid(columns: 2, gutter: 14pt)[#card(...)[...]]`
- Hero KPI callouts -> `#metric(value, label:, id:)`
- Before/After or Pros/Cons -> `#comparison(left-title:, right-title:)[...][...]`
- Highlighted takeaway / risk banner -> `#callout(tone: "info"|"warn"|"danger"|"success", title:)[...]`
- Structured tabular data -> `#table-clean(headers: (...), rows: (...), id:)`
- Extracted figures & `Sculta-*` diagrams -> `#figure-ref("assets/...", caption:, fit: "contain", id:)`

**Anti-Slop Restructuring Rules for Legacy Decks:**
- If a legacy slide has `< 18%` whitespace or `> 6` bullets, **split into 2 slides** (unless the user explicitly demanded 1:1 slide count, in which case use `cols`/`grid` and `card(density: "compact")` while still honoring the `11pt` deck font floor).
- Give important containers explicit `id`s (e.g., `id: "kpi_rev"`, `id: "arch_fig"`) so downstream `.sculta-meta.json` anchors and lint errors pinpoint them cleanly.

---

## Phase 4 — Closed-Loop Verification & Finalization

1. **Deterministic Compile + Lint (Strict Mode):**
   - CLI: `sculta-doc eval deck.typ --root <workspace>` (exits `0` only with zero lint errors; exits `3` if overflow, collision, contrast, asset distortion/clashes, or reproducibility checks fail).
   - MCP: run `sculta-doc mcp --root <workspace>` and call `eval(code=..., strict=true, out=["preview.png"], pages="grid")`.
2. **Resolve Diagnostics Until Silent-When-Clean:**
   - Aim for `errors: 0, warnings: 0` (check dark/light theme clashes from `.sculta-meta.json`, DPI warnings on extracted legacy JPEGs/PNGs, edge alignment jitter, and whitespace density warnings).
3. **Visual Spot-Check:**
   - Inspect the contact-sheet `grid` PNG (or `pages="1-4"`) to confirm narrative rhythm and readability.
4. **Export & Optional Version Lock:**
   - Export deliverables: `sculta-doc export deck.typ --out deck.pdf --out slide_{n}.svg`.
   - If the user chose a finalized milestone, set `status: "final"` and `date: "YYYY-MM-DD"` in `#doc-setup` and lock it:
     - CLI: `sculta-doc finalize deck.typ`
     - MCP: `tx(action="finalize")`
   - Verify byte-identical PDF regeneration and hand the user `deck.typ`, exported artifacts, `.sculta-meta.json`, and (if finalized) `.sculta-lock.json`.

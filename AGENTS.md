# `sculta-doc` Repository Instructions

Stage 1 (`Sculta-Doc`) pure-Rust Typst document/deck compiler, CoW transaction host, and 4-tool MCP server (`AGPL-3.0-only`).

## Invariants & Scope Boundaries

- **4-Tool MCP Budget:** Exactly 4 tools (`eval`, `inspect`, `tx`, `export`) totaling `<= 950` schema tokens (`tx` supports `checkpoint|rollback|undo|reset|finalize`; run `sculta-doc mcp --root <DIR>` or `SCULTA_DOC_ROOT` to expose local `.typ` / `#figure-ref` assets and lockfile safely).
- **Embedded Typst + `@sculta/doc:0.1.0`:** Uses `typst 0.15.1` + `typst-assets` + bundled OFL-1.1 static fonts (`IBM Plex Sans`, `IBM Plex Serif`, `JetBrains Mono`) and virtually serves `@sculta/doc:0.1.0` from `stdlib/sculta-doc.typ`. Network package fetches remain disabled.
- **Exit Codes:** `0` clean, `1` eval/Typst error, `2` CLI/IO error, `3` strict lint failure.
- **Version-Locked Determinism:** Drafts allow mutable dates (`--date` / `#datetime.today()`); finalized milestones (`status: "final"`, pinned `version` + `date`, locked via `sculta-doc finalize` / `tx(action="finalize")`) enforce `<doc>.sculta-lock.json` immutability and byte-identical PDF/SVG/PNG rebuilds.
- **Explicit Amputations:** No `.pptx`/`.docx`/`.indd` round-trip import in the binary (use companion `skills/sculta-doc-migrate/SKILL.md` for agentic re-authoring into native `@sculta/doc:0.1.0`), no bespoke editorial art canvas, no timeline animation (`Sculta-Motion`), and `.pptx` emission deferred past Stage 1.

## Verification Gate

```bash
nix develop --command sh -c 'cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test'
```

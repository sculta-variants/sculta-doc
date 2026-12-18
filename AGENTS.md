# `sculta-doc` Repository Instructions

Stage 1 (`Sculta-Doc`) pure-Rust Typst document/deck compiler, CoW transaction host, and 4-tool MCP server (`AGPL-3.0-only`).

## Invariants & Scope Boundaries

- **4-Tool MCP Budget:** Exactly 4 tools (`eval`, `inspect`, `tx`, `export`) totaling `<= 950` schema tokens.
- **Embedded Typst + `@sculta/doc:0.1.0`:** Uses `typst 0.15.1` + `typst-assets` embedded fonts and virtually serves `@sculta/doc:0.1.0` from `stdlib/sculta-doc.typ`.
- **Exit Codes:** `0` clean, `1` eval/Typst error, `2` CLI/IO error, `3` strict lint failure.
- **Explicit Amputations:** No `.pptx`/`.docx`/`.indd` round-trip import, no bespoke editorial art canvas, no timeline animation (`Sculta-Motion`).

## Verification Gate

```bash
nix develop --command sh -c 'cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test'
```

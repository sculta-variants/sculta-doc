# `sculta-doc`

**Stage 1 / 1.5.4 (Provisionally Closed)** for the [Sculta Variants](https://github.com/sculta-variants/sculta-variants) suite: pure-Rust Typst (`0.15.1`) host + `@sculta/doc:0.1.0` semantic stdlib + bundled OFL-1.1 open fonts (`IBM Plex Sans`, `IBM Plex Serif`, `JetBrains Mono`) + CoW `tx` & `.sculta-lock.json` reproducibility + 4-tool MCP server (`595` measured schema tokens, `<=950` budget) + PDF/SVG/PNG/contact-sheet export with `.sculta-meta.json` sidecars.

## CLI Subcommands

```bash
sculta-doc eval <file|-> [--root <dir>] [--date YYYY-MM-DD] [--lock <path>] [--strict|--no-strict] [--no-lint] [--expected-pages <n>] [--out <path> [--out <path> ...]] [--pages <spec>] [--size <px>] [--json]
sculta-doc inspect [file|-] [--root <dir>] [--date YYYY-MM-DD] [--lock <path>] [--lint] [--page <n>] [--target <id>] [--topic <name>] [--json]
sculta-doc export <file|-> --out <path> [--out <path> ...] [--root <dir>] [--date YYYY-MM-DD] [--lock <path>] [--pages <spec>] [--size <px>] [--no-meta]
sculta-doc finalize <file> [--root <dir>] [--version <ver>] [--date YYYY-MM-DD] [--lock <path>] [--json]
sculta-doc mcp [--stdio] [--root <dir>]   # or SCULTA_DOC_ROOT=<dir>
sculta-doc spec [--topic <name>] [--json]
sculta-doc bench <suite.json> [--out <report.json>]
```

Repeat `--out` for each output. For example, export a PDF and a PNG contact sheet
in one command.

```bash
sculta-doc export deck.typ --out deck.pdf --out deck.png --pages grid
```

For a fixed-length deck, `sculta-doc eval deck.typ --expected-pages 3 --out deck.pdf`
requires exactly three compiled pages. A mismatch reports `PAGE_COUNT_MISMATCH`
and exits `3` before writing any artifacts.

Strict lint checks that each `slide` or `section-page` occupies one physical page.
Ordinary Typst content outside those scopes can flow across pages. CLI and MCP
`export` validate the document against its current inputs before writing. For an
intentional draft proof, use `eval --no-strict --out proof.png` on the CLI or
`eval` with `strict: false` and `out` over MCP.

See [lessons from the lab-update deck](docs/lab-update-trial.md) for an example of
using strict lint, checking the expected page count, and reviewing the exports.

## Legacy Document Onboarding

To migrate existing `.pptx`, `.docx`, `.pdf`, `.md`, or `.html` files into native deterministic `@sculta/doc:0.1.0` syntax without polluting the binary with lossy round-trippers, load [`skills/sculta-doc-migrate/SKILL.md`](./skills/sculta-doc-migrate/SKILL.md).

## Standardized Exit Codes

- `0` — Success (warnings allowed)
- `1` — Typst syntax, evaluation, or domain kernel failure (auto-rolled back when `strict=true`)
- `2` — CLI usage, missing input file, or filesystem I/O error
- `3` — Strict structural lint failure (auto-rolled back when `strict=true`)

## Verification

```bash
nix develop --command sh -c 'cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test'
```

## License

Licensed under [AGPL-3.0-only](./LICENSE).

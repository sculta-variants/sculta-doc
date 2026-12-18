# `sculta-doc`

**Stage 1 Quick Win** for the [Sculta Variants](https://github.com/sculta-variants/sculta-variants) suite: pure-Rust Typst (`0.15.1`) host + `@sculta/doc:0.1.0` semantic stdlib + bundled OFL-1.1 open fonts (`IBM Plex Sans`, `IBM Plex Serif`, `JetBrains Mono`) + CoW `tx` & `.sculta-lock.json` reproducibility + 4-tool MCP server (`<950` schema tokens) + PDF/SVG/PNG/contact-sheet export with `.sculta-meta.json` sidecars.

## CLI Subcommands

```bash
sculta-doc eval <file|-> [--root <dir>] [--date YYYY-MM-DD] [--lock <path>] [--no-strict] [--no-lint] [--out <path>...] [--pages <spec>] [--size <px>] [--json]
sculta-doc inspect [file|-] [--root <dir>] [--date YYYY-MM-DD] [--lock <path>] [--lint] [--page <n>] [--target <id>] [--topic <name>] [--json]
sculta-doc export <file|-> --out <path>... [--root <dir>] [--date YYYY-MM-DD] [--lock <path>] [--pages <spec>] [--size <px>] [--no-meta]
sculta-doc finalize <file> [--root <dir>] [--version <ver>] [--date YYYY-MM-DD] [--lock <path>] [--json]
sculta-doc mcp [--stdio] [--root <dir>]   # or SCULTA_DOC_ROOT=<dir>
sculta-doc bench <suite.json> [--out <report.json>]
```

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

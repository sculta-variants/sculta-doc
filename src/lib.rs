//! `Sculta-Doc`: pure-Rust Typst + Frame-tree structural linter for decks,
//! technical briefs, and posters.
//!
//! Stage 1 deliverable specified in `docs/01-sculta-doc-brief.md`.

pub mod bench;
pub mod frame;
pub mod lint;
pub mod mcp;
pub mod render;
pub mod session;
pub mod world;

pub use sculta_core::{lint as core_lint, mcp as core_mcp, meta, proof, tx};

/// Canonical CLI/MCP tool name.
pub const TOOL_NAME: &str = "sculta-doc";

/// Total schema token budget across the four MCP tools (`docs/01-sculta-doc-brief.md` §3).
pub const SCHEMA_TOKEN_BUDGET: usize = 950;

/// Uniform CLI subcommands specified in `docs/00-suite-charter.md` §4.2.
pub const SUBCOMMANDS: [&str; 5] = ["eval", "inspect", "export", "mcp", "bench"];

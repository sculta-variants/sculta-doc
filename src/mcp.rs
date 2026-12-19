//! 4-tool stdio MCP server implementation for `sculta-doc` (`<= 950` schema tokens).

use std::path::PathBuf;

use sculta_core::mcp::{ExitCode, McpBackend, ToolCallResult, ToolDef};
use sculta_core::proof::DEFAULT_PROOF_SIZE_PX;
use sculta_core::tx::TxAction;
use serde_json::{Value, json};

use crate::TOOL_NAME;
use crate::session::{DocSession, EvalRequest, ExportRequest, InspectRequest};

/// MCP server wrapper around [`DocSession`].
pub struct ScultaDocMcp {
    session: DocSession,
}

impl Default for ScultaDocMcp {
    fn default() -> Self {
        Self::new()
    }
}

impl ScultaDocMcp {
    /// Creates a new `ScultaDocMcp` server instance with no workspace root jail.
    #[must_use]
    pub fn new() -> Self {
        Self::with_root(None)
    }

    /// Creates a new `ScultaDocMcp` server scoped to `root_dir` for local `.typ` and asset paths.
    #[must_use]
    pub fn with_root(root_dir: Option<PathBuf>) -> Self {
        Self {
            session: DocSession::with_root(root_dir),
        }
    }
}

impl McpBackend for ScultaDocMcp {
    fn server_name(&self) -> &str {
        TOOL_NAME
    }

    fn server_version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn tools(&self) -> Vec<ToolDef> {
        vec![
            ToolDef {
                name: "eval",
                description: String::from(
                    "Compile Typst + @sculta/doc:0.1.0, lint, optionally export (.png returns inline proof).",
                ),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "code": { "type": "string" },
                        "strict": { "type": "boolean" },
                        "lint": { "type": "boolean" },
                        "out": { "type": "array", "items": { "type": "string" } },
                        "pages": { "type": "string" },
                        "size": { "type": "integer" },
                        "date": { "type": "string" }
                    },
                    "required": ["code"]
                }),
            },
            ToolDef {
                name: "inspect",
                description: String::from(
                    "Query active document metrics/lints or lazy @sculta/doc topic reference.",
                ),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "lint": { "type": "boolean" },
                        "page": { "type": "integer" },
                        "target": { "type": "string" },
                        "topic": {
                            "type": "string",
                            "enum": ["recipes", "primitives", "themes", "layouts", "lints", "sidecars", "versioning"]
                        }
                    }
                }),
            },
            ToolDef {
                name: "tx",
                description: String::from("Copy-on-write snapshots and version finalization."),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["checkpoint", "rollback", "undo", "reset", "finalize"]
                        },
                        "tag": { "type": "string" },
                        "date": { "type": "string" }
                    },
                    "required": ["action"]
                }),
            },
            ToolDef {
                name: "export",
                description: String::from(
                    "Export active clean state to .pdf/.svg/.png + .sculta-meta.json.",
                ),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "paths": { "type": "array", "items": { "type": "string" } },
                        "pages": { "type": "string" },
                        "size": { "type": "integer" },
                        "emit_meta": { "type": "boolean" }
                    }
                }),
            },
        ]
    }

    fn call_tool(&mut self, name: &str, args: Value) -> ToolCallResult {
        match name {
            "eval" => {
                let Some(code) = args.get("code").and_then(Value::as_str) else {
                    return ToolCallResult::err("missing required string `code`");
                };
                let strict = args.get("strict").and_then(Value::as_bool).unwrap_or(true);
                let lint = args.get("lint").and_then(Value::as_bool).unwrap_or(true);
                let out = args
                    .get("out")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let pages = args.get("pages").and_then(Value::as_str).map(str::to_owned);
                let date = args.get("date").and_then(Value::as_str).map(str::to_owned);
                let size = args
                    .get("size")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(DEFAULT_PROOF_SIZE_PX);

                let outcome = self.session.eval(EvalRequest {
                    code: code.to_owned(),
                    root_dir: None,
                    date,
                    lock_path: None,
                    strict,
                    lint,
                    out,
                    pages,
                    size,
                });

                let text = serde_json::to_string(&outcome.json).unwrap_or_default();
                if outcome.exit_code == ExitCode::Success {
                    ToolCallResult::ok_with_pngs(text, outcome.inline_pngs)
                } else {
                    ToolCallResult::err(text)
                }
            }
            "inspect" => {
                let lint = args.get("lint").and_then(Value::as_bool).unwrap_or(true);
                let page = args
                    .get("page")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok());
                let target = args
                    .get("target")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let topic = args.get("topic").and_then(Value::as_str).map(str::to_owned);

                match self.session.inspect(InspectRequest {
                    lint,
                    page,
                    target,
                    topic,
                }) {
                    Ok(val) => ToolCallResult::ok(serde_json::to_string(&val).unwrap_or_default()),
                    Err(err) => ToolCallResult::err(err),
                }
            }
            "tx" => {
                let Some(action_val) = args.get("action") else {
                    return ToolCallResult::err("missing required field `action`");
                };
                let tag = args.get("tag").and_then(Value::as_str).map(str::to_owned);
                let date = args.get("date").and_then(Value::as_str).map(str::to_owned);

                if action_val.as_str() == Some("finalize") {
                    return match self.session.finalize(tag, date, None) {
                        Ok(val) => {
                            ToolCallResult::ok(serde_json::to_string(&val).unwrap_or_default())
                        }
                        Err((_, val)) => {
                            ToolCallResult::err(serde_json::to_string(&val).unwrap_or_default())
                        }
                    };
                }

                let Ok(action) = serde_json::from_value::<TxAction>(action_val.clone()) else {
                    return ToolCallResult::err(
                        "invalid `action` (expected checkpoint, rollback, undo, reset, or finalize)",
                    );
                };
                match self.session.tx(action, tag) {
                    Ok(status) => {
                        ToolCallResult::ok(serde_json::to_string(&status).unwrap_or_default())
                    }
                    Err(err) => ToolCallResult::err(err.to_string()),
                }
            }
            "export" => {
                let mut paths = Vec::new();
                if let Some(p) = args.get("path").and_then(Value::as_str) {
                    paths.push(p.to_owned());
                }
                if let Some(arr) = args.get("paths").and_then(Value::as_array) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            paths.push(s.to_owned());
                        }
                    }
                }
                let pages = args.get("pages").and_then(Value::as_str).map(str::to_owned);
                let size = args
                    .get("size")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(DEFAULT_PROOF_SIZE_PX);
                let emit_meta = args
                    .get("emit_meta")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);

                match self.session.export_current(ExportRequest {
                    paths,
                    pages,
                    size,
                    emit_meta,
                }) {
                    Ok(outcome) => ToolCallResult::ok_with_pngs(
                        serde_json::to_string(&outcome.json).unwrap_or_default(),
                        outcome.inline_pngs,
                    ),
                    Err(err) => ToolCallResult::err(err.json.to_string()),
                }
            }
            other => ToolCallResult::err(format!("unknown tool `{other}`")),
        }
    }
}

#[cfg(test)]
mod tests {
    use sculta_core::mcp::{McpBackend, validate_tool_suite};

    use super::ScultaDocMcp;
    use crate::SCHEMA_TOKEN_BUDGET;

    #[test]
    fn mcp_schema_stays_within_950_token_budget() {
        let server = ScultaDocMcp::new();
        let tools = server.tools();
        let estimated = validate_tool_suite(&tools, SCHEMA_TOKEN_BUDGET).unwrap();
        assert!(estimated <= SCHEMA_TOKEN_BUDGET);
    }
}

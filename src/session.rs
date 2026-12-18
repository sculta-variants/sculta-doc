//! Stateful CoW document session backing both CLI commands and MCP tools.

use std::path::PathBuf;

use sculta_core::lint::LintReport;
use sculta_core::mcp::ExitCode;
use sculta_core::proof::DEFAULT_PROOF_SIZE_PX;
use sculta_core::tx::{TxAction, TxError, TxStack, TxStatus};
use serde_json::{Map, Value, json};
use typst_layout::PagedDocument;

use crate::TOOL_NAME;
use crate::frame::{ExtractedDocument, extract_document};
use crate::lint::lint_document;
use crate::render::write_export;
use crate::world::{compile_source, embedded_font_count};

/// Copy-on-write document state managed inside [`TxStack`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocState {
    /// Active Typst source code.
    pub source: String,
    /// Optional project root directory for local image/source includes.
    pub root_dir: Option<PathBuf>,
}

/// Request arguments for [`DocSession::eval`].
#[derive(Debug, Clone)]
pub struct EvalRequest {
    /// Typst source code to evaluate.
    pub code: String,
    /// Optional root directory for resolving relative asset paths.
    pub root_dir: Option<PathBuf>,
    /// Roll back state atomically on eval or strict lint errors (default `true`).
    pub strict: bool,
    /// Run deterministic lints (default `true`).
    pub lint: bool,
    /// Output paths (`.pdf`, `.svg`, `.png`). `.png` also yields inline PNG bytes.
    pub out: Vec<String>,
    /// Optional page selection (`"1,3-4"` or `"grid"`).
    pub pages: Option<String>,
    /// Longest-edge PNG proof pixel dimension (default `1200`).
    pub size: u32,
}

impl Default for EvalRequest {
    fn default() -> Self {
        Self {
            code: String::new(),
            root_dir: None,
            strict: true,
            lint: true,
            out: Vec::new(),
            pages: None,
            size: DEFAULT_PROOF_SIZE_PX,
        }
    }
}

/// Successful or failed outcome from [`DocSession::eval`].
#[derive(Debug, Clone)]
pub struct EvalOutcome {
    /// Process/exit classification (`0` success, `1` eval error, `2` export IO error, `3` strict lint failure).
    pub exit_code: ExitCode,
    /// Compact JSON payload (silent-when-clean lint envelope or error detail).
    pub json: Value,
    /// Artifact and sidecar paths written to disk.
    pub written_paths: Vec<PathBuf>,
    /// Inline PNG buffers generated during evaluation.
    pub inline_pngs: Vec<Vec<u8>>,
}

/// Request arguments for [`DocSession::inspect`].
#[derive(Debug, Clone, Default)]
pub struct InspectRequest {
    /// Include lint diagnostics in the inspection report.
    pub lint: bool,
    /// Optional 1-based page filter.
    pub page: Option<u32>,
    /// Optional semantic element target tag.
    pub target: Option<String>,
    /// Lazy grammar/stdlib reference topic (`primitives | themes | layouts | lints | sidecars`).
    pub topic: Option<String>,
}

/// Request arguments for [`DocSession::export`].
#[derive(Debug, Clone)]
pub struct ExportRequest {
    /// Output file paths (`.pdf`, `.svg`, `.png`).
    pub paths: Vec<String>,
    /// Optional page selector (`"1,3-4"` or `"grid"`).
    pub pages: Option<String>,
    /// Longest-edge PNG pixel dimension.
    pub size: u32,
    /// Write `.sculta-meta.json` sidecar files alongside exports.
    pub emit_meta: bool,
}

impl Default for ExportRequest {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            pages: None,
            size: DEFAULT_PROOF_SIZE_PX,
            emit_meta: true,
        }
    }
}

/// Outcome returned by [`DocSession::export`].
#[derive(Debug, Clone)]
pub struct ExportOutcome {
    /// Compact JSON response listing written artifact paths.
    pub json: Value,
    /// Inline PNG buffers generated for `.png` exports.
    pub inline_pngs: Vec<Vec<u8>>,
}

#[derive(Debug, Clone)]
struct CompiledCache {
    source: String,
    document: PagedDocument,
    extracted: ExtractedDocument,
    warnings: Vec<String>,
    elapsed_ms: u64,
}

enum EvalInternalError {
    Compile(Vec<String>),
    StrictLint(Box<LintReport>),
}

/// Session holding CoW Typst state and cached compiled document.
pub struct DocSession {
    tx: TxStack<DocState>,
    cache: Option<CompiledCache>,
}

impl Default for DocSession {
    fn default() -> Self {
        Self::new()
    }
}

impl DocSession {
    /// Creates an empty session.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tx: TxStack::new(DocState::default()),
            cache: None,
        }
    }

    /// Returns the current transaction revision number.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.tx.revision()
    }

    /// Returns the current source code in the active state.
    #[must_use]
    pub fn current_source(&self) -> &str {
        &self.tx.state().source
    }

    /// Evaluates Typst source against CoW state, runs Frame-tree deterministic lints,
    /// and optionally writes requested outputs.
    pub fn eval(&mut self, req: EvalRequest) -> EvalOutcome {
        let mut compiled_slot: Option<CompiledCache> = None;
        let mut report_slot: Option<LintReport> = None;

        let apply_res = self.tx.apply(req.strict, |state| {
            state.source = req.code.clone();
            if req.root_dir.is_some() {
                state.root_dir = req.root_dir.clone();
            }

            let compiled = compile_source(&state.source, state.root_dir.as_deref())
                .map_err(EvalInternalError::Compile)?;
            let extracted = extract_document(&compiled.document, Some(&compiled.main_source));

            let report = if req.lint {
                lint_document(
                    &compiled.document,
                    &extracted,
                    &compiled.warnings,
                    req.strict,
                    compiled.elapsed_ms,
                )
            } else {
                LintReport::clean(TOOL_NAME)
            };

            let cache_entry = CompiledCache {
                source: state.source.clone(),
                document: compiled.document,
                extracted,
                warnings: compiled.warnings,
                elapsed_ms: compiled.elapsed_ms,
            };

            if req.strict && report.has_errors() {
                return Err(EvalInternalError::StrictLint(Box::new(report)));
            }

            compiled_slot = Some(cache_entry);
            report_slot = Some(report);
            Ok(())
        });

        match apply_res {
            Ok(()) => {
                let cache_entry = match compiled_slot {
                    Some(entry) => entry,
                    None => {
                        return EvalOutcome {
                            exit_code: ExitCode::EvalError,
                            json: json!({ "ok": false, "error": "missing compiled output" }),
                            written_paths: Vec::new(),
                            inline_pngs: Vec::new(),
                        };
                    }
                };
                let report = report_slot.unwrap_or_else(|| LintReport::clean(TOOL_NAME));
                let mut written_paths = Vec::new();
                let mut inline_pngs = Vec::new();

                for out_str in &req.out {
                    let out_path = PathBuf::from(out_str);
                    match write_export(
                        &cache_entry.document,
                        Some(&cache_entry.extracted),
                        &cache_entry.source,
                        &out_path,
                        req.pages.as_deref(),
                        req.size,
                        true,
                    ) {
                        Ok(artifact) => {
                            written_paths.extend(artifact.written_paths);
                            if let Some(png) = artifact.inline_png {
                                inline_pngs.push(png);
                            }
                        }
                        Err(err) => {
                            self.cache = Some(cache_entry);
                            return EvalOutcome {
                                exit_code: ExitCode::CliIoError,
                                json: json!({
                                    "ok": false,
                                    "tool": TOOL_NAME,
                                    "error": err,
                                }),
                                written_paths,
                                inline_pngs,
                            };
                        }
                    }
                }

                self.cache = Some(cache_entry);
                let mut payload = report.to_compact_json();
                if !written_paths.is_empty()
                    && let Some(obj) = payload.as_object_mut()
                {
                    let paths_json: Vec<Value> = written_paths
                        .iter()
                        .map(|p| Value::String(p.display().to_string()))
                        .collect();
                    obj.insert(String::from("exported"), Value::Array(paths_json));
                }

                EvalOutcome {
                    exit_code: ExitCode::Success,
                    json: payload,
                    written_paths,
                    inline_pngs,
                }
            }
            Err(EvalInternalError::Compile(errors)) => EvalOutcome {
                exit_code: ExitCode::EvalError,
                json: json!({
                    "ok": false,
                    "strict_failed": req.strict,
                    "tool": TOOL_NAME,
                    "errors": errors,
                }),
                written_paths: Vec::new(),
                inline_pngs: Vec::new(),
            },
            Err(EvalInternalError::StrictLint(report)) => EvalOutcome {
                exit_code: ExitCode::StrictLintFailure,
                json: report.to_compact_json(),
                written_paths: Vec::new(),
                inline_pngs: Vec::new(),
            },
        }
    }

    /// Queries lazy stdlib reference topics or current document metrics/lints without mutating state.
    pub fn inspect(&mut self, req: InspectRequest) -> Result<Value, String> {
        if let Some(topic) = req.topic.as_deref() {
            return Ok(topic_reference(topic));
        }

        if self.tx.state().source.trim().is_empty() && self.cache.is_none() {
            return Ok(json!({
                "ok": true,
                "tool": TOOL_NAME,
                "revision": self.tx.revision(),
                "pages": 0,
                "embedded_fonts": embedded_font_count(),
                "hint": "No active document evaluated yet; call eval(code=...) or inspect(topic=\"primitives\")."
            }));
        }

        let revision = self.tx.revision();
        let cache = self.ensure_compiled()?;
        let page_count = cache.document.pages().len();
        let mut page_dims = Vec::with_capacity(page_count);
        let mut page_details = Vec::with_capacity(page_count);
        let format = cache.extracted.config.format.clone();
        let dpi_floor = match format.as_str() {
            "letter" | "a4" | "poster-a1" => 144.0,
            _ => 96.0,
        };

        for page in &cache.extracted.pages {
            if req.page.is_some_and(|wanted| wanted != page.page) {
                continue;
            }
            page_dims.push(json!({
                "page": page.page,
                "width_pt": page.width_pt,
                "height_pt": page.height_pt,
            }));

            let containers: Vec<Value> = page
                .containers
                .iter()
                .filter(|c| req.target.as_deref().is_none_or(|t| c.id == t))
                .map(|c| {
                    json!({
                        "id": c.id,
                        "role": c.role,
                        "bbox": [round_1(c.bbox.x0), round_1(c.bbox.y0), round_1(c.bbox.x1), round_1(c.bbox.y1)],
                        "utilization_pct": round_1(c.utilization_pct),
                    })
                })
                .collect();

            let assets: Vec<Value> = page
                .images
                .iter()
                .filter(|img| {
                    req.target
                        .as_deref()
                        .is_none_or(|t| img.container_id.as_deref() == Some(t))
                })
                .map(|img| {
                    let rw = img.bbox.width();
                    let rh = img.bbox.height();
                    let eff_dpi = if img.is_raster && rw > 0.0 && rh > 0.0 {
                        Some(round_1(
                            (img.intrinsic_w / (rw / 72.0)).min(img.intrinsic_h / (rh / 72.0)),
                        ))
                    } else {
                        None
                    };
                    let aspect_dist_pct = if img.intrinsic_w > 0.0
                        && img.intrinsic_h > 0.0
                        && rw > 0.0
                        && rh > 0.0
                    {
                        let iar = img.intrinsic_w / img.intrinsic_h;
                        let rar = rw / rh;
                        round_1(((iar - rar).abs() / iar) * 100.0)
                    } else {
                        0.0
                    };
                    json!({
                        "id": img.id,
                        "container_id": img.container_id,
                        "bbox": [round_1(img.bbox.x0), round_1(img.bbox.y0), round_1(img.bbox.x1), round_1(img.bbox.y1)],
                        "intrinsic_px": [img.intrinsic_w, img.intrinsic_h],
                        "is_raster": img.is_raster,
                        "effective_dpi": eff_dpi,
                        "dpi_floor": dpi_floor,
                        "aspect_distortion_pct": aspect_dist_pct,
                    })
                })
                .collect();

            page_details.push(json!({
                "page": page.page,
                "width_pt": round_1(page.width_pt),
                "height_pt": round_1(page.height_pt),
                "whitespace_ratio": (page.whitespace_ratio * 1000.0).round() / 1000.0,
                "min_font_pt": page.min_font_pt.map(round_1),
                "containers": containers,
                "assets": assets,
            }));
        }

        let used_fonts: Vec<Value> = cache
            .extracted
            .fonts
            .iter()
            .map(|f| Value::String(f.clone()))
            .collect();

        let mut out = Map::new();
        out.insert(String::from("ok"), Value::Bool(true));
        out.insert(String::from("tool"), Value::String(String::from(TOOL_NAME)));
        out.insert(String::from("revision"), json!(revision));
        out.insert(String::from("format"), Value::String(format));
        out.insert(
            String::from("theme"),
            Value::String(cache.extracted.config.theme.clone()),
        );
        out.insert(String::from("pages"), json!(page_count));
        out.insert(String::from("page_sizes"), Value::Array(page_dims));
        out.insert(String::from("page_details"), Value::Array(page_details));
        out.insert(String::from("fonts"), Value::Array(used_fonts));
        out.insert(String::from("embedded_fonts"), json!(embedded_font_count()));
        if let Some(target) = req.target {
            out.insert(String::from("target"), Value::String(target));
        }
        if req.lint {
            let report = lint_document(
                &cache.document,
                &cache.extracted,
                &cache.warnings,
                false,
                cache.elapsed_ms,
            );
            out.insert(String::from("lint"), report.to_compact_json());
        }

        Ok(Value::Object(out))
    }

    /// Executes a copy-on-write snapshot transaction operation.
    pub fn tx(&mut self, action: TxAction, tag: Option<String>) -> Result<TxStatus, TxError> {
        let status = self.tx.execute(action, tag)?;
        if matches!(
            action,
            TxAction::Rollback | TxAction::Undo | TxAction::Reset
        ) {
            self.cache = None;
        }
        Ok(status)
    }

    /// Exports the current clean document to `.pdf`, `.svg`, or `.png` + `.sculta-meta.json`.
    pub fn export(&mut self, req: ExportRequest) -> Result<ExportOutcome, String> {
        if req.paths.is_empty() {
            return Err(String::from("at least one export path must be provided"));
        }

        let cache = self.ensure_compiled()?.clone();
        let mut written_paths = Vec::new();
        let mut inline_pngs = Vec::new();

        for path_str in &req.paths {
            let path = PathBuf::from(path_str);
            let artifact = write_export(
                &cache.document,
                Some(&cache.extracted),
                &cache.source,
                &path,
                req.pages.as_deref(),
                req.size,
                req.emit_meta,
            )?;
            written_paths.extend(artifact.written_paths);
            if let Some(png) = artifact.inline_png {
                inline_pngs.push(png);
            }
        }

        let paths_json: Vec<Value> = written_paths
            .iter()
            .map(|p| Value::String(p.display().to_string()))
            .collect();

        Ok(ExportOutcome {
            json: json!({
                "ok": true,
                "tool": TOOL_NAME,
                "exported": paths_json,
            }),
            inline_pngs,
        })
    }

    fn ensure_compiled(&mut self) -> Result<&CompiledCache, String> {
        let active_source = self.tx.state().source.clone();
        let active_root = self.tx.state().root_dir.clone();

        let needs_compile = match &self.cache {
            Some(c) => c.source != active_source,
            None => true,
        };

        if needs_compile {
            let compiled = compile_source(&active_source, active_root.as_deref())
                .map_err(|errs| errs.join("; "))?;
            let extracted = extract_document(&compiled.document, Some(&compiled.main_source));
            self.cache = Some(CompiledCache {
                source: active_source,
                document: compiled.document,
                extracted,
                warnings: compiled.warnings,
                elapsed_ms: compiled.elapsed_ms,
            });
        }

        self.cache
            .as_ref()
            .ok_or_else(|| String::from("compiled document cache unavailable"))
    }
}

fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

fn topic_reference(topic: &str) -> Value {
    match topic {
        "primitives" => json!({
            "topic": "primitives",
            "import": "#import \"@sculta/doc:0.1.0\": *",
            "primitives": [
                "doc-setup(format: \"deck-16x9\"|\"deck-4x3\"|\"letter\"|\"a4\"|\"poster-a1\", theme: \"slate-light\"|\"slate-dark\", min_font: 11pt, safe_margin: 36pt)[body] (or #show: doc-setup.with(...))",
                "slide(title:, kicker:, id:)[body]",
                "section-page(title:, subtitle:, id:)",
                "cols(gutter: 18pt, widths: auto)[...]",
                "grid(columns: 2, gutter: 14pt)[...]",
                "stack(gap: 12pt)[...]",
                "card(title:, density: \"normal\"|\"compact\", height: auto, id:)[body]",
                "metric(value, label:, id:)",
                "callout(tone: \"info\"|\"warn\"|\"danger\"|\"success\", title:, id:)[body]",
                "comparison(left-title:, right-title:)[left][right]",
                "table-clean(columns: auto, headers: (), rows: (), id:)",
                "figure-ref(path, caption:, fit: \"contain\", width: 100%, id:)"
            ]
        }),
        "themes" => json!({
            "topic": "themes",
            "themes": {
                "slate-light": { "bg": "#f8fafc", "surface": "#ffffff", "ink": "#0f172a", "accent": "#1d4ed8" },
                "slate-dark": { "bg": "#0f172a", "surface": "#1e293b", "ink": "#f8fafc", "accent": "#60a5fa" }
            }
        }),
        "layouts" => json!({
            "topic": "layouts",
            "formats": {
                "deck-16x9": "960pt x 540pt",
                "deck-4x3": "800pt x 600pt",
                "letter": "612pt x 792pt",
                "a4": "595.28pt x 841.89pt",
                "poster-a1": "1683.78pt x 2383.94pt"
            }
        }),
        "lints" => json!({
            "topic": "lints",
            "checks": {
                "OVERFLOW": "Error if text/image/shape exceeds page trim, safe margin, or owning container bounds by > 0.5pt.",
                "COLLISION": "Error if non-nested text-text, text-image, or text-stroke intersections exceed 1.0pt^2.",
                "CONTRAST": "Error if WCAG 2.1 luminance contrast ratio over z-ordered background falls below 4.5:1 (3.0:1 large/bold).",
                "TYPOGRAPHY": "Warning below format font floor (11pt deck, 8.5pt letter/a4, 14pt poster-a1), < 18% whitespace, or empty trailing page; error < 6pt.",
                "ALIGNMENT": "Warning if sibling containers on the same page exhibit 1.0..5.0pt horizontal/vertical edge jitter.",
                "ASSET_INTEGRITY": "Error if aspect distortion > 2% or effective raster DPI < 48; warning below 96 DPI (deck) or 144 DPI (print)."
            }
        }),
        "sidecars" => json!({
            "topic": "sidecars",
            "schema_version": sculta_core::meta::SCHEMA_VERSION,
            "suffix": sculta_core::meta::SIDECAR_SUFFIX,
            "behavior": "Every .pdf/.svg/.png export emits <artifact>.sculta-meta.json with bounds, page & container anchors, theme palette_tokens, and SHA-256 provenance when emit_meta=true."
        }),
        other => json!({
            "ok": false,
            "error": format!("unknown topic `{other}`; expected primitives, themes, layouts, lints, or sidecars")
        }),
    }
}

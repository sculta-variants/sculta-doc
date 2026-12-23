//! Stateful CoW document session backing both CLI commands and MCP tools.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use sculta_core::lint::{Diagnostic, DiagnosticCode, LintReport, Location, Severity};
use sculta_core::mcp::ExitCode;
use sculta_core::meta::{
    ScultaMeta, VersionLockEntry, VersionLockFile, sha256_hex, sidecar_path_for,
};
use sculta_core::proof::DEFAULT_PROOF_SIZE_PX;
use sculta_core::tx::{TxAction, TxError, TxStack, TxStatus};
use serde_json::{Map, Value, json};
use typst_layout::PagedDocument;

use crate::TOOL_NAME;
use crate::frame::{ExtractedDocument, extract_document};
use crate::lint::{LintContext, lint_document_with_context};
use crate::render::{ExportProvenance, preflight_export_paths, write_export_with_provenance};
use crate::world::{
    CompileOptions, compile_source_with_options, compute_assets_digest, current_utc_date,
    embedded_font_count, embedded_font_families, format_iso_date, parse_iso_date,
    resolve_contained_path,
};

const DEFAULT_MCP_LOCKFILE: &str = "sculta-doc.lock.json";

/// Copy-on-write document state managed inside [`TxStack`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocState {
    /// Active Typst source code.
    pub source: String,
    /// Optional project root directory for local image/source includes.
    pub root_dir: Option<PathBuf>,
    /// Optional explicit path to the `.sculta-lock.json` version lockfile.
    pub lock_path: Option<PathBuf>,
    /// Optional explicit ISO date (`YYYY-MM-DD`) override for drafts.
    pub date_override: Option<String>,
}

/// Request arguments for [`DocSession::eval`].
#[derive(Debug, Clone)]
pub struct EvalRequest {
    /// Typst source code to evaluate.
    pub code: String,
    /// Optional root directory for resolving relative asset paths and includes.
    pub root_dir: Option<PathBuf>,
    /// Optional ISO date (`YYYY-MM-DD`) override for drafts.
    pub date: Option<String>,
    /// Optional explicit version lockfile path.
    pub lock_path: Option<PathBuf>,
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
            date: None,
            lock_path: None,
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
    /// Lazy grammar/stdlib reference topic (`primitives | themes | layouts | lints | sidecars | versioning`).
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

/// Failed standalone export with its process classification and diagnostic envelope.
#[derive(Debug)]
pub struct ExportError {
    /// Process/exit classification for compilation, lint, or output failure.
    pub exit_code: ExitCode,
    /// Compact JSON diagnostic envelope shared by CLI and MCP.
    pub json: Value,
}

#[derive(Debug, Clone)]
struct CompiledCache {
    source: String,
    root_dir: Option<PathBuf>,
    lock_path: Option<PathBuf>,
    date_override: Option<String>,
    document: PagedDocument,
    extracted: ExtractedDocument,
    warnings: Vec<String>,
    elapsed_ms: u64,
    resolved_date: String,
    source_sha256: String,
    assets_sha256: Option<String>,
    finalized: bool,
    accessed_assets: BTreeMap<String, String>,
    accessed_sidecars: BTreeMap<String, Option<String>>,
}

impl CompiledCache {
    fn dependencies_unchanged(&self) -> bool {
        if self.accessed_assets.is_empty() {
            return true;
        }
        let Some(root) = self.root_dir.as_deref() else {
            return false;
        };
        for (rel, expected_hash) in &self.accessed_assets {
            let Ok(abs) = resolve_contained_path(root, rel) else {
                return false;
            };
            let Ok(bytes) = std::fs::read(&abs) else {
                return false;
            };
            if sha256_hex(&bytes) != *expected_hash {
                return false;
            }
        }
        for (rel, expected_sidecar_hash) in &self.accessed_sidecars {
            let Ok(abs) = resolve_contained_path(root, rel) else {
                return false;
            };
            let sidecar_path = sidecar_path_for(&abs);
            let actual_hash = if sidecar_path.exists() {
                match std::fs::read(&sidecar_path) {
                    Ok(bytes) => Some(sha256_hex(&bytes)),
                    Err(_) => return false,
                }
            } else {
                None
            };
            if actual_hash != *expected_sidecar_hash {
                return false;
            }
        }
        true
    }
    fn lint(&self, lock_file: &VersionLockFile, strict: bool) -> LintReport {
        let context = LintContext {
            root_dir: self.root_dir.as_deref(),
            source_sha256: &self.source_sha256,
            assets_sha256: self.assets_sha256.as_deref(),
            lock_file: Some(lock_file),
        };
        lint_document_with_context(
            &self.document,
            &self.extracted,
            &self.warnings,
            strict,
            self.elapsed_ms,
            &context,
        )
    }
}

enum EvalInternalError {
    Compile(Vec<String>),
    PageCountMismatch { expected: usize, actual: usize },
    StrictLint(Box<LintReport>),
}

/// Session holding CoW Typst state, cached compiled document, and version lockfile state.
pub struct DocSession {
    tx: TxStack<DocState>,
    cache: Option<CompiledCache>,
    lock_cache: VersionLockFile,
}

impl Default for DocSession {
    fn default() -> Self {
        Self::new()
    }
}

impl DocSession {
    /// Creates an empty session with no root jail.
    #[must_use]
    pub fn new() -> Self {
        Self::with_root(None)
    }

    /// Creates an empty session configured with an optional asset/include `root_dir`.
    #[must_use]
    pub fn with_root(root_dir: Option<PathBuf>) -> Self {
        let initial = DocState {
            source: String::new(),
            root_dir,
            lock_path: None,
            date_override: None,
        };
        Self {
            tx: TxStack::new(initial),
            cache: None,
            lock_cache: VersionLockFile::new(TOOL_NAME),
        }
    }

    /// Returns the configured project root directory, if any.
    #[must_use]
    pub fn root_dir(&self) -> Option<&Path> {
        self.tx.state().root_dir.as_deref()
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

    fn effective_lock_path(state: &DocState) -> Option<PathBuf> {
        state.lock_path.clone().or_else(|| {
            state
                .root_dir
                .as_ref()
                .map(|r| r.join(DEFAULT_MCP_LOCKFILE))
        })
    }

    fn load_lock_file(
        lock_path: Option<&Path>,
        fallback: &VersionLockFile,
    ) -> Result<VersionLockFile, String> {
        match lock_path {
            Some(path) if path.exists() => {
                VersionLockFile::read_from_path(path).map_err(|e| format!("{e}"))
            }
            Some(_) => Ok(VersionLockFile::new(TOOL_NAME)),
            None => Ok(fallback.clone()),
        }
    }

    fn compile_and_extract(
        state: &DocState,
        lock_file: &VersionLockFile,
    ) -> Result<CompiledCache, Vec<String>> {
        let initial_today = match state.date_override.as_deref() {
            Some(raw) => parse_iso_date(raw).map_err(|e| vec![e])?,
            None => current_utc_date(),
        };

        let compiled_pass1 = compile_source_with_options(
            &state.source,
            &CompileOptions {
                root_dir: state.root_dir.as_deref(),
                today: Some(initial_today),
            },
        )?;
        let extracted_pass1 =
            extract_document(&compiled_pass1.document, Some(&compiled_pass1.main_source));

        let locked_entry = extracted_pass1
            .config
            .version
            .as_deref()
            .and_then(|v| lock_file.versions.get(v));

        let pinned_today = if let Some(entry) = locked_entry {
            parse_iso_date(&entry.date).ok()
        } else if let Some(cfg_date) = extracted_pass1.config.date.as_deref() {
            parse_iso_date(cfg_date).ok()
        } else {
            None
        };

        let (compiled, extracted) = if let Some(target_dt) = pinned_today
            && target_dt != initial_today
        {
            let second = compile_source_with_options(
                &state.source,
                &CompileOptions {
                    root_dir: state.root_dir.as_deref(),
                    today: Some(target_dt),
                },
            )?;
            let ext2 = extract_document(&second.document, Some(&second.main_source));
            (second, ext2)
        } else {
            (compiled_pass1, extracted_pass1)
        };

        let resolved_date = format_iso_date(compiled.resolved_date);
        let source_sha256 = sha256_hex(state.source.as_bytes());
        let assets_sha256 = compute_assets_digest(&compiled.accessed_assets);
        let accessed_sidecars =
            collect_accessed_sidecars(state.root_dir.as_deref(), &compiled.accessed_assets);
        let finalized = locked_entry.is_some();

        Ok(CompiledCache {
            source: state.source.clone(),
            root_dir: state.root_dir.clone(),
            lock_path: state.lock_path.clone(),
            date_override: state.date_override.clone(),
            document: compiled.document,
            extracted,
            warnings: compiled.warnings,
            elapsed_ms: compiled.elapsed_ms,
            resolved_date,
            source_sha256,
            assets_sha256,
            finalized,
            accessed_assets: compiled.accessed_assets,
            accessed_sidecars,
        })
    }

    /// Evaluates Typst source against CoW state, runs Frame-tree deterministic lints,
    /// and optionally writes requested outputs.
    pub fn eval(&mut self, req: EvalRequest) -> EvalOutcome {
        self.eval_with_expected_pages(req, None)
    }

    /// Evaluates Typst source with the optional CLI assertion on the total compiled page count.
    pub fn eval_with_expected_pages(
        &mut self,
        req: EvalRequest,
        expected_pages: Option<NonZeroU32>,
    ) -> EvalOutcome {
        let mut compiled_slot: Option<CompiledCache> = None;
        let mut report_slot: Option<LintReport> = None;
        let lock_cache_snapshot = self.lock_cache.clone();

        let apply_res = self.tx.apply(req.strict, |state| {
            state.source = req.code.clone();
            if req.root_dir.is_some() {
                state.root_dir = req.root_dir.clone();
            }
            if req.lock_path.is_some() {
                state.lock_path = req.lock_path.clone();
            }
            state.date_override = req.date.clone();

            let lock_path = Self::effective_lock_path(state);
            let lock_file = Self::load_lock_file(lock_path.as_deref(), &lock_cache_snapshot)
                .map_err(|e| EvalInternalError::Compile(vec![e]))?;

            let cache_entry =
                Self::compile_and_extract(state, &lock_file).map_err(EvalInternalError::Compile)?;

            if let Some(expected) = expected_pages {
                let expected = expected.get() as usize;
                let actual = cache_entry.document.pages().len();
                if actual != expected {
                    return Err(EvalInternalError::PageCountMismatch { expected, actual });
                }
            }

            let report = if req.lint {
                cache_entry.lint(&lock_file, req.strict)
            } else {
                LintReport::clean(TOOL_NAME)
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
                let prov = ExportProvenance {
                    source_sha256: &cache_entry.source_sha256,
                    resolved_date: &cache_entry.resolved_date,
                    finalized: cache_entry.finalized,
                };

                if !req.out.is_empty()
                    && let Err(err) = preflight_export_paths(
                        &cache_entry.document,
                        &req.out,
                        req.pages.as_deref(),
                    )
                {
                    self.cache = Some(cache_entry);
                    return EvalOutcome {
                        exit_code: ExitCode::CliIoError,
                        json: export_io_error_json(err),
                        written_paths,
                        inline_pngs,
                    };
                }

                for out_str in &req.out {
                    let out_path = PathBuf::from(out_str);
                    match write_export_with_provenance(
                        &cache_entry.document,
                        Some(&cache_entry.extracted),
                        &prov,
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
                                json: export_io_error_json(err),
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
                json: compile_error_json(errors, req.strict),
                written_paths: Vec::new(),
                inline_pngs: Vec::new(),
            },
            Err(EvalInternalError::PageCountMismatch { expected, actual }) => {
                let mut diagnostic = json!({
                    "code": "PAGE_COUNT_MISMATCH",
                    "severity": "error",
                    "message": format!("Expected {expected} pages, but compiled {actual}."),
                    "measured": actual,
                    "limit": expected,
                });
                if actual > expected {
                    diagnostic["location"] = json!({ "page": expected + 1 });
                }
                EvalOutcome {
                    exit_code: ExitCode::StrictLintFailure,
                    json: json!({
                        "ok": false,
                        "strict_failed": req.strict,
                        "tool": TOOL_NAME,
                        "summary": { "errors": 1, "warnings": 0 },
                        "errors": [diagnostic],
                        "warnings": [],
                    }),
                    written_paths: Vec::new(),
                    inline_pngs: Vec::new(),
                }
            }
            Err(EvalInternalError::StrictLint(report)) => EvalOutcome {
                exit_code: ExitCode::StrictLintFailure,
                json: report.to_compact_json(),
                written_paths: Vec::new(),
                inline_pngs: Vec::new(),
            },
        }
    }

    /// Finalizes the active clean document version inside the version lockfile (`.sculta-lock.json`).
    ///
    /// Prevents unbumped source or referenced-asset edits and locks `datetime.today()` + PDF metadata
    /// timestamps for byte-identical rebuilds.
    pub fn finalize(
        &mut self,
        version_override: Option<String>,
        date_override: Option<String>,
        lock_path_override: Option<PathBuf>,
    ) -> Result<Value, (ExitCode, Value)> {
        if self.tx.state().source.trim().is_empty() {
            return Err((
                ExitCode::EvalError,
                json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": "No active document to finalize; run eval first."
                }),
            ));
        }

        if let Some(ref lp) = lock_path_override {
            self.tx.state_mut().lock_path = Some(lp.clone());
            self.cache = None;
        }

        let state_snapshot = self.tx.state().clone();
        let disk_lock_path =
            lock_path_override.or_else(|| Self::effective_lock_path(&state_snapshot));

        let mut lock_file = Self::load_lock_file(disk_lock_path.as_deref(), &self.lock_cache)
            .map_err(|err| {
                (
                    ExitCode::CliIoError,
                    json!({ "ok": false, "tool": TOOL_NAME, "error": err }),
                )
            })?;

        let cache = self.ensure_compiled_with_lock(&lock_file).map_err(|err| {
            (
                ExitCode::EvalError,
                json!({ "ok": false, "tool": TOOL_NAME, "error": err }),
            )
        })?;

        let lint_ctx = LintContext {
            root_dir: state_snapshot.root_dir.as_deref(),
            source_sha256: &cache.source_sha256,
            assets_sha256: cache.assets_sha256.as_deref(),
            lock_file: Some(&lock_file),
        };
        let lint_report = lint_document_with_context(
            &cache.document,
            &cache.extracted,
            &cache.warnings,
            true,
            cache.elapsed_ms,
            &lint_ctx,
        );
        if lint_report.has_errors() {
            return Err((ExitCode::StrictLintFailure, lint_report.to_compact_json()));
        }

        let cfg = &cache.extracted.config;
        let version = match (cfg.version.as_deref(), version_override.as_deref()) {
            (Some(src_v), Some(arg_v)) if src_v != arg_v => {
                return Err((
                    ExitCode::StrictLintFailure,
                    reproducibility_error_report(
                        format!(
                            "Version mismatch: #doc-setup declares `{src_v}`, finalize requested `{arg_v}`."
                        ),
                        "Pass matching version or omit override.",
                    ),
                ));
            }
            (Some(src_v), _) => src_v.to_owned(),
            (None, Some(arg_v)) if !arg_v.trim().is_empty() => arg_v.trim().to_owned(),
            (None, _) => {
                return Err((
                    ExitCode::StrictLintFailure,
                    reproducibility_error_report(
                        String::from(
                            "Cannot finalize document without an explicit version in #doc-setup.",
                        ),
                        "Add `version: \"1.0.0\", status: \"final\", date: \"YYYY-MM-DD\"` to #doc-setup.",
                    ),
                ));
            }
        };

        if cfg.status != "final" {
            return Err((
                ExitCode::StrictLintFailure,
                reproducibility_error_report(
                    format!(
                        "Cannot finalize version `{version}` while #doc-setup status is `{}`.",
                        cfg.status
                    ),
                    "Set `status: \"final\"` and a pinned `date: \"YYYY-MM-DD\"` in #doc-setup before finalizing.",
                ),
            ));
        }

        let final_date = match (cfg.date.as_deref(), date_override.as_deref()) {
            (Some(src_d), Some(arg_d)) if src_d != arg_d => {
                return Err((
                    ExitCode::StrictLintFailure,
                    reproducibility_error_report(
                        format!(
                            "Date mismatch: #doc-setup pins `{src_d}`, finalize requested `{arg_d}`."
                        ),
                        "Match the pinned date or omit override.",
                    ),
                ));
            }
            (Some(src_d), _) => src_d.to_owned(),
            (None, Some(arg_d)) => arg_d.trim().to_owned(),
            (None, None) => cache.resolved_date.clone(),
        };

        if let Err(err) = parse_iso_date(&final_date) {
            return Err((
                ExitCode::StrictLintFailure,
                reproducibility_error_report(
                    format!("Invalid finalized date `{final_date}`: {err}"),
                    "Use ISO UTC `YYYY-MM-DD`.",
                ),
            ));
        }

        let source_sha256 = cache.source_sha256.clone();
        let assets_sha256 = cache.assets_sha256.clone();
        let entry = VersionLockEntry {
            date: final_date.clone(),
            source_sha256: source_sha256.clone(),
            assets_sha256: assets_sha256.clone(),
        };

        if let Err(err) = lock_file.record_finalized(&version, entry) {
            return Err((
                ExitCode::StrictLintFailure,
                reproducibility_error_report(
                    err.to_string(),
                    "Bump `version` and set `status: \"draft\"` in #doc-setup before editing.",
                ),
            ));
        }

        if let Some(ref path) = disk_lock_path
            && let Err(err) = lock_file.write_to_path(path)
        {
            return Err((
                ExitCode::CliIoError,
                json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": err.to_string(),
                }),
            ));
        }

        self.lock_cache = lock_file;
        if let Some(ref mut cached) = self.cache {
            cached.finalized = true;
            cached.resolved_date = final_date.clone();
        }

        let mut resp = json!({
            "ok": true,
            "tool": TOOL_NAME,
            "action": "finalize",
            "version": version,
            "date": final_date,
            "source_sha256": source_sha256,
            "revision": self.tx.revision(),
        });
        if let Some(obj) = resp.as_object_mut() {
            if let Some(ah) = assets_sha256 {
                obj.insert(String::from("assets_sha256"), Value::String(ah));
            }
            if let Some(path) = disk_lock_path {
                obj.insert(
                    String::from("lock_path"),
                    Value::String(path.display().to_string()),
                );
            }
        }
        Ok(resp)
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
                "embedded_font_families": embedded_font_families(),
                "hint": "No active document evaluated yet; call eval(code=...) or inspect(topic=\"recipes\")."
            }));
        }

        let revision = self.tx.revision();
        let state_snapshot = self.tx.state().clone();
        let lock_path = Self::effective_lock_path(&state_snapshot);
        let lock_file = Self::load_lock_file(lock_path.as_deref(), &self.lock_cache)?;
        let cache = self.ensure_compiled_with_lock(&lock_file)?.clone();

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
                    let mut entry = json!({
                        "id": c.id,
                        "role": c.role,
                        "bbox": [round_1(c.bbox.x0), round_1(c.bbox.y0), round_1(c.bbox.x1), round_1(c.bbox.y1)],
                        "utilization_pct": round_1(c.utilization_pct),
                    });
                    if let Some(ref ap) = c.asset_path
                        && let Some(obj) = entry.as_object_mut()
                    {
                        obj.insert(String::from("asset_path"), Value::String(ap.clone()));
                    }
                    entry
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
                    let sidecar_summary = inspect_asset_sidecar(
                        state_snapshot.root_dir.as_deref(),
                        img.asset_path.as_deref(),
                    );
                    let mut entry = json!({
                        "id": img.id,
                        "container_id": img.container_id,
                        "asset_path": img.asset_path,
                        "bbox": [round_1(img.bbox.x0), round_1(img.bbox.y0), round_1(img.bbox.x1), round_1(img.bbox.y1)],
                        "intrinsic_px": [img.intrinsic_w, img.intrinsic_h],
                        "is_raster": img.is_raster,
                        "effective_dpi": eff_dpi,
                        "dpi_floor": dpi_floor,
                        "aspect_distortion_pct": aspect_dist_pct,
                    });
                    if let Some(sc) = sidecar_summary
                        && let Some(obj) = entry.as_object_mut()
                    {
                        obj.insert(String::from("sidecar"), sc);
                    }
                    entry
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
        out.insert(
            String::from("embedded_font_families"),
            json!(embedded_font_families()),
        );
        if cache.extracted.has_doc_setup || cache.extracted.config.version.is_some() {
            out.insert(
                String::from("document_version"),
                json!({
                    "version": cache.extracted.config.version.as_deref().unwrap_or("0.0.0-draft"),
                    "status": cache.extracted.config.status,
                    "date": cache.resolved_date,
                    "finalized": cache.finalized,
                }),
            );
        }
        if !cache.accessed_assets.is_empty() {
            out.insert(
                String::from("accessed_assets"),
                json!(cache.accessed_assets),
            );
        }
        if let Some(target) = req.target {
            out.insert(String::from("target"), Value::String(target));
        }
        if req.lint {
            let lint_ctx = LintContext {
                root_dir: state_snapshot.root_dir.as_deref(),
                source_sha256: &cache.source_sha256,
                assets_sha256: cache.assets_sha256.as_deref(),
                lock_file: Some(&lock_file),
            };
            let report = lint_document_with_context(
                &cache.document,
                &cache.extracted,
                &cache.warnings,
                false,
                cache.elapsed_ms,
                &lint_ctx,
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
        self.export_current(req).map_err(|err| err.json.to_string())
    }

    pub(crate) fn export_current(&self, req: ExportRequest) -> Result<ExportOutcome, ExportError> {
        self.export_source(self.tx.state(), req)
    }

    /// Compiles and strictly validates a fresh snapshot before writing any artifacts.
    pub fn export_source(
        &self,
        state: &DocState,
        req: ExportRequest,
    ) -> Result<ExportOutcome, ExportError> {
        if req.paths.is_empty() {
            return Err(ExportError {
                exit_code: ExitCode::CliIoError,
                json: export_io_error_json(String::from(
                    "at least one export path must be provided",
                )),
            });
        }

        // Includes and assets can change while the working source stays the same.
        let lock_path = Self::effective_lock_path(state);
        let lock_file =
            Self::load_lock_file(lock_path.as_deref(), &self.lock_cache).map_err(|err| {
                ExportError {
                    exit_code: ExitCode::EvalError,
                    json: compile_error_json(vec![err], true),
                }
            })?;
        let cache = Self::compile_and_extract(state, &lock_file).map_err(|errors| ExportError {
            exit_code: ExitCode::EvalError,
            json: compile_error_json(errors, true),
        })?;
        let report = cache.lint(&lock_file, true);
        if report.has_errors() {
            return Err(ExportError {
                exit_code: ExitCode::StrictLintFailure,
                json: report.to_compact_json(),
            });
        }

        if let Err(err) = preflight_export_paths(&cache.document, &req.paths, req.pages.as_deref())
        {
            return Err(ExportError {
                exit_code: ExitCode::CliIoError,
                json: export_io_error_json(err),
            });
        }

        let prov = ExportProvenance {
            source_sha256: &cache.source_sha256,
            resolved_date: &cache.resolved_date,
            finalized: cache.finalized,
        };

        let mut written_paths = Vec::new();
        let mut inline_pngs = Vec::new();

        for path_str in &req.paths {
            let path = PathBuf::from(path_str);
            let artifact = write_export_with_provenance(
                &cache.document,
                Some(&cache.extracted),
                &prov,
                &path,
                req.pages.as_deref(),
                req.size,
                req.emit_meta,
            )
            .map_err(|err| ExportError {
                exit_code: ExitCode::CliIoError,
                json: export_io_error_json(err),
            })?;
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

    fn ensure_compiled_with_lock(
        &mut self,
        lock_file: &VersionLockFile,
    ) -> Result<&CompiledCache, String> {
        let state = self.tx.state();
        let expected_finalized = self
            .cache
            .as_ref()
            .and_then(|c| c.extracted.config.version.as_deref())
            .is_some_and(|v| lock_file.versions.contains_key(v));

        let needs_compile = match &self.cache {
            Some(c) => {
                c.source != state.source
                    || c.root_dir != state.root_dir
                    || c.lock_path != state.lock_path
                    || c.date_override != state.date_override
                    || c.finalized != expected_finalized
                    || !c.dependencies_unchanged()
            }
            None => true,
        };

        if needs_compile {
            let cache_entry =
                Self::compile_and_extract(state, lock_file).map_err(|errs| errs.join("; "))?;
            self.cache = Some(cache_entry);
        }

        self.cache
            .as_ref()
            .ok_or_else(|| String::from("compiled document cache unavailable"))
    }
}

fn collect_accessed_sidecars(
    root_dir: Option<&Path>,
    accessed_assets: &BTreeMap<String, String>,
) -> BTreeMap<String, Option<String>> {
    let mut out = BTreeMap::new();
    let Some(root) = root_dir else {
        return out;
    };
    for rel in accessed_assets.keys() {
        let Ok(abs) = resolve_contained_path(root, rel) else {
            continue;
        };
        let sidecar = sidecar_path_for(&abs);
        let hash = if sidecar.exists() {
            std::fs::read(&sidecar).ok().map(|b| sha256_hex(&b))
        } else {
            None
        };
        out.insert(rel.clone(), hash);
    }
    out
}

fn compile_error_json(errors: Vec<String>, strict: bool) -> Value {
    json!({
        "ok": false,
        "strict_failed": strict,
        "tool": TOOL_NAME,
        "errors": errors,
    })
}

fn export_io_error_json(err: String) -> Value {
    json!({
        "ok": false,
        "tool": TOOL_NAME,
        "error": err,
    })
}

fn inspect_asset_sidecar(root_dir: Option<&Path>, rel_path: Option<&str>) -> Option<Value> {
    let (root, rel) = (root_dir?, rel_path?);
    let abs = resolve_contained_path(root, rel).ok()?;
    let sidecar_path = sidecar_path_for(&abs);
    if !sidecar_path.exists() {
        return None;
    }
    match ScultaMeta::read_from_path(&sidecar_path) {
        Ok(meta) => {
            let anchors: Vec<&str> = meta.semantic_anchors.keys().map(String::as_str).collect();
            Some(json!({
                "valid": true,
                "producer": meta.producer,
                "bounds": meta.bounds,
                "anchors": anchors,
                "palette_tokens": meta.palette_tokens,
            }))
        }
        Err(err) => Some(json!({
            "valid": false,
            "error": err.to_string(),
        })),
    }
}

fn reproducibility_error_report(message: String, hint: &str) -> Value {
    LintReport::from_diagnostics(
        TOOL_NAME,
        true,
        None,
        vec![Diagnostic {
            code: DiagnosticCode::Reproducibility,
            severity: Severity::Error,
            target: Some(String::from("doc-setup")),
            location: Some(Location {
                page: Some(1),
                line: None,
                bbox: None,
            }),
            message,
            measured: None,
            limit: None,
            hint: Some(String::from(hint)),
        }],
    )
    .to_compact_json()
}

fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

/// Returns concise lazy reference JSON for `@sculta/doc` topics (`recipes`, `primitives`,
/// `themes`, `layouts`, `lints`, `sidecars`, `versioning`).
#[must_use]
pub fn topic_reference(topic: &str) -> Value {
    match topic {
        "recipes" => json!({
            "topic": "recipes",
            "workflow": "eval(out:[\"output.pdf\",\"proof_grid.png\"],pages:\"grid\"). Check proof. Stop if clean and pages match.",
            "quick_api": "Themes: slate-light,slate-dark,editorial-light,midnight-dark. doc-setup(format:,theme:,footer:), doc-header(variant:\"editorial\"|\"hero\",authors:), cover-slide, slide, section-page, cols, grid, stack, card(num:,variant:\"panel\"|\"flat\"|\"rule\"|\"hero\"), metric(val,label:,delta:,variant:\"panel\"|\"hero\"|\"tufte\"), badge, bar-chart(items:,title:,unit:,max-val:), dot-interval, sparkline, slopegraph, small-multiples, timeline(variant:\"auto\"|\"track\"|\"cards\"), callout, comparison, table-clean(headers:,rows:,highlight-col:,num-cols:), figure-ref. See inspect(topic:\"primitives\").",
            "visual_craft": [
                "Vary layouts. Mix borderless #card(variant:\"rule\"|\"flat\",num:\"01\") with one focal #card(variant:\"hero\") or #metric(variant:\"hero\").",
                "Fill 75–85% of slides. Use #v(1fr) to pin a bottom #callout or #timeline. Embed ./assets/ SVGs via #figure-ref (*_dark.svg on dark themes).",
                "Keep #cover-slide titles <=8 words. Use 2–3 horizontal highlights (value,label,detail) or an aside. Open briefs and one-pagers with #doc-header(tag:) and a #card(variant:\"hero\") summary.",
                "Open poster-a1 with #doc-header(variant:\"hero\",authors:) and 3–4 KPIs. Balance 3 numbered variant:\"rule\" columns to end flush above a dark #card(variant:\"hero\") conclusion band.",
                "Use #table-clean(highlight-col:,num-cols:) with #badge, #bar-chart(variant:\"tufte\"), #dot-interval, #slopegraph, #small-multiples, #sparkline."
            ],
            "budgets_usable_pt": {
                "deck-16x9": "888x365pt (m36, b14, f11, footer 30.5)",
                "deck-4x3": "728x425pt (m36, b14, f11, footer 30.5)",
                "letter": "516x670pt (m48, b10.5, f8.5, footer 26)",
                "a4": "499x719pt (m48, b10.5, f8.5, footer 26)",
                "poster-a1": "1571x2271pt (m56, b21, f14, single_sheet)"
            },
            "skeletons": {
                "deck-16x9": "#import \"@sculta/doc:0.1.0\": *\n#doc-setup(format:\"deck-16x9\",footer:\"Deck\")[\n  #cover-slide(kicker:\"Topic\",title:\"Main Title\",subtitle:\"Thesis\",meta:\"Team\",highlights:((value:\"207x\",label:\"Faster\"),(value:\"20/20\",label:\"Oracle\")))\n  #slide(kicker:\"Data\",title:\"Results\")[\n    #cols(widths:(38fr,62fr))[#metric(\"4.5 ms\",label:\"Eval p50\",delta:\"207x\",variant:\"hero\")][#table-clean(headers:(\"Metric\",\"Sculta\",\"Chrome\"),rows:((\"p50\",\"4.5 ms\",\"926 ms\"),),num-cols:(1,2),highlight-col:1)]\n  ]\n]",
                "letter": "#import \"@sculta/doc:0.1.0\": *\n#doc-setup(format:\"letter\",theme:\"editorial-light\",footer:\"Brief\")[\n  #doc-header(kicker:\"RFC-001\",title:\"Brief Title\",subtitle:\"Scope.\",meta:\"Draft\",tag:\"v1.0\")\n  #callout(tone:\"info\",title:\"Decision\")[Summary.]\n  == Options\n  #table-clean(headers:(\"Item\",\"Plan\",\"Base\"),rows:((\"Cost\",\"$10k\",\"$24k\"),),num-cols:(1,2),highlight-col:1)\n]",
                "poster-a1": "#import \"@sculta/doc:0.1.0\": *\n#doc-setup(format:\"poster-a1\")[\n  #doc-header(variant:\"hero\",title:\"Field study\",authors:\"Team\")\n  #grid(columns:3,gutter:28pt)[#metric(\"42\",label:\"Sites\")][#metric(\"6\",label:\"Regions\")][#metric(\"92%\",label:\"Coverage\")]\n  #cols(gutter:28pt)[#card(num:\"01\",variant:\"rule\",title:\"Question\")[Scope]][#card(num:\"02\",variant:\"rule\",title:\"Method\")[Design]][#card(num:\"03\",variant:\"rule\",title:\"Results\")[Findings]]\n]"
            }
        }),
        "primitives" => json!({
            "topic": "primitives",
            "import": "#import \"@sculta/doc:0.1.0\": *",
            "notes": [
                "cover-slide also accepts plain strings as highlights. With a running footer, meta appears below the subtitle.",
                "comparison uses danger (red) on the left and success (green) on the right.",
                "metric cards with hero and tufte variants are not guaranteed equal height.",
                "sparkline accepts an array of numbers. An empty array draws a divider. A single value always draws a point.",
                "For bar-chart and small-multiples, value must be nonnegative and pct must be between 0 and 1 inclusive. Use dot-interval for signed data.",
                "small-multiples shares one scale by default. independent-scale: true ignores shared-max and labels each panel with its own range."
            ],
            "primitives": [
                "doc-setup(format: \"deck-16x9\"|\"deck-4x3\"|\"letter\"|\"a4\"|\"poster-a1\", theme: \"slate-light\"|\"slate-dark\"|\"editorial-light\"|\"midnight-dark\", min_font: auto, body_font: auto, safe_margin: auto, font: auto, version: none, status: \"draft\"|\"final\", date: none, single_sheet: auto, footer: none)[body]",
                "doc-header(title: \"\", subtitle: none, kicker: none, meta: none, tag: none, variant: \"editorial\"|\"hero\", authors: none, id: none)",
                "cover-slide(title: \"\", subtitle: none, kicker: none, meta: none, tag: none, highlights: ((value:, label:, detail: none, tone: auto),), aside: none, page-num: true, id: none)",
                "slide(title:, kicker:, subtitle:, footer: auto, page-num: true, id:)[body]",
                "section-page(title:, subtitle:, kicker:, id:)",
                "cols(gutter: 18pt, widths: auto, equal-height: auto, id:)[...]",
                "grid(columns: 2, gutter: 14pt, row-gutter: 14pt, equal-height: auto, id:)[...]",
                "stack(gap: 12pt, dir: ttb, id:)[...]",
                "card(title: none, num: none, density: \"normal\"|\"compact\", height: auto, accent: none, variant: \"panel\"|\"flat\"|\"rule\"|\"hero\", breakable: auto, id: none)[body]",
                "metric(value, label:, delta: none, context-note: none, denominator: none, source: none, sparkline: none, tone: \"accent\", variant: \"panel\"|\"hero\"|\"tufte\", id:)",
                "badge(label, tone: \"accent\"|\"success\"|\"warn\"|\"danger\"|\"neutral\"|\"hero\", id:)",
                "bar-chart(items: ((label:, value:, display:, pct:, tone:),), title:, unit:, max-val: auto, reference: none, source: none, n: none, denominator: none, variant: \"panel\"|\"tufte\", min-sliver: false, height: auto, id:)",
                "dot-interval(items: ((label:, value:, lo:, hi:, display:, tone:),), title:, unit:, min-val: auto, max-val: auto, zero-base: false, reference: none, source: none, n: none, variant: \"tufte\"|\"panel\", id:)",
                "sparkline(values, width: 64pt, height: 14pt, tone: \"accent\", show-endpoints: true, show-band: none, label-last: none, id:)",
                "slopegraph(items: ((label:, left:, right:, left-display:, right-display:, tone:),), left-label:, right-label:, title:, unit:, source: none, n: none, variant: \"tufte\"|\"panel\", id:)",
                "small-multiples(panels: ((title:, items:),), columns: 2, title:, unit:, shared-max: auto, independent-scale: false, gutter: 14pt, source: none, n: none, variant: \"tufte\"|\"panel\", id:)",
                "timeline(items: ((date:, title:, detail:, tone:, status: none),), variant: \"auto\"|\"track\"|\"cards\", id: none)",
                "callout(tone: \"info\"|\"warn\"|\"danger\"|\"success\", title:, variant: \"panel\"|\"hero\", height: auto, id:)[body]",
                "comparison(left-title:, right-title:, equal-height: auto, id:)[left][right]",
                "table-clean(columns: auto, headers: (), rows: (), align: auto, variant: \"minimal\"|\"boxed\"|\"tufte\", highlight-col: none, num-cols: (), id:)",
                "figure-ref(path, caption:, fit: \"contain\", width: 100%, height: auto, frame: false, id:)"
            ]
        }),
        "themes" => json!({
            "topic": "themes",
            "default_fonts": {
                "sans": "IBM Plex Sans",
                "serif": "IBM Plex Serif",
                "mono": "JetBrains Mono"
            },
            "themes": {
                "slate-light": { "bg": "#f8fafc", "surface": "#ffffff", "ink": "#0f172a", "accent": "#1d4ed8", "accent_2": "#0f766e" },
                "slate-dark": { "bg": "#0f172a", "surface": "#1e293b", "ink": "#f8fafc", "accent": "#60a5fa", "accent_2": "#2dd4bf" },
                "editorial-light": { "bg": "#faf8f5", "surface": "#ffffff", "ink": "#1c1917", "accent": "#3730a3", "accent_2": "#9a3412" },
                "midnight-dark": { "bg": "#0b1120", "surface": "#151f32", "ink": "#f1f5f9", "accent": "#38bdf8", "accent_2": "#34d399" }
            }
        }),
        "layouts" => json!({
            "topic": "layouts",
            "png_proof": "CLI --pages grid caps each tile's long edge at 900 px. With 2–4 Letter pages the two-column sheet tops out near 1438 px wide even with larger --size. Export a single page for more detail.",
            "formats": {
                "deck-16x9": "960x540pt (margin 36pt, body 14pt, title 29pt, floor 11pt)",
                "deck-4x3": "800x600pt (margin 36pt, body 14pt, title 27pt, floor 11pt)",
                "letter": "612x792pt (margin 48pt, body 10.5pt, floor 8.5pt, running footer)",
                "a4": "595.28x841.89pt (margin 48pt, body 10.5pt, floor 8.5pt, running footer)",
                "poster-a1": "1683.78x2383.94pt (margin 56pt, body 21pt, title 52pt, floor 14pt, single_sheet: true)"
            }
        }),
        "lints" => json!({
            "topic": "lints",
            "checks": {
                "OVERFLOW": "Error if text/image/shape exceeds page trim, safe margin, or owning container by > 0.5pt, or if a #slide/single-sheet poster spills past 1 physical page.",
                "COLLISION": "Error if non-nested text-text, text-image, or text-stroke intersections exceed 1.0pt^2.",
                "CONTRAST": "Error if WCAG 2.1 contrast falls below 4.5:1 (3.0:1 large/bold). Fast vector check on solid fills; lazy background raster 10th-percentile sampling over gradients, images, and partial overlaps.",
                "TYPOGRAPHY": "Warning below format font floor (11pt deck, 8.5pt letter/a4, 14pt poster-a1), < 18% whitespace, empty trailing page, or literal \\$ escape before digits; error < 6pt. Embedded SVG text on Letter must render at 6.3 pt or larger.",
                "ALIGNMENT": "Warning if same-width stacked or side-by-side sibling containers exhibit 1.0..5.0pt edge jitter.",
                "ASSET_INTEGRITY": "Error on aspect distortion > 2%, effective DPI < 48, malformed .sculta-meta.json, or root escape; warning on low DPI or a relative luminance difference > 0.65 between the sidecar background and document surface.",
                "REPRODUCIBILITY": "Error if status=\"final\" lacks version/date or if a finalized version's source/assets mutated without a version bump."
            }
        }),
        "sidecars" => json!({
            "topic": "sidecars",
            "schema_version": sculta_core::meta::SCHEMA_VERSION,
            "suffix": sculta_core::meta::SIDECAR_SUFFIX,
            "letter_svg": "At the default 516 pt content width, a 9.4-unit minimum font allows a viewBox about 770 units wide. Keep the smallest SVG text at or above 6.3 pt after scaling. Narrower embeds need larger labels.",
            "theme": "ASSET_INTEGRITY warns when palette_tokens.background differs from the document surface by more than 0.65 in relative luminance. Match dark or blueprint assets to dark themes and light assets to light themes.",
            "behavior": "Option A cross-tool handoff: #figure-ref inspects <asset>.sculta-meta.json for bounds, intrinsic_px, and palette_tokens; exports emit <artifact>.sculta-meta.json with document_version provenance and selected-page coordinates."
        }),
        "versioning" => json!({
            "topic": "versioning",
            "workflow": [
                "Drafts use status: \"draft\" (mutable version and UTC date / --date override).",
                "To lock byte-identical PDF/SVG/PNG outputs, set version: \"1.0.0\", status: \"final\", date: \"YYYY-MM-DD\" in #doc-setup and run tx(action=\"finalize\") or `sculta-doc finalize`.",
                "Rebuilding a locked version enforces locked date, Typst #datetime.today(), PDF /CreationDate, source_sha256, and accessed assets; edits require bumping `version` to a new draft."
            ]
        }),
        other => json!({
            "ok": false,
            "error": format!("unknown topic `{other}`; expected recipes, primitives, themes, layouts, lints, sidecars, or versioning")
        }),
    }
}

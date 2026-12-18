//! PDF, SVG, PNG, contact-sheet proof, and `.sculta-meta.json` sidecar export.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sculta_core::meta::{
    BoundsMeta, ProducerMeta, ScultaMeta, SemanticAnchor, VersionMeta, sha256_hex,
};
use sculta_core::proof::{RgbaImage, compose_contact_sheet, encode_png};
use typst::foundations::{Datetime, Smart};
use typst::utils::Scalar;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, Timestamp};
use typst_render::RenderOptions;
use typst_svg::SvgOptions;

use crate::frame::{ExtractedDocument, extract_document};
use crate::world::parse_iso_date;

/// Selected pages for PNG proof or SVG/PNG export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSelection {
    /// All pages in document order.
    All,
    /// Multi-page contact-sheet grid.
    Grid,
    /// Explicit 0-based page indices.
    Indices(Vec<usize>),
}

/// Output paths and optional inline PNG produced by [`write_export`].
#[derive(Debug, Clone)]
pub struct ExportArtifact {
    /// Artifact and sidecar paths written to disk.
    pub written_paths: Vec<PathBuf>,
    /// Inline PNG bytes when the exported artifact is a `.png`.
    pub inline_png: Option<Vec<u8>>,
}

/// Parses a page selector string (`None`, `"grid"`, `"1"`, `"1,3-4"`).
pub fn parse_page_selection(
    spec: Option<&str>,
    page_count: usize,
) -> Result<PageSelection, String> {
    let Some(raw) = spec.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(PageSelection::All);
    };

    if raw.eq_ignore_ascii_case("grid") {
        return Ok(PageSelection::Grid);
    }

    if page_count == 0 {
        return Err(String::from("document has zero pages"));
    }

    let mut indices = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if let Some((start_s, end_s)) = part.split_once('-') {
            let start: usize = start_s
                .trim()
                .parse()
                .map_err(|_| format!("invalid page number `{start_s}`"))?;
            let end: usize = end_s
                .trim()
                .parse()
                .map_err(|_| format!("invalid page number `{end_s}`"))?;
            if start == 0 || end == 0 || start > end || end > page_count {
                return Err(format!(
                    "page range `{part}` out of bounds (1..={page_count})"
                ));
            }
            for p in start..=end {
                indices.push(p - 1);
            }
        } else {
            let page: usize = part
                .parse()
                .map_err(|_| format!("invalid page number `{part}`"))?;
            if page == 0 || page > page_count {
                return Err(format!("page `{page}` out of bounds (1..={page_count})"));
            }
            indices.push(page - 1);
        }
    }

    if indices.is_empty() {
        return Err(String::from("page selection resolved to zero pages"));
    }
    Ok(PageSelection::Indices(indices))
}

/// Resolves a [`PageSelection`] into concrete 0-based page indices.
#[must_use]
pub fn resolve_indices(selection: &PageSelection, page_count: usize) -> Vec<usize> {
    match selection {
        PageSelection::All | PageSelection::Grid => (0..page_count).collect(),
        PageSelection::Indices(list) => list.clone(),
    }
}

/// Provenance metadata threaded into deterministic PDF headers and `.sculta-meta.json`.
#[derive(Debug, Clone, Default)]
pub struct ExportProvenance<'a> {
    /// Hex SHA-256 of the primary source document.
    pub source_sha256: &'a str,
    /// Resolved ISO-8601 UTC date (`YYYY-MM-DD`).
    pub resolved_date: &'a str,
    /// True when this version is locked in a `.sculta-lock.json` lockfile or declared final.
    pub finalized: bool,
}

/// Exports the full [`PagedDocument`] as PDF bytes with default deterministic options.
pub fn export_pdf(doc: &PagedDocument) -> Result<Vec<u8>, String> {
    export_pdf_with_options(doc, None, None)
}

/// Exports the full [`PagedDocument`] as PDF bytes with explicit stable document ID and UTC date.
pub fn export_pdf_with_options(
    doc: &PagedDocument,
    ident: Option<&str>,
    resolved_date: Option<&str>,
) -> Result<Vec<u8>, String> {
    let dt = resolved_date
        .and_then(|d| parse_iso_date(d).ok())
        .and_then(|d| Datetime::from_ymd_hms(d.year()?, d.month()?, d.day()?, 0, 0, 0))
        .unwrap_or_else(|| Datetime::from_ymd_hms(2026, 1, 1, 0, 0, 0).expect("valid fixed date"));

    let opts = PdfOptions {
        ident: match ident {
            Some(id) => Smart::Custom(id.to_owned()),
            None => Smart::Auto,
        },
        creator: Smart::Custom(Some(format!(
            "{} {}",
            crate::TOOL_NAME,
            env!("CARGO_PKG_VERSION")
        ))),
        timestamp: Some(Timestamp::new_utc(dt)),
        ..PdfOptions::default()
    };

    typst_pdf::pdf(doc, &opts).map_err(|errs| {
        errs.iter()
            .map(|d| d.message.as_str())
            .collect::<Vec<_>>()
            .join("; ")
    })
}

/// Exports one 0-based page as an SVG string.
pub fn export_svg(doc: &PagedDocument, page_index: usize) -> Result<String, String> {
    let page = doc
        .pages()
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} out of bounds"))?;
    Ok(typst_svg::svg(page, &SvgOptions::default()))
}

/// Renders one 0-based page into an unpremultiplied [`RgbaImage`] sized to `max_size_px`.
pub fn render_page_rgba(
    doc: &PagedDocument,
    page_index: usize,
    max_size_px: u32,
) -> Result<RgbaImage, String> {
    let page = doc
        .pages()
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} out of bounds"))?;
    let w_pt = page.frame.width().to_pt().max(1.0);
    let h_pt = page.frame.height().to_pt().max(1.0);
    let max_dim = w_pt.max(h_pt);
    let scale = (f64::from(max_size_px.max(64)) / max_dim).clamp(0.25, 8.0);

    let pixmap = typst_render::render(
        page,
        &RenderOptions {
            pixel_per_pt: Scalar::new(scale),
            render_bleed: false,
        },
    );
    RgbaImage::from_premultiplied_rgba(pixmap.width(), pixmap.height(), pixmap.data())
        .map_err(|e| e.to_string())
}

/// Renders either a single-page PNG or a multi-page contact-sheet PNG proof.
pub fn render_png_proof(
    doc: &PagedDocument,
    selection: &PageSelection,
    max_size_px: u32,
) -> Result<Vec<u8>, String> {
    let indices = resolve_indices(selection, doc.pages().len());
    if indices.is_empty() {
        return Err(String::from("cannot render PNG proof for 0-page document"));
    }

    if indices.len() == 1 && !matches!(selection, PageSelection::Grid) {
        let img = render_page_rgba(doc, indices[0], max_size_px)?;
        return encode_png(&img).map_err(|e| e.to_string());
    }

    let cols = if indices.len() <= 1 {
        1
    } else if indices.len() <= 4 {
        2
    } else {
        3
    };
    let cell_px = (max_size_px / u32::try_from(cols).unwrap_or(2)).clamp(220, 900);
    let mut frames = Vec::with_capacity(indices.len());
    for idx in indices {
        frames.push(render_page_rgba(doc, idx, cell_px)?);
    }
    let sheet = compose_contact_sheet(&frames, cols, 16, [241, 245, 249, 255])
        .map_err(|e| e.to_string())?;
    encode_png(&sheet).map_err(|e| e.to_string())
}

fn build_sidecar_meta(
    doc: &PagedDocument,
    extracted: &ExtractedDocument,
    prov: &ExportProvenance<'_>,
    artifact_path: &Path,
    format: &str,
    intrinsic_px: Option<[u32; 2]>,
) -> ScultaMeta {
    let first = doc.pages().first();
    let bounds = first.map(|page| BoundsMeta {
        width: page.frame.width().to_pt(),
        height: page.frame.height().to_pt(),
        intrinsic_px,
    });

    let mut semantic_anchors = BTreeMap::new();
    for (idx, page) in doc.pages().iter().enumerate() {
        let w = page.frame.width().to_pt();
        let h = page.frame.height().to_pt();
        semantic_anchors.insert(
            format!("page_{}", idx + 1),
            SemanticAnchor {
                bbox: [0.0, 0.0, w, h],
                center: Some([w / 2.0, h / 2.0]),
                ports: BTreeMap::new(),
            },
        );
    }

    for page in &extracted.pages {
        for container in &page.containers {
            let cx = (container.bbox.x0 + container.bbox.x1) / 2.0;
            let cy = (container.bbox.y0 + container.bbox.y1) / 2.0;
            semantic_anchors.insert(
                container.id.clone(),
                SemanticAnchor {
                    bbox: [
                        container.bbox.x0,
                        container.bbox.y0,
                        container.bbox.x1,
                        container.bbox.y1,
                    ],
                    center: Some([cx, cy]),
                    ports: BTreeMap::new(),
                },
            );
        }
    }

    let palette_tokens = if extracted.has_doc_setup {
        match extracted.config.theme.as_str() {
            "slate-dark" => BTreeMap::from([
                (String::from("background"), String::from("#0f172a")),
                (String::from("surface"), String::from("#1e293b")),
                (String::from("primary_ink"), String::from("#f8fafc")),
                (String::from("muted_ink"), String::from("#cbd5e1")),
                (String::from("accent"), String::from("#60a5fa")),
            ]),
            _ => BTreeMap::from([
                (String::from("background"), String::from("#f8fafc")),
                (String::from("surface"), String::from("#ffffff")),
                (String::from("primary_ink"), String::from("#0f172a")),
                (String::from("muted_ink"), String::from("#475569")),
                (String::from("accent"), String::from("#1d4ed8")),
            ]),
        }
    } else {
        BTreeMap::new()
    };

    let artifact_name = artifact_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| artifact_path.display().to_string());

    let document_version = if extracted.has_doc_setup || extracted.config.version.is_some() {
        Some(VersionMeta {
            version: extracted
                .config
                .version
                .clone()
                .unwrap_or_else(|| String::from("0.0.0-draft")),
            status: extracted.config.status.clone(),
            date: prov.resolved_date.to_owned(),
            finalized: prov.finalized,
        })
    } else {
        None
    };

    ScultaMeta {
        schema_version: String::from(sculta_core::meta::SCHEMA_VERSION),
        producer: ProducerMeta {
            tool: String::from(crate::TOOL_NAME),
            version: String::from(env!("CARGO_PKG_VERSION")),
            source_sha256: prov.source_sha256.to_owned(),
        },
        artifact_path: artifact_name,
        format: String::from(format),
        units: String::from("pt"),
        bounds,
        semantic_anchors,
        palette_tokens,
        safe_zones: Vec::new(),
        timing_cues: Vec::new(),
        keepouts_3d: Vec::new(),
        document_version,
    }
}

struct SidecarContext<'a> {
    doc: &'a PagedDocument,
    extracted: &'a ExtractedDocument,
    prov: &'a ExportProvenance<'a>,
    emit_meta: bool,
}

fn maybe_write_sidecar(
    ctx: &SidecarContext<'_>,
    out_path: &Path,
    format: &str,
    intrinsic_px: Option<[u32; 2]>,
    written_paths: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if !ctx.emit_meta {
        return Ok(());
    }
    let meta = build_sidecar_meta(
        ctx.doc,
        ctx.extracted,
        ctx.prov,
        out_path,
        format,
        intrinsic_px,
    );
    let sidecar = ScultaMeta::write_for_artifact(out_path, &meta).map_err(|e| e.to_string())?;
    written_paths.push(sidecar);
    Ok(())
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create directory `{}`: {e}", parent.display()))?;
    }
    Ok(())
}

fn format_templated_path(template: &Path, page_num_1based: usize) -> PathBuf {
    let raw = template.to_string_lossy();
    PathBuf::from(raw.replace("{n}", &page_num_1based.to_string()))
}

/// Writes an exported artifact (`.pdf`, `.svg`, or `.png`) and optional `.sculta-meta.json`.
pub fn write_export(
    doc: &PagedDocument,
    extracted: Option<&ExtractedDocument>,
    source: &str,
    out_path: &Path,
    pages: Option<&str>,
    size: u32,
    emit_meta: bool,
) -> Result<ExportArtifact, String> {
    let source_sha256 = sha256_hex(source.as_bytes());
    let prov = ExportProvenance {
        source_sha256: &source_sha256,
        resolved_date: "2026-01-01",
        finalized: false,
    };
    write_export_with_provenance(doc, extracted, &prov, out_path, pages, size, emit_meta)
}

/// Writes an exported artifact (`.pdf`, `.svg`, or `.png`) with explicit [`ExportProvenance`].
pub fn write_export_with_provenance(
    doc: &PagedDocument,
    extracted: Option<&ExtractedDocument>,
    prov: &ExportProvenance<'_>,
    out_path: &Path,
    pages: Option<&str>,
    size: u32,
    emit_meta: bool,
) -> Result<ExportArtifact, String> {
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| format!("missing file extension on `{}`", out_path.display()))?;

    let computed_extracted;
    let extracted_ref = match extracted {
        Some(ext_doc) => ext_doc,
        None => {
            computed_extracted = extract_document(doc, None);
            &computed_extracted
        }
    };

    let selection = parse_page_selection(pages, doc.pages().len())?;
    let ctx = SidecarContext {
        doc,
        extracted: extracted_ref,
        prov,
        emit_meta,
    };
    let mut written_paths = Vec::new();
    let mut inline_png = None;

    match ext.as_str() {
        "pdf" => {
            ensure_parent_dir(out_path)?;
            let version_label = extracted_ref.config.version.as_deref().unwrap_or("draft");
            let pdf_ident = format!(
                "{}:{}:{}",
                crate::TOOL_NAME,
                version_label,
                prov.source_sha256
            );
            let bytes = export_pdf_with_options(doc, Some(&pdf_ident), Some(prov.resolved_date))?;
            fs::write(out_path, bytes)
                .map_err(|e| format!("failed to write `{}`: {e}", out_path.display()))?;
            written_paths.push(out_path.to_path_buf());
            maybe_write_sidecar(&ctx, out_path, "pdf", None, &mut written_paths)?;
        }
        "svg" => {
            let indices = resolve_indices(&selection, doc.pages().len());
            if indices.is_empty() {
                return Err(String::from("cannot export SVG for 0-page document"));
            }
            let has_template = out_path.to_string_lossy().contains("{n}");
            if has_template {
                for idx in indices {
                    let target = format_templated_path(out_path, idx + 1);
                    ensure_parent_dir(&target)?;
                    let svg = export_svg(doc, idx)?;
                    fs::write(&target, svg)
                        .map_err(|e| format!("failed to write `{}`: {e}", target.display()))?;
                    written_paths.push(target.clone());
                    maybe_write_sidecar(&ctx, &target, "svg", None, &mut written_paths)?;
                }
            } else {
                ensure_parent_dir(out_path)?;
                let svg = export_svg(doc, indices[0])?;
                fs::write(out_path, svg)
                    .map_err(|e| format!("failed to write `{}`: {e}", out_path.display()))?;
                written_paths.push(out_path.to_path_buf());
                maybe_write_sidecar(&ctx, out_path, "svg", None, &mut written_paths)?;
            }
        }
        "png" => {
            let has_template = out_path.to_string_lossy().contains("{n}");
            if has_template {
                let indices = resolve_indices(&selection, doc.pages().len());
                for idx in indices {
                    let target = format_templated_path(out_path, idx + 1);
                    ensure_parent_dir(&target)?;
                    let img = render_page_rgba(doc, idx, size)?;
                    let png_bytes = encode_png(&img).map_err(|e| e.to_string())?;
                    fs::write(&target, &png_bytes)
                        .map_err(|e| format!("failed to write `{}`: {e}", target.display()))?;
                    written_paths.push(target.clone());
                    if inline_png.is_none() {
                        inline_png = Some(png_bytes);
                    }
                    maybe_write_sidecar(
                        &ctx,
                        &target,
                        "png",
                        Some([img.width, img.height]),
                        &mut written_paths,
                    )?;
                }
            } else {
                ensure_parent_dir(out_path)?;
                let png_bytes = render_png_proof(doc, &selection, size)?;
                let decoded = sculta_core::proof::decode_png(&png_bytes).ok();
                let intrinsic_px = decoded.map(|i| [i.width, i.height]);
                fs::write(out_path, &png_bytes)
                    .map_err(|e| format!("failed to write `{}`: {e}", out_path.display()))?;
                written_paths.push(out_path.to_path_buf());
                inline_png = Some(png_bytes);
                maybe_write_sidecar(&ctx, out_path, "png", intrinsic_px, &mut written_paths)?;
            }
        }
        other => {
            return Err(format!(
                "unsupported export format `.{other}` (supported: .pdf, .svg, .png)"
            ));
        }
    }

    Ok(ExportArtifact {
        written_paths,
        inline_png,
    })
}

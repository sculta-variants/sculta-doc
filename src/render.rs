//! PDF, SVG, PNG, contact-sheet proof, and `.sculta-meta.json` sidecar export.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use sculta_core::meta::{
    BoundsMeta, ProducerMeta, ScultaMeta, SemanticAnchor, VersionMeta, sha256_hex,
};
use sculta_core::proof::{RgbaImage, encode_png};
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
    render_scaled_page(doc, page_index, max_size_px).map(|(image, _)| image)
}

fn render_scaled_page(
    doc: &PagedDocument,
    page_index: usize,
    max_size_px: u32,
) -> Result<(RgbaImage, f64), String> {
    let page = doc
        .pages()
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} out of bounds"))?;
    let w_pt = page.frame.width().to_pt().max(1.0);
    let h_pt = page.frame.height().to_pt().max(1.0);
    let max_dim = w_pt.max(h_pt);
    // Typst rasterizes using an f32 scale and rounds the image dimensions separately.
    let scale = f64::from((f64::from(max_size_px.max(64)) / max_dim).clamp(0.25, 8.0) as f32);

    let pixmap = typst_render::render(
        page,
        &RenderOptions {
            pixel_per_pt: Scalar::new(scale),
            render_bleed: false,
        },
    );
    let image = RgbaImage::from_premultiplied_rgba(pixmap.width(), pixmap.height(), pixmap.data())
        .map_err(|e| e.to_string())?;
    Ok((image, scale))
}

/// Renders either a single-page PNG or a multi-page contact-sheet PNG proof.
pub fn render_png_proof(
    doc: &PagedDocument,
    selection: &PageSelection,
    max_size_px: u32,
) -> Result<Vec<u8>, String> {
    let proof = render_proof_image(doc, selection, max_size_px)?;
    encode_png(&proof.image).map_err(|e| e.to_string())
}

struct SheetPage {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    scale: f64,
}

struct PngProof {
    image: RgbaImage,
    sheet_pages: Option<BTreeMap<usize, SheetPage>>,
    single_page_idx: Option<usize>,
}

fn render_proof_image(
    doc: &PagedDocument,
    selection: &PageSelection,
    max_size_px: u32,
) -> Result<PngProof, String> {
    let indices = resolve_indices(selection, doc.pages().len());
    if indices.is_empty() {
        return Err(String::from("cannot render PNG proof for 0-page document"));
    }

    if indices.len() == 1 && !matches!(selection, PageSelection::Grid) {
        return Ok(PngProof {
            image: render_page_rgba(doc, indices[0], max_size_px)?,
            sheet_pages: None,
            single_page_idx: Some(indices[0]),
        });
    }

    let cols = if indices.len() <= 1 {
        1
    } else if indices.len() <= 4 {
        2
    } else {
        3
    };
    let cell_px = (max_size_px / cols as u32).clamp(220, 900);
    let frames = indices
        .iter()
        .map(|&idx| render_scaled_page(doc, idx, cell_px))
        .collect::<Result<Vec<_>, _>>()?;

    // The shared compositor returns only pixels. Keep its layout here with the page placements
    // so that the same offsets drive the pixel copies and the sidecar.
    const PAD: u32 = 16;
    let cell_w = frames
        .iter()
        .map(|(frame, _)| frame.width)
        .max()
        .unwrap_or(0);
    let cell_h = frames
        .iter()
        .map(|(frame, _)| frame.height)
        .max()
        .unwrap_or(0);
    let rows = u32::try_from(frames.len().div_ceil(cols)).map_err(|_| "too many grid rows")?;
    let sheet_extent = |count: u32, cell: u32| {
        cell.checked_add(PAD)
            .and_then(|stride| stride.checked_mul(count))
            .and_then(|extent| extent.checked_add(PAD))
            .ok_or("contact sheet dimensions overflow")
    };
    let width = sheet_extent(cols as u32, cell_w)?;
    let height = sheet_extent(rows, cell_h)?;
    let mut image =
        RgbaImage::new_solid(width, height, [241, 245, 249, 255]).map_err(|e| e.to_string())?;

    let mut sheet_pages = BTreeMap::new();
    for (slot, (idx, (frame, scale))) in indices.into_iter().zip(frames).enumerate() {
        let col = (slot % cols) as u32;
        let row = (slot / cols) as u32;
        let placement = SheetPage {
            x: PAD + col * (cell_w + PAD) + (cell_w - frame.width) / 2,
            y: PAD + row * (cell_h + PAD) + (cell_h - frame.height) / 2,
            width: frame.width,
            height: frame.height,
            scale,
        };
        blit_sheet_page(&mut image, &frame, &placement);
        // A page can be selected more than once, but its anchor key can only name one tile.
        sheet_pages.entry(idx + 1).or_insert(placement);
    }
    Ok(PngProof {
        image,
        sheet_pages: Some(sheet_pages),
        single_page_idx: None,
    })
}

fn blit_sheet_page(sheet: &mut RgbaImage, frame: &RgbaImage, page: &SheetPage) {
    const BORDER: [u8; 4] = [203, 213, 225, 255];
    let start = page.x as usize * 4;
    let stride = page.width as usize * 4;
    let rows = sheet.pixels.chunks_exact_mut(sheet.width as usize * 4);
    for (y, (dst, src)) in rows
        .skip(page.y as usize)
        .zip(frame.pixels.chunks_exact(stride))
        .enumerate()
    {
        let dst = &mut dst[start..start + stride];
        if y == 0 || y + 1 == page.height as usize {
            dst.as_chunks_mut::<4>().0.fill(BORDER);
        } else {
            dst.copy_from_slice(src);
            dst[..4].copy_from_slice(&BORDER);
            dst[stride - 4..].copy_from_slice(&BORDER);
        }
    }
}

enum SidecarGeometry<'a> {
    AllPages(Option<[u32; 2]>),
    SinglePage {
        page_idx: usize,
        intrinsic_px: Option<[u32; 2]>,
    },
    ContactSheet {
        size: [u32; 2],
        pages: &'a BTreeMap<usize, SheetPage>,
    },
}

fn anchor_from_bbox([x0, y0, x1, y1]: [f64; 4]) -> SemanticAnchor {
    SemanticAnchor {
        bbox: [x0, y0, x1, y1],
        center: Some([(x0 + x1) / 2.0, (y0 + y1) / 2.0]),
        ports: BTreeMap::new(),
    }
}

fn build_sidecar_meta(
    doc: &PagedDocument,
    extracted: &ExtractedDocument,
    prov: &ExportProvenance<'_>,
    artifact_path: &Path,
    format: &str,
    geometry: SidecarGeometry<'_>,
) -> ScultaMeta {
    let (units, bounds, sheet_pages, single_page_idx) = match geometry {
        SidecarGeometry::AllPages(intrinsic_px) => (
            "pt",
            doc.pages().first().map(|page| BoundsMeta {
                width: page.frame.width().to_pt(),
                height: page.frame.height().to_pt(),
                intrinsic_px,
            }),
            None,
            None,
        ),
        SidecarGeometry::SinglePage {
            page_idx,
            intrinsic_px,
        } => (
            "pt",
            doc.pages().get(page_idx).map(|page| BoundsMeta {
                width: page.frame.width().to_pt(),
                height: page.frame.height().to_pt(),
                intrinsic_px,
            }),
            None,
            Some(page_idx),
        ),
        SidecarGeometry::ContactSheet { size, pages } => (
            "px",
            Some(BoundsMeta {
                width: f64::from(size[0]),
                height: f64::from(size[1]),
                intrinsic_px: Some(size),
            }),
            Some(pages),
            None,
        ),
    };

    let mut semantic_anchors = BTreeMap::new();
    for (idx, page) in doc.pages().iter().enumerate() {
        if single_page_idx.is_some_and(|only| only != idx) {
            continue;
        }
        let bbox = if let Some(pages) = sheet_pages {
            let Some(tile) = pages.get(&(idx + 1)) else {
                continue;
            };
            [
                f64::from(tile.x),
                f64::from(tile.y),
                f64::from(tile.x + tile.width),
                f64::from(tile.y + tile.height),
            ]
        } else {
            [
                0.0,
                0.0,
                page.frame.width().to_pt(),
                page.frame.height().to_pt(),
            ]
        };
        semantic_anchors.insert(format!("page_{}", idx + 1), anchor_from_bbox(bbox));
    }

    for page in &extracted.pages {
        if single_page_idx.is_some_and(|only| (only + 1) as u32 != page.page) {
            continue;
        }
        let tile = if let Some(pages) = sheet_pages {
            let Some(tile) = pages.get(&(page.page as usize)) else {
                continue;
            };
            Some(tile)
        } else {
            None
        };
        for container in &page.containers {
            let mut bbox = [
                container.bbox.x0,
                container.bbox.y0,
                container.bbox.x1,
                container.bbox.y1,
            ];
            if let Some(tile) = tile {
                let [x0, y0, x1, y1] = bbox;
                let x = f64::from(tile.x);
                let y = f64::from(tile.y);
                bbox = [
                    x + x0 * tile.scale,
                    y + y0 * tile.scale,
                    x + x1 * tile.scale,
                    y + y1 * tile.scale,
                ];
            }
            semantic_anchors.insert(container.id.clone(), anchor_from_bbox(bbox));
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
            "editorial-light" => BTreeMap::from([
                (String::from("background"), String::from("#faf8f5")),
                (String::from("surface"), String::from("#ffffff")),
                (String::from("primary_ink"), String::from("#1c1917")),
                (String::from("muted_ink"), String::from("#57534e")),
                (String::from("accent"), String::from("#3730a3")),
            ]),
            "midnight-dark" => BTreeMap::from([
                (String::from("background"), String::from("#0b1120")),
                (String::from("surface"), String::from("#151f32")),
                (String::from("primary_ink"), String::from("#f1f5f9")),
                (String::from("muted_ink"), String::from("#cbd5e1")),
                (String::from("accent"), String::from("#38bdf8")),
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
        units: String::from(units),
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
    geometry: SidecarGeometry<'_>,
    written_paths: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if !ctx.emit_meta {
        return Ok(());
    }
    let meta = build_sidecar_meta(ctx.doc, ctx.extracted, ctx.prov, out_path, format, geometry);
    meta.validate().map_err(|e| e.to_string())?;
    let sidecar = sculta_core::meta::sidecar_path_for(out_path);
    let mut json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    json.push('\n');
    write_file_atomic(&sidecar, json.as_bytes())?;
    written_paths.push(sidecar);
    Ok(())
}

fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    ensure_parent_dir(path)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    let tmp_path = parent.join(format!(".{fname}.sculta-tmp.{}", std::process::id()));
    fs::write(&tmp_path, bytes)
        .map_err(|e| format!("failed to write staged file `{}`: {e}", tmp_path.display()))?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to publish `{}`: {err}", path.display()));
    }
    Ok(())
}

/// Validates requested output paths, formats, page selections, and duplicate targets before writing.
pub fn preflight_export_paths(
    doc: &PagedDocument,
    paths: &[String],
    pages: Option<&str>,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err(String::from("at least one export path must be provided"));
    }
    let selection = parse_page_selection(pages, doc.pages().len())?;
    let mut seen_targets = BTreeSet::new();

    for raw in paths {
        let out_path = Path::new(raw);
        let ext = out_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .ok_or_else(|| format!("missing file extension on `{}`", out_path.display()))?;
        match ext.as_str() {
            "pdf" => {
                if !seen_targets.insert(out_path.to_path_buf()) {
                    return Err(format!(
                        "duplicate export output path `{}`",
                        out_path.display()
                    ));
                }
            }
            "svg" | "png" => {
                let indices = resolve_indices(&selection, doc.pages().len());
                if indices.is_empty() {
                    return Err(format!(
                        "cannot export {} for 0-page document",
                        ext.to_ascii_uppercase()
                    ));
                }
                if out_path.to_string_lossy().contains("{n}") {
                    for idx in indices {
                        let target = format_templated_path(out_path, idx + 1);
                        if !seen_targets.insert(target.clone()) {
                            return Err(format!(
                                "duplicate export output path `{}`",
                                target.display()
                            ));
                        }
                    }
                } else if !seen_targets.insert(out_path.to_path_buf()) {
                    return Err(format!(
                        "duplicate export output path `{}`",
                        out_path.display()
                    ));
                }
            }
            other => {
                return Err(format!(
                    "unsupported export format `.{other}` (supported: .pdf, .svg, .png)"
                ));
            }
        }
    }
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
            let version_label = extracted_ref.config.version.as_deref().unwrap_or("draft");
            let pdf_ident = format!(
                "{}:{}:{}",
                crate::TOOL_NAME,
                version_label,
                prov.source_sha256
            );
            let bytes = export_pdf_with_options(doc, Some(&pdf_ident), Some(prov.resolved_date))?;
            write_file_atomic(out_path, &bytes)?;
            written_paths.push(out_path.to_path_buf());
            maybe_write_sidecar(
                &ctx,
                out_path,
                "pdf",
                SidecarGeometry::AllPages(None),
                &mut written_paths,
            )?;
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
                    let svg = export_svg(doc, idx)?;
                    write_file_atomic(&target, svg.as_bytes())?;
                    written_paths.push(target.clone());
                    maybe_write_sidecar(
                        &ctx,
                        &target,
                        "svg",
                        SidecarGeometry::SinglePage {
                            page_idx: idx,
                            intrinsic_px: None,
                        },
                        &mut written_paths,
                    )?;
                }
            } else {
                let page_idx = indices[0];
                let svg = export_svg(doc, page_idx)?;
                write_file_atomic(out_path, svg.as_bytes())?;
                written_paths.push(out_path.to_path_buf());
                maybe_write_sidecar(
                    &ctx,
                    out_path,
                    "svg",
                    SidecarGeometry::SinglePage {
                        page_idx,
                        intrinsic_px: None,
                    },
                    &mut written_paths,
                )?;
            }
        }
        "png" => {
            let has_template = out_path.to_string_lossy().contains("{n}");
            if has_template {
                let indices = resolve_indices(&selection, doc.pages().len());
                for idx in indices {
                    let target = format_templated_path(out_path, idx + 1);
                    let img = render_page_rgba(doc, idx, size)?;
                    let png_bytes = encode_png(&img).map_err(|e| e.to_string())?;
                    write_file_atomic(&target, &png_bytes)?;
                    written_paths.push(target.clone());
                    if inline_png.is_none() {
                        inline_png = Some(png_bytes);
                    }
                    maybe_write_sidecar(
                        &ctx,
                        &target,
                        "png",
                        SidecarGeometry::SinglePage {
                            page_idx: idx,
                            intrinsic_px: Some([img.width, img.height]),
                        },
                        &mut written_paths,
                    )?;
                }
            } else {
                let proof = render_proof_image(doc, &selection, size)?;
                let png_bytes = encode_png(&proof.image).map_err(|e| e.to_string())?;
                let size = [proof.image.width, proof.image.height];
                let geometry = match &proof.sheet_pages {
                    Some(pages) => SidecarGeometry::ContactSheet { size, pages },
                    None => SidecarGeometry::SinglePage {
                        page_idx: proof.single_page_idx.unwrap_or(0),
                        intrinsic_px: Some(size),
                    },
                };
                write_file_atomic(out_path, &png_bytes)?;
                written_paths.push(out_path.to_path_buf());
                inline_png = Some(png_bytes);
                maybe_write_sidecar(&ctx, out_path, "png", geometry, &mut written_paths)?;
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

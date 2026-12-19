//! Zero-ML deterministic structural linter implementing the `Sculta-Doc` checks:
//! `OVERFLOW`, `COLLISION`, `CONTRAST`, `TYPOGRAPHY`, `ALIGNMENT`, `ASSET_INTEGRITY`,
//! and `REPRODUCIBILITY`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sculta_core::lint::{
    Diagnostic, DiagnosticCode, LintReport, Location, Rect2D, Severity, SpatialItem, WCAG_AA_LARGE,
    WCAG_AA_NORMAL, contrast_ratio, find_overlaps, relative_luminance,
};
use sculta_core::meta::{ScultaMeta, VersionLockFile, sidecar_path_for};
use sculta_core::proof::RgbaImage;
use serde_json::{Value, json};
use typst::layout::{Frame, FrameItem};
use typst::utils::Scalar;
use typst_layout::PagedDocument;
use typst_render::RenderOptions;

use crate::TOOL_NAME;
use crate::frame::{
    ContainerRecord, ExtractedDocument, ExtractedPage, TextLeaf, composite_rgba_over_opaque,
};
use crate::world::{parse_iso_date, resolve_contained_path};

const OVERFLOW_TOLERANCE_PT: f64 = 0.5;
const COLLISION_MIN_AREA_PT2: f64 = 1.0;
const MIN_WHITESPACE_RATIO: f64 = 0.18;
const ASPECT_DISTORTION_LIMIT: f64 = 0.02;
const HARD_MIN_FONT_PT: f64 = 6.0;

/// External context supplied to [`lint_document_with_context`] for sidecar and lockfile checks.
#[derive(Debug, Clone, Default)]
pub struct LintContext<'a> {
    /// Optional project root directory containing referenced local assets and sidecars.
    pub root_dir: Option<&'a Path>,
    /// Hex SHA-256 of the primary Typst source under evaluation.
    pub source_sha256: &'a str,
    /// Optional hex SHA-256 of sorted accessed project includes and image assets.
    pub assets_sha256: Option<&'a str>,
    /// Optional version lockfile enforcing immutability of finalized versions.
    pub lock_file: Option<&'a VersionLockFile>,
}

/// Runs all deterministic Frame-tree checks with default context and returns a [`LintReport`].
#[must_use]
pub fn lint_document(
    doc: &PagedDocument,
    extracted: &ExtractedDocument,
    compiler_warnings: &[String],
    strict: bool,
    elapsed_ms: u64,
) -> LintReport {
    lint_document_with_context(
        doc,
        extracted,
        compiler_warnings,
        strict,
        elapsed_ms,
        &LintContext::default(),
    )
}

/// Runs all deterministic Frame-tree, sidecar, and version-lock checks and returns a [`LintReport`].
#[must_use]
pub fn lint_document_with_context(
    doc: &PagedDocument,
    extracted: &ExtractedDocument,
    compiler_warnings: &[String],
    strict: bool,
    elapsed_ms: u64,
    ctx: &LintContext<'_>,
) -> LintReport {
    let mut diagnostics = Vec::new();

    if doc.pages().is_empty() {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Overflow,
            severity: Severity::Error,
            target: None,
            location: None,
            message: String::from("Compiled document produced 0 pages."),
            measured: Some(0.0),
            limit: Some(1.0),
            hint: Some(String::from(
                "Add at least one #slide[...] or content block.",
            )),
        });
    }

    check_reproducibility(extracted, ctx, &mut diagnostics);
    check_single_sheet_ownership(extracted, &mut diagnostics);
    check_slide_page_ownership(extracted, &mut diagnostics);

    for (page_idx, page) in extracted.pages.iter().enumerate() {
        if page.width_pt < 16.0 || page.height_pt < 16.0 {
            diagnostics.push(Diagnostic {
                code: DiagnosticCode::Clipping,
                severity: Severity::Error,
                target: Some(format!("page_{}", page.page)),
                location: Some(Location {
                    page: Some(page.page),
                    line: None,
                    bbox: Some([0.0, 0.0, page.width_pt, page.height_pt]),
                }),
                message: format!(
                    "Page {} dimensions ({:.1}x{:.1}pt) are below 16pt floor.",
                    page.page, page.width_pt, page.height_pt
                ),
                measured: Some(page.width_pt.min(page.height_pt)),
                limit: Some(16.0),
                hint: Some(String::from(
                    "Use #doc-setup(format: \"deck-16x9\") or valid page dimensions.",
                )),
            });
            continue;
        }

        check_overflow(page, extracted.config.safe_margin_pt, &mut diagnostics);
        check_collisions(page, &mut diagnostics);
        check_contrast(doc, page_idx, page, &mut diagnostics);
        check_typography_page(
            page,
            &extracted.config.format,
            extracted.config.min_font_pt,
            &mut diagnostics,
        );
        check_alignment(page, &mut diagnostics);
        check_assets(page, extracted, ctx, &mut diagnostics);
    }

    check_orphan_trailing_page(extracted, &mut diagnostics);

    for warning in compiler_warnings {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Typography,
            severity: Severity::Warning,
            target: None,
            location: None,
            message: warning.clone(),
            measured: None,
            limit: None,
            hint: None,
        });
    }

    let mut report = LintReport::from_diagnostics(TOOL_NAME, strict, Some(elapsed_ms), diagnostics);
    populate_metrics_and_facts(&mut report, extracted);
    report
}

fn check_single_sheet_ownership(extracted: &ExtractedDocument, diagnostics: &mut Vec<Diagnostic>) {
    if !extracted.config.single_sheet || extracted.pages.len() <= 1 {
        return;
    }
    let count = extracted.pages.len();
    diagnostics.push(Diagnostic {
        code: DiagnosticCode::Overflow,
        severity: Severity::Error,
        target: Some(String::from("doc-setup")),
        location: Some(Location {
            page: Some(2),
            line: None,
            bbox: None,
        }),
        message: format!(
            "Single-sheet document (`{}`) spans {count} physical pages and spills onto page 2.",
            extracted.config.format
        ),
        measured: Some(count as f64),
        limit: Some(1.0),
        hint: Some(String::from(
            "Tighten card heights/spacing to fit on 1 sheet, or set `single_sheet: false` in #doc-setup for flowing multi-page output.",
        )),
    });
}

fn check_slide_page_ownership(extracted: &ExtractedDocument, diagnostics: &mut Vec<Diagnostic>) {
    let margin = extracted.config.safe_margin_pt;
    for (index, scope) in extracted.slide_scopes.iter().enumerate() {
        if scope.last_page <= scope.first_page {
            continue;
        }

        let occurrence = index + 1;
        let first_spill = scope.first_page + 1;
        let page_count = scope.last_page - scope.first_page + 1;
        let mut overshoot_pt = 0.0_f64;
        for spill_num in first_spill..=scope.last_page {
            if let Some(p) = extracted.pages.iter().find(|p| p.page == spill_num) {
                let is_last = spill_num == scope.last_page;
                let usable_h = (p.height_pt - 2.0 * margin).max(0.0);
                if is_last {
                    let max_y1 = p
                        .texts
                        .iter()
                        .filter(|t| !t.is_marginal)
                        .map(|t| t.bbox.y1)
                        .chain(
                            p.shapes
                                .iter()
                                .filter(|s| !s.is_marginal)
                                .map(|s| s.bbox.y1),
                        )
                        .chain(
                            p.images
                                .iter()
                                .filter(|i| !i.is_marginal)
                                .map(|i| i.bbox.y1),
                        )
                        .fold(margin, f64::max);
                    overshoot_pt += (max_y1 - margin).max(0.0);
                } else {
                    overshoot_pt += usable_h;
                }
            }
        }
        let target = scope
            .id
            .clone()
            .unwrap_or_else(|| format!("{} #{occurrence}", scope.role));
        let description = match &scope.id {
            Some(id) => format!("{} {id:?} (occurrence {occurrence})", scope.role),
            None => target.clone(),
        };
        let hint = if scope.role != "section-page" && overshoot_pt > 0.5 {
            format!(
                "Slide overflows by ~{overshoot_pt:.0}pt onto page {first_spill}. \
                 Trim ~{overshoot_pt:.0}pt of vertical content (tighten bullets, cards, or figure height) \
                 or split it into separate explicit slides."
            )
        } else {
            String::from("Fit the content on one page or split it into separate explicit slides.")
        };
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Overflow,
            severity: Severity::Error,
            target: Some(target),
            location: Some(Location {
                page: Some(first_spill),
                line: None,
                bbox: None,
            }),
            message: format!(
                "{description} starts on page {} and spills onto page {first_spill}. \
                 It spans {page_count} physical pages and must fit on one.",
                scope.first_page
            ),
            measured: Some(f64::from(page_count)),
            limit: Some(1.0),
            hint: Some(hint),
        });
    }
}

fn check_overflow(page: &ExtractedPage, safe_margin_pt: f64, diagnostics: &mut Vec<Diagnostic>) {
    let page_rect = Rect2D::new(0.0, 0.0, page.width_pt, page.height_pt);
    let safe_rect = if safe_margin_pt > 0.0
        && safe_margin_pt * 2.0 < page.width_pt
        && safe_margin_pt * 2.0 < page.height_pt
    {
        Some(Rect2D::new(
            safe_margin_pt,
            safe_margin_pt,
            page.width_pt - safe_margin_pt,
            page.height_pt - safe_margin_pt,
        ))
    } else {
        None
    };

    let container_map: std::collections::HashMap<&str, &ContainerRecord> =
        page.containers.iter().map(|c| (c.id.as_str(), c)).collect();

    // Track worst overflow per (scope_key, target_id) to keep diagnostics concise and precise.
    let mut best_by_target: BTreeMap<(String, String), Diagnostic> = BTreeMap::new();

    let mut record_overflow = |scope: &str,
                               target: String,
                               line: Option<u32>,
                               bbox: Rect2D,
                               amt: f64,
                               limit: f64,
                               msg: String,
                               hint: String| {
        if amt <= limit {
            return;
        }
        let key = (String::from(scope), target.clone());
        let replace = match best_by_target.get(&key) {
            Some(existing) => amt > existing.measured.unwrap_or(0.0),
            None => true,
        };
        if replace {
            best_by_target.insert(
                key,
                Diagnostic {
                    code: DiagnosticCode::Overflow,
                    severity: Severity::Error,
                    target: Some(target),
                    location: Some(Location {
                        page: Some(page.page),
                        line,
                        bbox: Some([bbox.x0, bbox.y0, bbox.x1, bbox.y1]),
                    }),
                    message: msg,
                    measured: Some(round_1(amt)),
                    limit: Some(round_1(limit)),
                    hint: Some(hint),
                },
            );
        }
    };

    for text in &page.texts {
        let trim_over = Rect2D::overflow_amount(text.bbox, page_rect);
        if trim_over > OVERFLOW_TOLERANCE_PT {
            let target = text
                .container_id
                .clone()
                .unwrap_or_else(|| format!("page_{}", page.page));
            record_overflow(
                "trim",
                target,
                text.line,
                text.bbox,
                trim_over,
                OVERFLOW_TOLERANCE_PT,
                format!("Text extends {trim_over:.1}pt outside page trim bounds."),
                String::from("Shorten text, move elements inside margins, or split across slides."),
            );
        }

        if let Some(safe) = safe_rect {
            let safe_over = Rect2D::overflow_amount(text.bbox, safe);
            let safe_tol = 2.5_f64.max(0.15 * text.font_size_pt);
            if safe_over > safe_tol {
                let target = text
                    .container_id
                    .clone()
                    .unwrap_or_else(|| format!("page_{}", page.page));
                record_overflow(
                    "safe_margin",
                    target,
                    text.line,
                    text.bbox,
                    safe_over,
                    safe_tol,
                    format!("Text extends {safe_over:.1}pt past page safe margin."),
                    String::from(
                        "Reduce content height or adjust layout spacing within safe margins.",
                    ),
                );
            }
        }

        if let Some(cid) = &text.container_id
            && let Some(container) = container_map.get(cid.as_str())
        {
            let cont_over = Rect2D::overflow_amount(text.bbox, container.bbox);
            if cont_over > OVERFLOW_TOLERANCE_PT {
                let page_free_pt = safe_rect
                    .map(|s| (s.y1 - container.bbox.y1).max(0.0))
                    .unwrap_or(0.0);
                let dx = (container.bbox.x0 - text.bbox.x0)
                    .max(text.bbox.x1 - container.bbox.x1)
                    .max(0.0);
                let dy = (container.bbox.y0 - text.bbox.y0)
                    .max(text.bbox.y1 - container.bbox.y1)
                    .max(0.0);
                let hint = if container.role == "figure-ref" {
                    format!(
                        "Container `{cid}` overflows by {cont_over:.1}pt (height {:.1}pt, {:.1}pt free below to safe margin): shorten caption or lower figure width/height.",
                        container.bbox.height(),
                        page_free_pt
                    )
                } else if dx > dy {
                    format!(
                        "Container `{cid}` overflows horizontally by {cont_over:.1}pt (width {:.1}pt): widen column/grid track or shorten value/label.",
                        container.bbox.width()
                    )
                } else {
                    format!(
                        "Container `{cid}` overflows by {cont_over:.1}pt (height {:.1}pt, {:.1}pt free below to safe margin): grow height, switch to `card(density: \"compact\")`, or cut ~{} line(s).",
                        container.bbox.height(),
                        page_free_pt,
                        ((cont_over / 15.0).ceil() as u32).max(1)
                    )
                };
                record_overflow(
                    "container",
                    cid.clone(),
                    text.line,
                    text.bbox,
                    cont_over,
                    OVERFLOW_TOLERANCE_PT,
                    format!(
                        "Text frame overflows container `{cid}` ({}) by {cont_over:.1}pt.",
                        container.role
                    ),
                    hint,
                );
            }
        }
    }

    for img in &page.images {
        let trim_over = Rect2D::overflow_amount(img.bbox, page_rect);
        if trim_over > OVERFLOW_TOLERANCE_PT {
            let target = img
                .container_id
                .clone()
                .unwrap_or_else(|| format!("page_{}.image_{}", page.page, img.id));
            record_overflow(
                "trim",
                target,
                img.line,
                img.bbox,
                trim_over,
                OVERFLOW_TOLERANCE_PT,
                format!("Image extends {trim_over:.1}pt outside page trim bounds."),
                String::from("Scale image width/height to fit inside the page."),
            );
        }

        if let Some(safe) = safe_rect {
            let safe_over = Rect2D::overflow_amount(img.bbox, safe);
            if safe_over > OVERFLOW_TOLERANCE_PT {
                let target = img
                    .container_id
                    .clone()
                    .unwrap_or_else(|| format!("page_{}.image_{}", page.page, img.id));
                record_overflow(
                    "safe_margin",
                    target,
                    img.line,
                    img.bbox,
                    safe_over,
                    OVERFLOW_TOLERANCE_PT,
                    format!("Image extends {safe_over:.1}pt past page safe margin."),
                    String::from("Constrain figure width or height within safe margins."),
                );
            }
        }

        if let Some(cid) = &img.container_id
            && let Some(container) = container_map.get(cid.as_str())
        {
            let cont_over = Rect2D::overflow_amount(img.bbox, container.bbox);
            if cont_over > OVERFLOW_TOLERANCE_PT {
                record_overflow(
                    "container",
                    cid.clone(),
                    img.line,
                    img.bbox,
                    cont_over,
                    OVERFLOW_TOLERANCE_PT,
                    format!("Image overflows container `{cid}` by {cont_over:.1}pt."),
                    String::from("Use fit: \"contain\" or decrease figure width."),
                );
            }
        }
    }

    let page_area = page_rect.area();
    for shape in &page.shapes {
        if shape.bbox.area() >= 0.99 * page_area && shape.stroke_width_pt == 0.0 {
            continue;
        }
        let trim_over = Rect2D::overflow_amount(shape.bbox, page_rect);
        if trim_over > OVERFLOW_TOLERANCE_PT {
            let target = shape
                .owns_container_id
                .clone()
                .or_else(|| shape.container_id.clone())
                .unwrap_or_else(|| format!("page_{}.shape_{}", page.page, shape.id));
            record_overflow(
                "trim",
                target,
                None,
                shape.bbox,
                trim_over,
                OVERFLOW_TOLERANCE_PT,
                format!("Shape extends {trim_over:.1}pt outside page trim bounds."),
                String::from("Resize shape or container to remain inside page bounds."),
            );
        }
    }

    diagnostics.extend(best_by_target.into_values());
}

fn check_collisions(page: &ExtractedPage, diagnostics: &mut Vec<Diagnostic>) {
    // 1. Text vs Text overlaps via R-tree (tight ink boxes + cross-line font-em boxes).
    let text_items: Vec<SpatialItem<usize>> = page
        .texts
        .iter()
        .map(|t| SpatialItem {
            id: t.id,
            rect: t.bbox,
        })
        .collect();
    let mut reported_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();

    for (id_a, id_b, area) in find_overlaps(&text_items, COLLISION_MIN_AREA_PT2) {
        let a = &page.texts[id_a];
        let b = &page.texts[id_b];
        let min_font = a.font_size_pt.min(b.font_size_pt).max(1.0);
        let same_baseline = (a.baseline_y - b.baseline_y).abs() <= 0.25 * min_font;
        if same_baseline {
            let horiz_overlap = (a.bbox.x1.min(b.bbox.x1) - a.bbox.x0.max(b.bbox.x0)).max(0.0);
            if horiz_overlap <= 0.35 * min_font {
                continue;
            }
        }
        reported_pairs.insert((id_a.min(id_b), id_a.max(id_b)));
        let target = a
            .container_id
            .clone()
            .or_else(|| b.container_id.clone())
            .unwrap_or_else(|| format!("page_{}", page.page));
        let inter = intersect_rect(a.bbox, b.bbox);
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Collision,
            severity: Severity::Error,
            target: Some(target),
            location: Some(Location {
                page: Some(page.page),
                line: a.line.or(b.line),
                bbox: Some([inter.x0, inter.y0, inter.x1, inter.y1]),
            }),
            message: format!(
                "Text runs `{}` and `{}` intersect on page {} (area {:.1}pt^2).",
                snippet(&a.text),
                snippet(&b.text),
                page.page,
                area
            ),
            measured: Some(round_1(area)),
            limit: Some(COLLISION_MIN_AREA_PT2),
            hint: Some(String::from(
                "Separate text blocks with stack/cols spacing or remove overlapping #place.",
            )),
        });
    }

    let em_text_items: Vec<SpatialItem<usize>> = page
        .texts
        .iter()
        .map(|t| SpatialItem {
            id: t.id,
            rect: t.em_bbox,
        })
        .collect();

    for (id_a, id_b, area) in find_overlaps(&em_text_items, COLLISION_MIN_AREA_PT2) {
        if reported_pairs.contains(&(id_a.min(id_b), id_a.max(id_b))) {
            continue;
        }
        let a = &page.texts[id_a];
        let b = &page.texts[id_b];
        let min_font = a.font_size_pt.min(b.font_size_pt).max(1.0);
        let same_baseline = (a.baseline_y - b.baseline_y).abs() <= 0.25 * min_font;
        if same_baseline {
            continue;
        }
        let min_em_h = a.em_bbox.height().min(b.em_bbox.height()).max(1.0);
        let vert_overlap =
            (a.em_bbox.y1.min(b.em_bbox.y1) - a.em_bbox.y0.max(b.em_bbox.y0)).max(0.0);
        if vert_overlap <= 0.15 * min_em_h {
            continue;
        }
        reported_pairs.insert((id_a.min(id_b), id_a.max(id_b)));
        let target = a
            .container_id
            .clone()
            .or_else(|| b.container_id.clone())
            .unwrap_or_else(|| format!("page_{}", page.page));
        let inter = intersect_rect(a.em_bbox, b.em_bbox);
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Collision,
            severity: Severity::Error,
            target: Some(target),
            location: Some(Location {
                page: Some(page.page),
                line: a.line.or(b.line),
                bbox: Some([inter.x0, inter.y0, inter.x1, inter.y1]),
            }),
            message: format!(
                "Font-em boxes of `{}` and `{}` overlap vertically on page {} (area {:.1}pt^2).",
                snippet(&a.text),
                snippet(&b.text),
                page.page,
                area
            ),
            measured: Some(round_1(area)),
            limit: Some(COLLISION_MIN_AREA_PT2),
            hint: Some(format!(
                "Lines overlap vertically by {vert_overlap:.1}pt (PDF font-box collision). \
                 Increase par(leading) >= 0.65em or stack(gap) >= 6pt."
            )),
        });
    }

    // 2. Text vs Image overlaps.
    for text in &page.texts {
        for img in &page.images {
            let area = text.bbox.intersection_area(&img.bbox);
            if area > COLLISION_MIN_AREA_PT2 {
                let target = text
                    .container_id
                    .clone()
                    .or_else(|| img.container_id.clone())
                    .unwrap_or_else(|| format!("page_{}", page.page));
                let inter = intersect_rect(text.bbox, img.bbox);
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::Collision,
                    severity: Severity::Error,
                    target: Some(target),
                    location: Some(Location {
                        page: Some(page.page),
                        line: text.line.or(img.line),
                        bbox: Some([inter.x0, inter.y0, inter.x1, inter.y1]),
                    }),
                    message: format!(
                        "Text `{}` overlaps image #{} on page {} (area {:.1}pt^2).",
                        snippet(&text.text),
                        img.id,
                        page.page,
                        area
                    ),
                    measured: Some(round_1(area)),
                    limit: Some(COLLISION_MIN_AREA_PT2),
                    hint: Some(String::from(
                        "Place image inside #figure-ref or separate column/stack.",
                    )),
                });
            }
        }
    }

    // 3. Text vs non-ancestor stroked shapes/lines.
    for text in &page.texts {
        for shape in &page.shapes {
            if shape.stroke_width_pt <= 0.0 {
                continue;
            }
            if shape.owns_container_id.is_some() && shape.owns_container_id == text.container_id {
                continue;
            }
            if !shape.is_line && shape.fill_rgba.is_some() {
                continue;
            }
            let area = if shape.is_line {
                text.bbox.intersection_area(&shape.bbox)
            } else {
                // Hollow stroked box borders only collide if text crosses one of the 4 edge strips.
                let pad = shape.stroke_width_pt.max(0.5);
                let b = shape.bbox;
                let edges = [
                    Rect2D::new(b.x0, b.y0, b.x1, (b.y0 + pad).min(b.y1)),
                    Rect2D::new(b.x0, (b.y1 - pad).max(b.y0), b.x1, b.y1),
                    Rect2D::new(b.x0, b.y0, (b.x0 + pad).min(b.x1), b.y1),
                    Rect2D::new((b.x1 - pad).max(b.x0), b.y0, b.x1, b.y1),
                ];
                edges
                    .iter()
                    .map(|edge| text.bbox.intersection_area(edge))
                    .fold(0.0_f64, f64::max)
            };
            if area > COLLISION_MIN_AREA_PT2 {
                let target = text
                    .container_id
                    .clone()
                    .unwrap_or_else(|| format!("page_{}", page.page));
                let inter = intersect_rect(text.bbox, shape.bbox);
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::Collision,
                    severity: Severity::Error,
                    target: Some(target),
                    location: Some(Location {
                        page: Some(page.page),
                        line: text.line,
                        bbox: Some([inter.x0, inter.y0, inter.x1, inter.y1]),
                    }),
                    message: format!(
                        "Text `{}` collides with stroked shape/line #{} on page {} (area {:.1}pt^2).",
                        snippet(&text.text),
                        shape.id,
                        page.page,
                        area
                    ),
                    measured: Some(round_1(area)),
                    limit: Some(COLLISION_MIN_AREA_PT2),
                    hint: Some(String::from("Adjust layout padding so rules/strokes do not cross text.")),
                });
            }
        }
    }
}

fn check_reproducibility(
    extracted: &ExtractedDocument,
    ctx: &LintContext<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !extracted.has_doc_setup {
        return;
    }

    let cfg = &extracted.config;
    if cfg.status != "draft" && cfg.status != "final" {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Reproducibility,
            severity: Severity::Error,
            target: Some(String::from("doc-setup")),
            location: Some(Location {
                page: Some(1),
                line: None,
                bbox: None,
            }),
            message: format!(
                "Invalid #doc-setup status `{}` (expected \"draft\" or \"final\").",
                cfg.status
            ),
            measured: None,
            limit: None,
            hint: Some(String::from("Set status: \"draft\" or status: \"final\".")),
        });
        return;
    }

    if let Some(date_str) = cfg.date.as_deref()
        && let Err(err) = parse_iso_date(date_str)
    {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Reproducibility,
            severity: Severity::Error,
            target: Some(String::from("doc-setup")),
            location: Some(Location {
                page: Some(1),
                line: None,
                bbox: None,
            }),
            message: format!("Invalid #doc-setup date `{date_str}`: {err}."),
            measured: None,
            limit: None,
            hint: Some(String::from("Use ISO UTC date format `YYYY-MM-DD`.")),
        });
    }

    let locked_entry = cfg
        .version
        .as_deref()
        .and_then(|v| ctx.lock_file.and_then(|lf| lf.versions.get(v)));

    if cfg.status == "final" {
        if cfg.version.is_none() {
            diagnostics.push(Diagnostic {
                code: DiagnosticCode::Reproducibility,
                severity: Severity::Error,
                target: Some(String::from("doc-setup")),
                location: Some(Location {
                    page: Some(1),
                    line: None,
                    bbox: None,
                }),
                message: String::from(
                    "Finalized document (`status: \"final\"`) requires an explicit `version` in #doc-setup.",
                ),
                measured: None,
                limit: None,
                hint: Some(String::from(
                    "Add `version: \"1.0.0\", date: \"YYYY-MM-DD\"` to #doc-setup.",
                )),
            });
        } else if cfg.date.is_none() && locked_entry.is_none() {
            diagnostics.push(Diagnostic {
                code: DiagnosticCode::Reproducibility,
                severity: Severity::Error,
                target: Some(String::from("doc-setup")),
                location: Some(Location {
                    page: Some(1),
                    line: None,
                    bbox: None,
                }),
                message: format!(
                    "Finalized version `{}` requires a pinned `date: \"YYYY-MM-DD\"` in #doc-setup (or existing lockfile entry).",
                    cfg.version.as_deref().unwrap_or("")
                ),
                measured: None,
                limit: None,
                hint: Some(String::from(
                    "Pin `date: \"YYYY-MM-DD\"` in #doc-setup so rebuilds are byte-identical.",
                )),
            });
        }
    }

    if let Some(ver) = cfg.version.as_deref()
        && let Some(lock) = ctx.lock_file
        && let Err(msg) = lock.verify_against(
            ver,
            &cfg.status,
            cfg.date.as_deref(),
            ctx.source_sha256,
            ctx.assets_sha256,
        )
    {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Reproducibility,
            severity: Severity::Error,
            target: Some(String::from("doc-setup")),
            location: Some(Location {
                page: Some(1),
                line: None,
                bbox: None,
            }),
            message: msg,
            measured: None,
            limit: None,
            hint: Some(String::from(
                "Bump `version` and set `status: \"draft\"` in #doc-setup before editing a finalized document.",
            )),
        });
    }
}

fn check_contrast(
    doc: &PagedDocument,
    page_idx: usize,
    page: &ExtractedPage,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut emitted_targets: BTreeSet<(Option<String>, Option<u32>)> = BTreeSet::new();
    let mut bg_raster_cache: Option<Result<(RgbaImage, f64), String>> = None;

    for text in &page.texts {
        let Some(fg_raw) = text.fill_rgba else {
            continue;
        };

        let is_large =
            text.font_size_pt >= 18.0 || (text.font_size_pt >= 14.0 && text.font_weight >= 700);
        let limit = if is_large {
            WCAG_AA_LARGE
        } else {
            WCAG_AA_NORMAL
        };

        let measured_ratio = if text_needs_pixel_sampling(page, text) {
            let raster_res = bg_raster_cache.get_or_insert_with(|| {
                render_page_background_rgba(doc, page_idx, page.width_pt, page.height_pt)
            });
            match raster_res {
                Ok((bg_img, scale)) => {
                    sample_background_contrast_p10(fg_raw, text.bbox, bg_img, *scale)
                }
                Err(_) => {
                    let bg_rgba = resolve_solid_background_behind_text(page, text);
                    let fg_comp = composite_rgba_over_opaque(fg_raw, bg_rgba);
                    contrast_ratio(
                        [fg_comp[0], fg_comp[1], fg_comp[2]],
                        [bg_rgba[0], bg_rgba[1], bg_rgba[2]],
                    )
                }
            }
        } else {
            let bg_rgba = resolve_solid_background_behind_text(page, text);
            let fg_comp = composite_rgba_over_opaque(fg_raw, bg_rgba);
            contrast_ratio(
                [fg_comp[0], fg_comp[1], fg_comp[2]],
                [bg_rgba[0], bg_rgba[1], bg_rgba[2]],
            )
        };

        if measured_ratio + 1e-6 < limit {
            let dedup_key = (text.container_id.clone(), text.line);
            if !emitted_targets.insert(dedup_key) {
                continue;
            }
            let target = text
                .container_id
                .clone()
                .unwrap_or_else(|| format!("page_{}", page.page));
            diagnostics.push(Diagnostic {
                code: DiagnosticCode::Contrast,
                severity: Severity::Error,
                target: Some(target),
                location: Some(Location {
                    page: Some(page.page),
                    line: text.line,
                    bbox: Some([text.bbox.x0, text.bbox.y0, text.bbox.x1, text.bbox.y1]),
                }),
                message: format!(
                    "WCAG contrast ratio {measured_ratio:.2}:1 for `{}` is below AA floor {limit:.1}:1.",
                    snippet(&text.text)
                ),
                measured: Some((measured_ratio * 100.0).round() / 100.0),
                limit: Some(limit),
                hint: Some(String::from(
                    "Use theme ink tokens or increase text contrast against background fill.",
                )),
            });
        }
    }
}

fn text_needs_pixel_sampling(page: &ExtractedPage, text: &TextLeaf) -> bool {
    if page.page_bg_complex {
        return true;
    }
    let text_area = text.bbox.area().max(1e-6);

    for img in &page.images {
        if img.z_index < text.z_index && text.bbox.intersection_area(&img.bbox) > 0.5 {
            return true;
        }
    }

    for shape in &page.shapes {
        if shape.z_index >= text.z_index {
            continue;
        }
        if let Some(ring) = &shape.hollow_ring {
            if ring.hits_rect(text.bbox) {
                return true;
            }
            continue;
        }
        let overlap = text.bbox.intersection_area(&shape.bbox);
        if overlap > 0.5
            && (shape.has_complex_fill || (shape.fill_rgba.is_some() && overlap < 0.98 * text_area))
        {
            return true;
        }
    }

    false
}

fn resolve_solid_background_behind_text(page: &ExtractedPage, text: &TextLeaf) -> [u8; 4] {
    let mut bg = page.page_bg_rgba;
    let text_area = text.bbox.area().max(1e-6);

    for shape in &page.shapes {
        if shape.z_index >= text.z_index {
            break;
        }
        if shape.hollow_ring.is_some() {
            continue;
        }
        if let Some(fill) = shape.fill_rgba
            && text.bbox.intersection_area(&shape.bbox) >= 0.5 * text_area
        {
            bg = composite_rgba_over_opaque(fill, bg);
        }
    }

    bg
}

fn strip_text_from_frame(frame: &mut Frame) {
    frame.retain(|item| match item {
        FrameItem::Text(_) => false,
        FrameItem::Group(group) => {
            strip_text_from_frame(&mut group.frame);
            true
        }
        _ => true,
    });
}

fn render_page_background_rgba(
    doc: &PagedDocument,
    page_idx: usize,
    width_pt: f64,
    height_pt: f64,
) -> Result<(RgbaImage, f64), String> {
    let mut bg_page = doc
        .pages()
        .get(page_idx)
        .ok_or_else(|| format!("page index {page_idx} out of bounds"))?
        .clone();
    strip_text_from_frame(&mut bg_page.frame);

    let max_dim = width_pt.max(height_pt).max(1.0);
    let scale = (1440.0 / max_dim).clamp(1.0, 2.0);
    let pixmap = typst_render::render(
        &bg_page,
        &RenderOptions {
            pixel_per_pt: Scalar::new(scale),
            render_bleed: false,
        },
    );
    let img = RgbaImage::from_premultiplied_rgba(pixmap.width(), pixmap.height(), pixmap.data())
        .map_err(|e| e.to_string())?;
    Ok((img, scale))
}

fn sample_background_contrast_p10(
    fg_raw: [u8; 4],
    bbox: Rect2D,
    bg_img: &RgbaImage,
    scale: f64,
) -> f64 {
    let max_w = f64::from(bg_img.width.max(1));
    let max_h = f64::from(bg_img.height.max(1));

    let x0 = (bbox.x0 * scale).floor().clamp(0.0, max_w - 1.0) as u32;
    let y0 = (bbox.y0 * scale).floor().clamp(0.0, max_h - 1.0) as u32;
    let x1 = ((bbox.x1 * scale).ceil() as u32)
        .max(x0 + 1)
        .min(bg_img.width.max(1));
    let y1 = ((bbox.y1 * scale).ceil() as u32)
        .max(y0 + 1)
        .min(bg_img.height.max(1));

    let step_x = ((x1 - x0) / 16).max(1);
    let step_y = ((y1 - y0) / 16).max(1);

    let mut ratios = Vec::new();
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let off = ((y as usize) * (bg_img.width as usize) + (x as usize)) * 4;
            if let Some(px) = bg_img.pixels.get(off..off + 4) {
                let raw_bg = [px[0], px[1], px[2], px[3]];
                let bg_opaque = composite_rgba_over_opaque(raw_bg, [255, 255, 255, 255]);
                let fg_comp = composite_rgba_over_opaque(fg_raw, bg_opaque);
                ratios.push(contrast_ratio(
                    [fg_comp[0], fg_comp[1], fg_comp[2]],
                    [bg_opaque[0], bg_opaque[1], bg_opaque[2]],
                ));
            }
            x += step_x;
        }
        y += step_y;
    }

    if ratios.is_empty() {
        return 21.0;
    }
    ratios.sort_by(f64::total_cmp);
    let p10_idx = (ratios.len() / 10).min(ratios.len() - 1);
    ratios[p10_idx]
}

fn check_typography_page(
    page: &ExtractedPage,
    format: &str,
    configured_min_pt: f64,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let floor = match format {
        "deck-16x9" | "deck-4x3" => configured_min_pt.max(11.0),
        "poster-a1" => 14.0,
        // `letter`, `a4`, and custom documents use an 8.5pt body/caption floor.
        _ => 8.5,
    };

    // Deduplicate small-font diagnostics per (container_id, severity_is_error).
    let mut seen: BTreeSet<(Option<String>, bool)> = BTreeSet::new();
    for text in &page.texts {
        if text.font_size_pt + 0.05 >= floor {
            continue;
        }
        let is_error = text.font_size_pt < HARD_MIN_FONT_PT;
        if !seen.insert((text.container_id.clone(), is_error)) {
            continue;
        }
        let severity = if is_error {
            Severity::Error
        } else {
            Severity::Warning
        };
        let target = text
            .container_id
            .clone()
            .unwrap_or_else(|| format!("page_{}", page.page));
        let limit = if is_error { HARD_MIN_FONT_PT } else { floor };
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Typography,
            severity,
            target: Some(target),
            location: Some(Location {
                page: Some(page.page),
                line: text.line,
                bbox: Some([text.bbox.x0, text.bbox.y0, text.bbox.x1, text.bbox.y1]),
            }),
            message: format!(
                "Font size {:.1}pt in `{}` is below {floor:.1}pt legibility floor for format `{format}`.",
                text.font_size_pt,
                snippet(&text.text)
            ),
            measured: Some(round_1(text.font_size_pt)),
            limit: Some(limit),
            hint: Some(format!("Increase text size to >= {floor:.1}pt.")),
        });
    }

    // Embedded SVG scaled text-height floor matching independent PDF oracle (`0.70 * suite min_font_pt`).
    let svg_floor = match format {
        "deck-16x9" | "deck-4x3" => configured_min_pt.max(11.0) * 0.70,
        "poster-a1" => 14.0 * 0.70,
        _ => 9.0 * 0.70,
    };
    for img in &page.images {
        let Some(svg_min) = &img.svg_min_text else {
            continue;
        };
        if svg_min.rendered_font_pt + 0.05 >= svg_floor {
            continue;
        }
        let min_width_pt =
            ((svg_floor / svg_min.raw_font_units.max(0.1)) * svg_min.viewbox_width).ceil();
        let target = img
            .container_id
            .clone()
            .unwrap_or_else(|| format!("page_{}.image_{}", page.page, img.id));
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Typography,
            severity: Severity::Error,
            target: Some(target),
            location: Some(Location {
                page: Some(page.page),
                line: img.line,
                bbox: Some([img.bbox.x0, img.bbox.y0, img.bbox.x1, img.bbox.y1]),
            }),
            message: format!(
                "Embedded SVG #{} text `{}` renders at {:.1}pt (< {:.1}pt legibility floor for format `{format}`).",
                img.id, svg_min.snippet, svg_min.rendered_font_pt, svg_floor
            ),
            measured: Some(round_1(svg_min.rendered_font_pt)),
            limit: Some(round_1(svg_floor)),
            hint: Some(format!(
                "Increase figure width to >= {min_width_pt:.0}pt or enlarge text inside the SVG."
            )),
        });
    }

    // Warn on double-escaped literal `\$` before digits (common Typst authoring bug).
    // Aggregate up to 6 unique snippets per page so agents can fix every instance in one edit.
    let mut escaped_hits: Vec<String> = Vec::new();
    let mut first_escaped: Option<&TextLeaf> = None;
    for text in &page.texts {
        if has_literal_escaped_dollar(&text.text) {
            if first_escaped.is_none() {
                first_escaped = Some(text);
            }
            let s = snippet(&text.text);
            if !escaped_hits.contains(&s) && escaped_hits.len() < 6 {
                escaped_hits.push(s);
            }
        }
    }
    if let Some(first) = first_escaped {
        let target = first
            .container_id
            .clone()
            .unwrap_or_else(|| format!("page_{}", page.page));
        let joined = escaped_hits
            .iter()
            .map(|s| format!("`{s}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let plural = if escaped_hits.len() > 1 {
            "signs"
        } else {
            "sign"
        };
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Typography,
            severity: Severity::Warning,
            target: Some(target),
            location: Some(Location {
                page: Some(page.page),
                line: first.line,
                bbox: Some([first.bbox.x0, first.bbox.y0, first.bbox.x1, first.bbox.y1]),
            }),
            message: format!("Literal backslash-escaped dollar {plural} found in {joined}."),
            measured: Some(escaped_hits.len() as f64),
            limit: Some(0.0),
            hint: Some(String::from(
                "In markup ([...]), write single `\\$2.4M`; in quoted strings (\"...\"), write plain \"$2.4M\" with no backslash.",
            )),
        });
    }

    if page.whitespace_ratio < MIN_WHITESPACE_RATIO && page.texts.len() >= 4 {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Typography,
            severity: Severity::Warning,
            target: Some(format!("page_{}", page.page)),
            location: Some(Location {
                page: Some(page.page),
                line: None,
                bbox: None,
            }),
            message: format!(
                "Page {} whitespace ratio ({:.1}%) is below 18.0% density floor.",
                page.page,
                page.whitespace_ratio * 100.0
            ),
            measured: Some((page.whitespace_ratio * 1000.0).round() / 1000.0),
            limit: Some(MIN_WHITESPACE_RATIO),
            hint: Some(String::from(
                "Split dense content across two slides or tighten copy.",
            )),
        });
    }
}

fn check_orphan_trailing_page(extracted: &ExtractedDocument, diagnostics: &mut Vec<Diagnostic>) {
    if extracted.pages.len() <= 1 {
        return;
    }
    let Some(last) = extracted.pages.last() else {
        return;
    };
    if last.slide_role.is_some() {
        return;
    }
    let body_text_count = last.texts.iter().filter(|t| !t.is_marginal).count();
    if last.body_content_area_ratio < 0.05 && body_text_count < 3 {
        diagnostics.push(Diagnostic {
            code: DiagnosticCode::Typography,
            severity: Severity::Warning,
            target: Some(format!("page_{}", last.page)),
            location: Some(Location {
                page: Some(last.page),
                line: None,
                bbox: None,
            }),
            message: format!(
                "Trailing page {} is nearly empty ({:.1}% occupied area).",
                last.page,
                last.body_content_area_ratio * 100.0
            ),
            measured: Some((last.body_content_area_ratio * 1000.0).round() / 1000.0),
            limit: Some(0.05),
            hint: Some(String::from(
                "Pull spilled trailing items back onto the prior page or expand into a full slide.",
            )),
        });
    }
}

fn check_alignment(page: &ExtractedPage, diagnostics: &mut Vec<Diagnostic>) {
    for i in 0..page.containers.len() {
        for j in (i + 1)..page.containers.len() {
            let a = &page.containers[i];
            let b = &page.containers[j];
            if a.parent_id != b.parent_id {
                continue;
            }

            let overlap_x = a.bbox.x1.min(b.bbox.x1) > a.bbox.x0.max(b.bbox.x0);
            let overlap_y = a.bbox.y1.min(b.bbox.y1) > a.bbox.y0.max(b.bbox.y0);
            let disjoint_y = a.bbox.y1 <= b.bbox.y0 + 0.1 || b.bbox.y1 <= a.bbox.y0 + 0.1;
            let disjoint_x = a.bbox.x1 <= b.bbox.x0 + 0.1 || b.bbox.x1 <= a.bbox.x0 + 0.1;

            if overlap_x && disjoint_y {
                let w_a = a.bbox.width().max(1.0);
                let w_b = b.bbox.width().max(1.0);
                let similar_width = w_a.min(w_b) / w_a.max(w_b) >= 0.7;
                let drift = (a.bbox.x0 - b.bbox.x0).abs();
                if similar_width && (1.0..=5.0).contains(&drift) {
                    diagnostics.push(Diagnostic {
                        code: DiagnosticCode::Alignment,
                        severity: Severity::Warning,
                        target: Some(b.id.clone()),
                        location: Some(Location {
                            page: Some(page.page),
                            line: None,
                            bbox: Some([b.bbox.x0, b.bbox.y0, b.bbox.x1, b.bbox.y1]),
                        }),
                        message: format!(
                            "Stacked containers `{}` and `{}` have {drift:.1}pt horizontal edge jitter.",
                            a.id, b.id
                        ),
                        measured: Some(round_1(drift)),
                        limit: Some(1.0),
                        hint: Some(format!(
                            "Align left edges of `{}` and `{}` inside the same #stack or #grid.",
                            a.id, b.id
                        )),
                    });
                }
            } else if overlap_y && disjoint_x {
                let drift = (a.bbox.y0 - b.bbox.y0).abs();
                if (1.0..=5.0).contains(&drift) {
                    diagnostics.push(Diagnostic {
                        code: DiagnosticCode::Alignment,
                        severity: Severity::Warning,
                        target: Some(b.id.clone()),
                        location: Some(Location {
                            page: Some(page.page),
                            line: None,
                            bbox: Some([b.bbox.x0, b.bbox.y0, b.bbox.x1, b.bbox.y1]),
                        }),
                        message: format!(
                            "Side-by-side containers `{}` and `{}` have {drift:.1}pt vertical top jitter.",
                            a.id, b.id
                        ),
                        measured: Some(round_1(drift)),
                        limit: Some(1.0),
                        hint: Some(format!(
                            "Align top edges of `{}` and `{}` inside the same #cols or #grid row.",
                            a.id, b.id
                        )),
                    });
                }
            }
        }
    }
}

fn check_assets(
    page: &ExtractedPage,
    extracted: &ExtractedDocument,
    ctx: &LintContext<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let format = extracted.config.format.as_str();
    let dpi_floor = match format {
        "letter" | "a4" | "poster-a1" => 144.0,
        _ => 96.0,
    };

    for img in &page.images {
        let rendered_w = img.bbox.width();
        let rendered_h = img.bbox.height();
        if img.intrinsic_w <= 0.0
            || img.intrinsic_h <= 0.0
            || rendered_w <= 0.0
            || rendered_h <= 0.0
        {
            continue;
        }

        let target = img
            .container_id
            .clone()
            .unwrap_or_else(|| format!("page_{}.image_{}", page.page, img.id));

        let intrinsic_ar = img.intrinsic_w / img.intrinsic_h;
        let rendered_ar = rendered_w / rendered_h;
        let distortion = (intrinsic_ar - rendered_ar).abs() / intrinsic_ar;
        let mut aspect_reported = false;
        if distortion > ASPECT_DISTORTION_LIMIT {
            let pct = distortion * 100.0;
            aspect_reported = true;
            diagnostics.push(Diagnostic {
                code: DiagnosticCode::AssetIntegrity,
                severity: Severity::Error,
                target: Some(target.clone()),
                location: Some(Location {
                    page: Some(page.page),
                    line: img.line,
                    bbox: Some([img.bbox.x0, img.bbox.y0, img.bbox.x1, img.bbox.y1]),
                }),
                message: format!(
                    "Image #{} aspect ratio distorted by {pct:.1}% (limit 2.0%).",
                    img.id
                ),
                measured: Some(round_1(pct)),
                limit: Some(ASPECT_DISTORTION_LIMIT * 100.0),
                hint: Some(String::from(
                    "Set only width or height, or use #figure-ref(..., fit: \"contain\").",
                )),
            });
        }

        let mut dpi_reported = false;
        if img.is_raster {
            let dpi_x = img.intrinsic_w / (rendered_w / 72.0);
            let dpi_y = img.intrinsic_h / (rendered_h / 72.0);
            let eff_dpi = dpi_x.min(dpi_y);
            if eff_dpi < dpi_floor {
                dpi_reported = true;
                let severity = if eff_dpi < 48.0 {
                    Severity::Error
                } else {
                    Severity::Warning
                };
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::AssetIntegrity,
                    severity,
                    target: Some(target.clone()),
                    location: Some(Location {
                        page: Some(page.page),
                        line: img.line,
                        bbox: Some([img.bbox.x0, img.bbox.y0, img.bbox.x1, img.bbox.y1]),
                    }),
                    message: format!(
                        "Raster image #{} effective DPI ({eff_dpi:.1}) is below {dpi_floor:.0} DPI floor.",
                        img.id
                    ),
                    measured: Some(round_1(eff_dpi)),
                    limit: Some(dpi_floor),
                    hint: Some(String::from(
                        "Provide higher-resolution raster asset or reduce display dimensions.",
                    )),
                });
            }
        }

        if let Some(root) = ctx.root_dir
            && let Some(rel) = img.asset_path.as_deref()
        {
            match resolve_contained_path(root, rel) {
                Err(err) => {
                    diagnostics.push(Diagnostic {
                        code: DiagnosticCode::AssetIntegrity,
                        severity: Severity::Error,
                        target: Some(target),
                        location: Some(Location {
                            page: Some(page.page),
                            line: img.line,
                            bbox: Some([img.bbox.x0, img.bbox.y0, img.bbox.x1, img.bbox.y1]),
                        }),
                        message: format!("Asset `{rel}` failed containment resolution: {err}."),
                        measured: None,
                        limit: None,
                        hint: Some(String::from(
                            "Keep referenced assets inside the configured root directory.",
                        )),
                    });
                }
                Ok(asset_abs) => {
                    let sidecar_path = sidecar_path_for(&asset_abs);
                    if sidecar_path.exists() {
                        match ScultaMeta::read_from_path(&sidecar_path) {
                            Err(err) => {
                                diagnostics.push(Diagnostic {
                                    code: DiagnosticCode::AssetIntegrity,
                                    severity: Severity::Error,
                                    target: Some(target),
                                    location: Some(Location {
                                        page: Some(page.page),
                                        line: img.line,
                                        bbox: Some([
                                            img.bbox.x0,
                                            img.bbox.y0,
                                            img.bbox.x1,
                                            img.bbox.y1,
                                        ]),
                                    }),
                                    message: format!(
                                        "Malformed .sculta-meta.json sidecar for `{rel}`: {err}."
                                    ),
                                    measured: None,
                                    limit: None,
                                    hint: Some(String::from(
                                        "Re-export the source asset cleanly from its upstream Sculta tool.",
                                    )),
                                });
                            }
                            Ok(meta) => {
                                check_asset_sidecar(
                                    &SidecarCheckInput {
                                        page_num: page.page,
                                        img_id: img.id,
                                        img_line: img.line,
                                        img_bbox: img.bbox,
                                        rel,
                                        target: &target,
                                        meta: &meta,
                                        extracted,
                                        dpi_floor,
                                        aspect_reported,
                                        check_sidecar_dpi: img.is_raster && !dpi_reported,
                                    },
                                    diagnostics,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

struct SidecarCheckInput<'a> {
    page_num: u32,
    img_id: usize,
    img_line: Option<u32>,
    img_bbox: Rect2D,
    rel: &'a str,
    target: &'a str,
    meta: &'a ScultaMeta,
    extracted: &'a ExtractedDocument,
    dpi_floor: f64,
    aspect_reported: bool,
    check_sidecar_dpi: bool,
}

fn check_asset_sidecar(input: &SidecarCheckInput<'_>, diagnostics: &mut Vec<Diagnostic>) {
    let page_num = input.page_num;
    let img_id = input.img_id;
    let img_line = input.img_line;
    let img_bbox = input.img_bbox;
    let rel = input.rel;
    let target = input.target;
    let meta = input.meta;
    let extracted = input.extracted;
    let dpi_floor = input.dpi_floor;
    let aspect_reported = input.aspect_reported;
    let rendered_w = img_bbox.width();
    let rendered_h = img_bbox.height();

    if let Some(bounds) = &meta.bounds
        && bounds.width > 0.0
        && bounds.height > 0.0
    {
        if !aspect_reported {
            let meta_ar = bounds.width / bounds.height;
            let rendered_ar = rendered_w / rendered_h;
            let distortion = (meta_ar - rendered_ar).abs() / meta_ar;
            if distortion > ASPECT_DISTORTION_LIMIT {
                let pct = distortion * 100.0;
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::AssetIntegrity,
                    severity: Severity::Error,
                    target: Some(target.to_owned()),
                    location: Some(Location {
                        page: Some(page_num),
                        line: img_line,
                        bbox: Some([img_bbox.x0, img_bbox.y0, img_bbox.x1, img_bbox.y1]),
                    }),
                    message: format!(
                        "Placed `{rel}` aspect ratio diverges {pct:.1}% from sidecar bounds ({:.1}x{:.1}{}).",
                        bounds.width, bounds.height, meta.units
                    ),
                    measured: Some(round_1(pct)),
                    limit: Some(ASPECT_DISTORTION_LIMIT * 100.0),
                    hint: Some(String::from(
                        "Preserve upstream sidecar aspect ratio with fit: \"contain\".",
                    )),
                });
            }
        }

        if input.check_sidecar_dpi
            && let Some([pw, ph]) = bounds.intrinsic_px
            && pw > 0
            && ph > 0
        {
            let dpi_x = f64::from(pw) / (rendered_w / 72.0);
            let dpi_y = f64::from(ph) / (rendered_h / 72.0);
            let eff_dpi = dpi_x.min(dpi_y);
            if eff_dpi < dpi_floor {
                let severity = if eff_dpi < 48.0 {
                    Severity::Error
                } else {
                    Severity::Warning
                };
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::AssetIntegrity,
                    severity,
                    target: Some(target.to_owned()),
                    location: Some(Location {
                        page: Some(page_num),
                        line: img_line,
                        bbox: Some([img_bbox.x0, img_bbox.y0, img_bbox.x1, img_bbox.y1]),
                    }),
                    message: format!(
                        "Sidecar intrinsic_px for `{rel}` (#{img_id}) yields {eff_dpi:.1} effective DPI (< {dpi_floor:.0} DPI floor)."
                    ),
                    measured: Some(round_1(eff_dpi)),
                    limit: Some(dpi_floor),
                    hint: Some(String::from(
                        "Re-export at higher pixel resolution or reduce placed dimensions.",
                    )),
                });
            }
        }
    }

    if let Some(asset_bg) = meta
        .palette_tokens
        .get("background")
        .and_then(|hex| parse_hex_rgb(hex))
    {
        if let Some(asset_ink) = meta
            .palette_tokens
            .get("primary_ink")
            .and_then(|hex| parse_hex_rgb(hex))
        {
            let internal_ratio = contrast_ratio(asset_ink, asset_bg);
            if internal_ratio + 1e-6 < WCAG_AA_NORMAL {
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::Contrast,
                    severity: Severity::Warning,
                    target: Some(target.to_owned()),
                    location: Some(Location {
                        page: Some(page_num),
                        line: img_line,
                        bbox: Some([img_bbox.x0, img_bbox.y0, img_bbox.x1, img_bbox.y1]),
                    }),
                    message: format!(
                        "Sidecar palette_tokens for `{rel}` report low internal contrast ({internal_ratio:.2}:1 < 4.5:1)."
                    ),
                    measured: Some((internal_ratio * 100.0).round() / 100.0),
                    limit: Some(WCAG_AA_NORMAL),
                    hint: Some(String::from(
                        "Adjust foreground/background tokens in the producing Sculta tool.",
                    )),
                });
            }
        }

        if extracted.has_doc_setup {
            let doc_surface = match extracted.config.theme.as_str() {
                "slate-dark" => [30, 41, 59],
                "midnight-dark" => [21, 31, 50],
                _ => [255, 255, 255],
            };
            let delta_lum = (relative_luminance(asset_bg) - relative_luminance(doc_surface)).abs();
            if delta_lum > 0.65 {
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::AssetIntegrity,
                    severity: Severity::Warning,
                    target: Some(target.to_owned()),
                    location: Some(Location {
                        page: Some(page_num),
                        line: img_line,
                        bbox: Some([img_bbox.x0, img_bbox.y0, img_bbox.x1, img_bbox.y1]),
                    }),
                    message: format!(
                        "Asset `{rel}` sidecar background clashes with document theme `{}` (luminance delta {delta_lum:.2}).",
                        extracted.config.theme
                    ),
                    measured: Some((delta_lum * 100.0).round() / 100.0),
                    limit: Some(0.65),
                    hint: Some(format!(
                        "Use a theme-matched asset variant (e.g. `*_dark.svg` on dark themes), wrap with `#figure-ref(..., frame: true)`, or switch document theme from `{}`.",
                        extracted.config.theme
                    )),
                });
            }
        }
    }
}

fn parse_hex_rgb(raw: &str) -> Option<[u8; 3]> {
    let hex = raw.trim().strip_prefix('#')?;
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some([r * 17, g * 17, b * 17])
        }
        6 | 8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some([r, g, b])
        }
        _ => None,
    }
}

fn populate_metrics_and_facts(report: &mut LintReport, extracted: &ExtractedDocument) {
    if extracted.pages.is_empty() {
        return;
    }

    report
        .metrics
        .insert(String::from("pages"), json!(extracted.pages.len()));
    let first = &extracted.pages[0];
    report.metrics.insert(
        String::from("page_width_pt"),
        json!(round_1(first.width_pt)),
    );
    report.metrics.insert(
        String::from("page_height_pt"),
        json!(round_1(first.height_pt)),
    );

    if let Some(min_ws) = extracted
        .pages
        .iter()
        .map(|p| p.whitespace_ratio)
        .reduce(f64::min)
    {
        report.metrics.insert(
            String::from("whitespace_ratio"),
            json!((min_ws * 1000.0).round() / 1000.0),
        );
    }

    if let Some(min_font) = extracted
        .pages
        .iter()
        .filter_map(|p| p.min_font_pt)
        .reduce(f64::min)
    {
        report
            .metrics
            .insert(String::from("min_font_pt"), json!(round_1(min_font)));
    }

    if !report.is_clean() {
        let anchors: Vec<Value> = report
            .errors
            .iter()
            .chain(report.warnings.iter())
            .filter_map(|d| d.target.as_ref())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|id| Value::String(id.clone()))
            .collect();
        if !anchors.is_empty() {
            report
                .facts
                .insert(String::from("anchors"), Value::Array(anchors));
        }
    }
}

fn intersect_rect(a: Rect2D, b: Rect2D) -> Rect2D {
    Rect2D::new(
        a.x0.max(b.x0),
        a.y0.max(b.y0),
        a.x1.min(b.x1),
        a.y1.min(b.y1),
    )
}

fn snippet(s: &str) -> String {
    let clean = s.trim();
    let mut out: String = clean.chars().take(28).collect();
    if clean.chars().count() > 28 {
        out.push_str("...");
    }
    out
}

fn has_literal_escaped_dollar(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes
        .windows(3)
        .any(|w| w[0] == b'\\' && w[1] == b'$' && w[2].is_ascii_digit())
}

fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

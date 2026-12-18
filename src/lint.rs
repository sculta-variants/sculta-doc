//! Zero-ML deterministic structural linter implementing the 6 `Sculta-Doc` checks:
//! `OVERFLOW`, `COLLISION`, `CONTRAST`, `TYPOGRAPHY`, `ALIGNMENT`, and `ASSET_INTEGRITY`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use sculta_core::lint::{
    Diagnostic, DiagnosticCode, LintReport, Location, Rect2D, Severity, SpatialItem, WCAG_AA_LARGE,
    WCAG_AA_NORMAL, contrast_ratio, find_overlaps,
};
use sculta_core::proof::{RgbaImage, decode_png};
use serde_json::{Value, json};
use typst_layout::PagedDocument;

use crate::TOOL_NAME;
use crate::frame::{
    ContainerRecord, ExtractedDocument, ExtractedPage, ImageLeaf, TextLeaf,
    composite_rgba_over_opaque,
};

const OVERFLOW_TOLERANCE_PT: f64 = 0.5;
const COLLISION_MIN_AREA_PT2: f64 = 1.0;
const MIN_WHITESPACE_RATIO: f64 = 0.18;
const ASPECT_DISTORTION_LIMIT: f64 = 0.02;
const HARD_MIN_FONT_PT: f64 = 6.0;

/// Runs all 6 deterministic Frame-tree checks and returns a standardized [`LintReport`].
#[must_use]
pub fn lint_document(
    doc: &PagedDocument,
    extracted: &ExtractedDocument,
    compiler_warnings: &[String],
    strict: bool,
    elapsed_ms: u64,
) -> LintReport {
    let mut diagnostics = Vec::new();
    let mut decoded_pngs: HashMap<(u32, usize), RgbaImage> = HashMap::new();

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

    for page in &extracted.pages {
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
        check_contrast(page, &mut decoded_pngs, &mut diagnostics);
        check_typography_page(
            page,
            &extracted.config.format,
            extracted.config.min_font_pt,
            &mut diagnostics,
        );
        check_alignment(page, &mut diagnostics);
        check_assets(page, &extracted.config.format, &mut diagnostics);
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

    let container_map: HashMap<&str, &ContainerRecord> =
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
                    String::from(
                        "Reduce body text, split across two containers/slides, or use card(density: \"compact\").",
                    ),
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
    // 1. Text vs Text overlaps via R-tree.
    let text_items: Vec<SpatialItem<usize>> = page
        .texts
        .iter()
        .map(|t| SpatialItem {
            id: t.id,
            rect: t.bbox,
        })
        .collect();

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

fn check_contrast(
    page: &ExtractedPage,
    decoded_pngs: &mut HashMap<(u32, usize), RgbaImage>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut emitted_targets: BTreeSet<(Option<String>, Option<u32>)> = BTreeSet::new();

    for text in &page.texts {
        let Some(fg_raw) = text.fill_rgba else {
            continue;
        };

        let bg_rgba = resolve_background_behind_text(page, text, decoded_pngs);
        let fg_comp = composite_rgba_over_opaque(fg_raw, bg_rgba);

        let fg_rgb = [fg_comp[0], fg_comp[1], fg_comp[2]];
        let bg_rgb = [bg_rgba[0], bg_rgba[1], bg_rgba[2]];
        let ratio = contrast_ratio(fg_rgb, bg_rgb);

        let is_large =
            text.font_size_pt >= 18.0 || (text.font_size_pt >= 14.0 && text.font_weight >= 700);
        let limit = if is_large {
            WCAG_AA_LARGE
        } else {
            WCAG_AA_NORMAL
        };

        if ratio + 1e-6 < limit {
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
                    "WCAG contrast ratio {ratio:.2}:1 for `{}` is below AA floor {limit:.1}:1.",
                    snippet(&text.text)
                ),
                measured: Some((ratio * 100.0).round() / 100.0),
                limit: Some(limit),
                hint: Some(String::from(
                    "Use theme ink tokens or increase text contrast against background fill.",
                )),
            });
        }
    }
}

fn resolve_background_behind_text(
    page: &ExtractedPage,
    text: &TextLeaf,
    decoded_pngs: &mut HashMap<(u32, usize), RgbaImage>,
) -> [u8; 4] {
    let mut bg = page.page_bg_rgba;
    let text_area = text.bbox.area().max(1e-6);

    // Interleave shapes and images below `text.z_index` in ascending paint order.
    let mut shape_idx = 0;
    let mut img_idx = 0;

    while shape_idx < page.shapes.len() || img_idx < page.images.len() {
        let next_shape_z = page
            .shapes
            .get(shape_idx)
            .filter(|s| s.z_index < text.z_index)
            .map(|s| s.z_index);
        let next_img_z = page
            .images
            .get(img_idx)
            .filter(|i| i.z_index < text.z_index)
            .map(|i| i.z_index);

        match (next_shape_z, next_img_z) {
            (Some(sz), Some(iz)) if sz <= iz => {
                let shape = &page.shapes[shape_idx];
                shape_idx += 1;
                if let Some(fill) = shape.fill_rgba
                    && text.bbox.intersection_area(&shape.bbox) >= 0.5 * text_area
                {
                    bg = composite_rgba_over_opaque(fill, bg);
                }
            }
            (Some(_), Some(_)) | (None, Some(_)) => {
                let img = &page.images[img_idx];
                img_idx += 1;
                if text.bbox.intersection_area(&img.bbox) >= 0.5 * text_area
                    && let Some(sampled) =
                        sample_image_region(page.page, img, text.bbox, decoded_pngs)
                {
                    bg = composite_rgba_over_opaque(sampled, bg);
                }
            }
            (Some(_), None) => {
                let shape = &page.shapes[shape_idx];
                shape_idx += 1;
                if let Some(fill) = shape.fill_rgba
                    && text.bbox.intersection_area(&shape.bbox) >= 0.5 * text_area
                {
                    bg = composite_rgba_over_opaque(fill, bg);
                }
            }
            (None, None) => break,
        }
    }

    bg
}

fn sample_image_region(
    page_num: u32,
    img: &ImageLeaf,
    text_bbox: Rect2D,
    decoded_pngs: &mut HashMap<(u32, usize), RgbaImage>,
) -> Option<[u8; 4]> {
    let key = (page_num, img.id);
    let decoded = match decoded_pngs.entry(key) {
        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::hash_map::Entry::Vacant(entry) => {
            let bytes = img.raster_png_bytes.as_ref()?;
            let parsed = decode_png(bytes).ok()?;
            entry.insert(parsed)
        }
    };
    let iw = img.bbox.width();
    let ih = img.bbox.height();
    if iw <= 0.0 || ih <= 0.0 || decoded.width == 0 || decoded.height == 0 {
        return None;
    }

    let inter = intersect_rect(text_bbox, img.bbox);
    if inter.area() <= 0.0 {
        return None;
    }

    let px_w = f64::from(decoded.width);
    let px_h = f64::from(decoded.height);
    let x0 = (((inter.x0 - img.bbox.x0) / iw) * px_w)
        .floor()
        .clamp(0.0, px_w - 1.0) as u32;
    let y0 = (((inter.y0 - img.bbox.y0) / ih) * px_h)
        .floor()
        .clamp(0.0, px_h - 1.0) as u32;
    let x1 = (((inter.x1 - img.bbox.x0) / iw) * px_w)
        .ceil()
        .clamp(1.0, px_w) as u32;
    let y1 = (((inter.y1 - img.bbox.y0) / ih) * px_h)
        .ceil()
        .clamp(1.0, px_h) as u32;

    let mut sum_r: u64 = 0;
    let mut sum_g: u64 = 0;
    let mut sum_b: u64 = 0;
    let mut sum_a: u64 = 0;
    let mut count: u64 = 0;

    let step_x = ((x1 - x0) / 16).max(1);
    let step_y = ((y1 - y0) / 16).max(1);
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let off = ((y as usize) * (decoded.width as usize) + (x as usize)) * 4;
            sum_r += u64::from(decoded.pixels[off]);
            sum_g += u64::from(decoded.pixels[off + 1]);
            sum_b += u64::from(decoded.pixels[off + 2]);
            sum_a += u64::from(decoded.pixels[off + 3]);
            count += 1;
            x += step_x;
        }
        y += step_y;
    }

    if count == 0 {
        return None;
    }
    Some([
        u8::try_from(sum_r / count).unwrap_or(255),
        u8::try_from(sum_g / count).unwrap_or(255),
        u8::try_from(sum_b / count).unwrap_or(255),
        u8::try_from(sum_a / count).unwrap_or(255),
    ])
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
    if last.slide_role.as_deref() == Some("section-page") {
        return;
    }
    if last.content_area_ratio < 0.05 && last.texts.len() < 3 {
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
                last.content_area_ratio * 100.0
            ),
            measured: Some((last.content_area_ratio * 1000.0).round() / 1000.0),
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
                let drift = (a.bbox.x0 - b.bbox.x0).abs();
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
                            "Stacked containers `{}` and `{}` have {drift:.1}pt horizontal edge jitter.",
                            a.id, b.id
                        ),
                        measured: Some(round_1(drift)),
                        limit: Some(1.0),
                        hint: Some(String::from("Align sibling left edges cleanly inside stack/grid.")),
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
                        hint: Some(String::from("Align sibling top edges inside cols/grid.")),
                    });
                }
            }
        }
    }
}

fn check_assets(page: &ExtractedPage, format: &str, diagnostics: &mut Vec<Diagnostic>) {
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
        if distortion > ASPECT_DISTORTION_LIMIT {
            let pct = distortion * 100.0;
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

        if img.is_raster {
            let dpi_x = img.intrinsic_w / (rendered_w / 72.0);
            let dpi_y = img.intrinsic_h / (rendered_h / 72.0);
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
                    target: Some(target),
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

fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

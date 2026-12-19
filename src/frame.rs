//! Deterministic Typst `Frame`-tree walker extracting page-space geometry,
//! semantic `@sculta/doc` containers, colors, fonts, and asset telemetry.

use std::collections::{BTreeSet, HashMap, HashSet};

use sculta_core::lint::Rect2D;
use typst::foundations::{Dict, StyleChain, Value};
use typst::introspection::{Location as TypstLocation, MetadataElem, Tag};
use typst::layout::{Frame, FrameItem, FrameKind, GridCell, GroupItem, Point, Transform};
use typst::model::TableCell;
use typst::pdf::{ArtifactElem, ArtifactKind};
use typst::syntax::{Source, Span};
use typst::visualize::{
    Color, Curve, CurveItem, FillRule, Geometry, ImageFormat, ImageKind, Paint,
};
use typst_layout::PagedDocument;

const OCCUPANCY_GRID_DIM: usize = 64;
const UTILIZATION_GRID_DIM: usize = 32;

/// Document-level configuration extracted from `#doc-setup(...)` metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct DocConfigMeta {
    /// Layout format preset (`deck-16x9`, `deck-4x3`, `letter`, `a4`, `poster-a1`, or `custom`).
    pub format: String,
    /// Theme name (`slate-light`, `slate-dark`, or `custom`).
    pub theme: String,
    /// Configured minimum body font size in typographic points.
    pub min_font_pt: f64,
    /// Configured safe page margin in typographic points.
    pub safe_margin_pt: f64,
    /// Declared document version string when provided in `#doc-setup`.
    pub version: Option<String>,
    /// Document lifecycle status (`"draft"` or `"final"`).
    pub status: String,
    /// Pinned ISO date (`YYYY-MM-DD`) declared in `#doc-setup`, if any.
    pub date: Option<String>,
    /// True when the document promises to fit on a single physical sheet (default for `poster-a1`).
    pub single_sheet: bool,
}

impl Default for DocConfigMeta {
    fn default() -> Self {
        Self {
            format: String::from("custom"),
            theme: String::from("custom"),
            min_font_pt: 8.5,
            safe_margin_pt: 0.0,
            version: None,
            status: String::from("draft"),
            date: None,
            single_sheet: false,
        }
    }
}

/// Tagged semantic container (`card`, `metric`, `callout`, `table-clean`, `figure-ref`)
/// with resolved page-space bounds and content utilization.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerRecord {
    /// Deterministic or user-specified `sculta_id`.
    pub id: String,
    /// Semantic container role name.
    pub role: String,
    /// Relative asset path when tagged by `#figure-ref`.
    pub asset_path: Option<String>,
    /// 1-based page number.
    pub page: u32,
    /// Page-space bounding rectangle in points.
    pub bbox: Rect2D,
    /// Enclosing container ID if nested.
    pub parent_id: Option<String>,
    /// Paint-order index at container entry.
    pub z_index: usize,
    /// True when the Typst group specifies a clip curve.
    pub clipped: bool,
    /// Percentage of container area occupied by owned text and image content.
    pub utilization_pct: f64,
}

/// Minimum tall-glyph text discovered inside an embedded SVG image after placement scaling.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgMinText {
    /// Rendered font size in points at the placed image scale.
    pub rendered_font_pt: f64,
    /// Effective font size in SVG viewBox user units (including ancestor `scale(...)`).
    pub raw_font_units: f64,
    /// SVG viewBox width (or intrinsic width fallback) in user units.
    pub viewbox_width: f64,
    /// Short snippet of the offending SVG text label.
    pub snippet: String,
}

/// Flattened text run leaf with resolved page-space bounds, baseline, font, and fill.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLeaf {
    /// Sequential per-page leaf index.
    pub id: usize,
    /// 1-based page number.
    pub page: u32,
    /// Paint-order z-index on this page.
    pub z_index: usize,
    /// Page-space glyph bounding box in points.
    pub bbox: Rect2D,
    /// Page-space font-em bounding box (ascender to descender) matching PDF font-box checks.
    pub em_bbox: Rect2D,
    /// Transformed baseline Y coordinate in points.
    pub baseline_y: f64,
    /// Plain text content of the run.
    pub text: String,
    /// Resolved font family name.
    pub font_family: String,
    /// Font size in points.
    pub font_size_pt: f64,
    /// Numeric font weight (`100..=900`).
    pub font_weight: u16,
    /// Solid fill RGBA color if solid paint.
    pub fill_rgba: Option<[u8; 4]>,
    /// Immediately enclosing semantic container ID.
    pub container_id: Option<String>,
    /// Immediately enclosing semantic container role.
    pub container_role: Option<String>,
    /// 1-based source line in the main document, when resolvable.
    pub line: Option<u32>,
    /// True when emitted inside a repeating page header, footer, or background artifact.
    pub is_marginal: bool,
}

/// Flattened hollow border-ring curve stored in page-space coordinates so interior
/// text skips its stroke color while text overlapping the border band still checks contrast.
#[derive(Debug, Clone, PartialEq)]
pub struct HollowRing {
    /// Closed flattened subpaths in page-space typographic points.
    pub subpaths: Vec<Vec<(f64, f64)>>,
    /// True when the curve uses `FillRule::EvenOdd`; false for `FillRule::NonZero`.
    pub is_even_odd: bool,
}

impl HollowRing {
    /// Returns true if any point on a 3x3 grid over `rect` (corners inset `0.25pt`)
    /// lies inside the filled ring band.
    #[must_use]
    pub fn hits_rect(&self, rect: Rect2D) -> bool {
        let w = rect.width();
        let h = rect.height();
        if w <= 0.0 || h <= 0.0 {
            return false;
        }
        let dx = (w * 0.25).min(0.25);
        let dy = (h * 0.25).min(0.25);
        let xs = [rect.x0 + dx, 0.5 * (rect.x0 + rect.x1), rect.x1 - dx];
        let ys = [rect.y0 + dy, 0.5 * (rect.y0 + rect.y1), rect.y1 - dy];
        for &py in &ys {
            for &px in &xs {
                if point_in_subpaths(&self.subpaths, px, py, self.is_even_odd) {
                    return true;
                }
            }
        }
        false
    }
}

/// Flattened vector shape leaf with page-space bounds, fill, and stroke metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeLeaf {
    /// Sequential per-page leaf index.
    pub id: usize,
    /// 1-based page number.
    pub page: u32,
    /// Paint-order z-index on this page.
    pub z_index: usize,
    /// Page-space shape bounding box in points (including stroke).
    pub bbox: Rect2D,
    /// Solid fill RGBA color if present.
    pub fill_rgba: Option<[u8; 4]>,
    /// True when shape fill uses a non-solid gradient or tiling pattern.
    pub has_complex_fill: bool,
    /// Hollow border-ring geometry when Typst emits a rounded stroke as a filled curve.
    pub hollow_ring: Option<HollowRing>,
    /// Solid stroke RGBA color if present.
    pub stroke_rgba: Option<[u8; 4]>,
    /// Stroke thickness in points (`0.0` if unstroked).
    pub stroke_width_pt: f64,
    /// True when the shape is a straight line segment.
    pub is_line: bool,
    /// Enclosing semantic container ID.
    pub container_id: Option<String>,
    /// Container ID if this shape draws that container's own outer frame fill/border.
    pub owns_container_id: Option<String>,
    /// True when emitted inside a repeating page header, footer, or background artifact.
    pub is_marginal: bool,
}

/// Flattened image leaf with intrinsic size and optional `#figure-ref` asset path.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageLeaf {
    /// Sequential per-page leaf index.
    pub id: usize,
    /// 1-based page number.
    pub page: u32,
    /// Paint-order z-index on this page.
    pub z_index: usize,
    /// Page-space placed image bounding box in points.
    pub bbox: Rect2D,
    /// Intrinsic image width (pixels for raster, points for SVG/PDF).
    pub intrinsic_w: f64,
    /// Intrinsic image height (pixels for raster, points for SVG/PDF).
    pub intrinsic_h: f64,
    /// True for raster formats (PNG, JPEG, GIF, WebP); false for vector (SVG, PDF).
    pub is_raster: bool,
    /// Minimum tall-glyph text measured inside an embedded SVG image, if present.
    pub svg_min_text: Option<SvgMinText>,
    /// Relative asset path recorded by `#figure-ref` when inside one.
    pub asset_path: Option<String>,
    /// Enclosing semantic container ID.
    pub container_id: Option<String>,
    /// 1-based source line in the main document, when resolvable.
    pub line: Option<u32>,
    /// True when emitted inside a repeating page header, footer, or background artifact.
    pub is_marginal: bool,
}

/// Extracted structural and visual geometry for one compiled page.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedPage {
    /// 1-based page number.
    pub page: u32,
    /// Page width in points.
    pub width_pt: f64,
    /// Page height in points.
    pub height_pt: f64,
    /// Opaque page background RGBA color.
    pub page_bg_rgba: [u8; 4],
    /// True when page fill uses a gradient or tiling paint.
    pub page_bg_complex: bool,
    /// Slide or section-page role if tagged on this page.
    pub slide_role: Option<String>,
    /// Slide identifier if explicitly specified.
    pub slide_id: Option<String>,
    /// Fraction of safe-region area unoccupied by content (`0.0..=1.0`).
    pub whitespace_ratio: f64,
    /// Fraction of safe-region area occupied by content (`0.0..=1.0`).
    pub content_area_ratio: f64,
    /// Fraction of safe-region area occupied by non-marginal body content (`0.0..=1.0`).
    pub body_content_area_ratio: f64,
    /// Minimum font size observed across non-empty text runs on this page.
    pub min_font_pt: Option<f64>,
    /// Semantic containers on this page.
    pub containers: Vec<ContainerRecord>,
    /// Non-empty text runs in paint order.
    pub texts: Vec<TextLeaf>,
    /// Vector shapes in paint order.
    pub shapes: Vec<ShapeLeaf>,
    /// Embedded images in paint order.
    pub images: Vec<ImageLeaf>,
}

/// Full deterministic geometry extraction across all pages of a compiled document.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedDocument {
    /// Parsed `#doc-setup` metadata (or defaults if omitted).
    pub config: DocConfigMeta,
    /// Whether `#doc-setup` metadata was detected.
    pub has_doc_setup: bool,
    /// Extracted per-page geometry and telemetry.
    pub pages: Vec<ExtractedPage>,
    /// Explicit slide and section-page extents in physical page order.
    pub slide_scopes: Vec<SlideScope>,
    /// Sorted set of font family names referenced in the compiled frames.
    pub fonts: BTreeSet<String>,
}

/// Physical pages spanned by one explicit slide or section page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideScope {
    /// Semantic role declared by the stdlib helper.
    pub role: String,
    /// Author-supplied identifier, when present.
    pub id: Option<String>,
    /// Physical page on which the scope opens.
    pub first_page: u32,
    /// Last physical page containing the scope, including deferred content.
    pub last_page: u32,
}

#[derive(Default)]
struct SlideBoundaries {
    starts: Vec<(TypstLocation, u32, String, Option<String>)>,
    ends: HashMap<TypstLocation, u32>,
    deferred_scopes: Vec<(TypstLocation, TypstLocation)>,
    deferred_end_pages: HashMap<TypstLocation, u32>,
}

impl SlideBoundaries {
    fn record_end(&mut self, scope: TypstLocation, page: u32) {
        self.ends
            .entry(scope)
            .and_modify(|last| *last = (*last).max(page))
            .or_insert(page);
    }

    fn record_deferred_page(&mut self, parent: TypstLocation, page: u32) {
        self.deferred_end_pages
            .entry(parent)
            .and_modify(|last| *last = (*last).max(page))
            .or_insert(page);
    }

    fn into_scopes(mut self) -> Vec<SlideScope> {
        for (item, scope) in self.deferred_scopes {
            if let Some(last_page) = self.ends.get_mut(&scope)
                && let Some(item_page) = self.deferred_end_pages.get(&item)
            {
                *last_page = (*last_page).max(*item_page);
            }
        }

        self.starts
            .into_iter()
            .filter_map(|(scope, first_page, role, id)| {
                let last_page = (*self.ends.get(&scope)?).max(first_page);
                Some(SlideScope {
                    role,
                    id,
                    first_page,
                    last_page,
                })
            })
            .collect()
    }
}

/// Extracts page-space geometry, semantic container bounds, colors, and assets from `doc`.
#[must_use]
pub fn extract_document(doc: &PagedDocument, main_source: Option<&Source>) -> ExtractedDocument {
    let mut config = DocConfigMeta::default();
    let mut has_doc_setup = false;
    let mut fonts = BTreeSet::new();
    let mut pages = Vec::with_capacity(doc.pages().len());
    let mut slide_boundaries = SlideBoundaries::default();

    // First pre-scan root tags or allow page walk to capture `doc_config` immediately
    // so page 1's whitespace calculation has the exact `safe_margin_pt`.
    for page in doc.pages() {
        scan_doc_config(&page.frame, &mut config, &mut has_doc_setup);
        if has_doc_setup {
            break;
        }
    }

    // Pre-scan all pages for GridCell/TableCell tag locations so split cell fragments
    // (which carry `group.parent = Some(...)` in Typst 0.15) are not misclassified as
    // out-of-flow deferred insertions (footnotes or floating `place` elements).
    let mut grid_cell_parents = HashSet::new();
    for page in doc.pages() {
        scan_grid_cell_parents(&page.frame, &mut grid_cell_parents);
    }

    for (idx, page) in doc.pages().iter().enumerate() {
        let page_num = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        let width_pt = page.frame.width().to_pt();
        let height_pt = page.frame.height().to_pt();
        let page_fill = page.fill_or_white();
        let page_bg_complex = matches!(page_fill, Some(Paint::Gradient(_) | Paint::Tiling(_)));
        let page_bg_rgba = page_fill
            .as_ref()
            .and_then(paint_to_rgba)
            .map(|c| composite_rgba_over_opaque(c, [255, 255, 255, 255]))
            .unwrap_or([255, 255, 255, 255]);

        let mut walker = PageWalker {
            page_num,
            main_source,
            config: &mut config,
            has_doc_setup: &mut has_doc_setup,
            fonts: &mut fonts,
            slide_role: None,
            slide_id: None,
            slide_boundaries: &mut slide_boundaries,
            grid_cell_parents: &grid_cell_parents,
            page_scope_state: PageScopeState::default(),
            z_counter: 0,
            role_seq: 0,
            seen_container_tags: HashSet::new(),
            container_stack: Vec::new(),
            containers: Vec::new(),
            texts: Vec::new(),
            shapes: Vec::new(),
            images: Vec::new(),
        };

        walker.walk_frame(&page.frame, Transform::identity(), None, None, false);
        walker.finish_page_slide_ends();

        let mut extracted_page = ExtractedPage {
            page: page_num,
            width_pt,
            height_pt,
            page_bg_rgba,
            page_bg_complex,
            slide_role: walker.slide_role,
            slide_id: walker.slide_id,
            whitespace_ratio: 1.0,
            content_area_ratio: 0.0,
            body_content_area_ratio: 0.0,
            min_font_pt: None,
            containers: walker.containers,
            texts: walker.texts,
            shapes: walker.shapes,
            images: walker.images,
        };

        compute_page_metrics(&mut extracted_page, config.safe_margin_pt);
        pages.push(extracted_page);
    }

    ExtractedDocument {
        config,
        has_doc_setup,
        pages,
        slide_scopes: slide_boundaries.into_scopes(),
        fonts,
    }
}

fn scan_doc_config(frame: &Frame, config: &mut DocConfigMeta, found: &mut bool) {
    for (_, item) in frame.items() {
        if *found {
            return;
        }
        match item {
            FrameItem::Tag(Tag::Start(content, _)) => {
                if let Some(meta) = content.to_packed::<MetadataElem>()
                    && let Value::Dict(dict) = &meta.value
                    && dict_bool(dict, "sculta_doc_config") == Some(true)
                {
                    apply_doc_config_dict(dict, config);
                    *found = true;
                    return;
                }
            }
            FrameItem::Group(group) => scan_doc_config(&group.frame, config, found),
            _ => {}
        }
    }
}

fn scan_grid_cell_parents(frame: &Frame, parents: &mut HashSet<TypstLocation>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Tag(Tag::Start(content, _)) => {
                if (content.to_packed::<GridCell>().is_some()
                    || content.to_packed::<TableCell>().is_some())
                    && let Some(loc) = content.location()
                {
                    parents.insert(loc);
                }
            }
            FrameItem::Group(group) => scan_grid_cell_parents(&group.frame, parents),
            _ => {}
        }
    }
}

struct ActiveContainer {
    id: String,
    role: String,
    asset_path: Option<String>,
    bbox: Rect2D,
}

struct ContainerTagMatch {
    role: String,
    id: String,
    asset_path: Option<String>,
    location: TypstLocation,
}

#[derive(Default)]
struct PageScopeState {
    /// Active marginal `ArtifactElem` locations (`Header`, `Footer`, `Background`)
    /// so repeating page chrome never counts as slide/body content on a page.
    marginal_artifacts: Vec<TypstLocation>,
    /// True once any non-marginal, non-insertion content item or slide start has been
    /// visited on this page.
    seen_in_flow_content: bool,
    /// True once any non-marginal content item at all (including out-of-flow floats
    /// and footnotes, or slide starts) has been visited on this page.
    seen_any_content: bool,
    /// `sculta_slide_end` scopes seen before any non-marginal in-flow content on this
    /// page. Resolved at the end of the page walk: if any non-marginal content appears
    /// on this page, these tags preceded this page (`Item::Tags` or `work.tags`
    /// migration) and belong to `page_num - 1`; otherwise this is a blank page created
    /// by the slide and they belong to `page_num`.
    leading_ends: Vec<TypstLocation>,
}

struct PageWalker<'a> {
    page_num: u32,
    main_source: Option<&'a Source>,
    config: &'a mut DocConfigMeta,
    has_doc_setup: &'a mut bool,
    fonts: &'a mut BTreeSet<String>,
    slide_role: Option<String>,
    slide_id: Option<String>,
    slide_boundaries: &'a mut SlideBoundaries,
    grid_cell_parents: &'a HashSet<TypstLocation>,
    page_scope_state: PageScopeState,
    z_counter: usize,
    role_seq: usize,
    seen_container_tags: HashSet<TypstLocation>,
    container_stack: Vec<ActiveContainer>,
    containers: Vec<ContainerRecord>,
    texts: Vec<TextLeaf>,
    shapes: Vec<ShapeLeaf>,
    images: Vec<ImageLeaf>,
}

impl PageWalker<'_> {
    fn note_page_content(&mut self, in_insertion: bool) {
        if !self.page_scope_state.marginal_artifacts.is_empty() {
            return;
        }
        self.page_scope_state.seen_any_content = true;
        if !in_insertion {
            self.page_scope_state.seen_in_flow_content = true;
        }
    }

    fn finish_page_slide_ends(&mut self) {
        let end_page = if self.page_scope_state.seen_any_content {
            self.page_num.saturating_sub(1).max(1)
        } else {
            self.page_num
        };
        for scope in std::mem::take(&mut self.page_scope_state.leading_ends) {
            self.slide_boundaries.record_end(scope, end_page);
        }
    }

    fn walk_frame(
        &mut self,
        frame: &Frame,
        ts: Transform,
        clip_rect: Option<Rect2D>,
        mut owner_container_idx: Option<usize>,
        in_insertion: bool,
    ) {
        for (pos, item) in frame.items() {
            match item {
                FrameItem::Group(group) => {
                    let child_ts = ts
                        .pre_concat(Transform::translate(pos.x, pos.y))
                        .pre_concat(group.transform);
                    self.visit_group(group, child_ts, clip_rect, in_insertion);
                }
                FrameItem::Text(text) => {
                    self.note_page_content(in_insertion);
                    let item_ts = ts.pre_concat(Transform::translate(pos.x, pos.y));
                    self.visit_text(text, item_ts, clip_rect);
                }
                FrameItem::Shape(shape, span) => {
                    self.note_page_content(in_insertion);
                    let item_ts = ts.pre_concat(Transform::translate(pos.x, pos.y));
                    self.visit_shape(shape, *span, item_ts, clip_rect, &mut owner_container_idx);
                }
                FrameItem::Image(image, size, span) => {
                    self.note_page_content(in_insertion);
                    let item_ts = ts.pre_concat(Transform::translate(pos.x, pos.y));
                    self.visit_image(image, *size, *span, item_ts, clip_rect);
                }
                FrameItem::Tag(Tag::Start(content, _)) => {
                    self.visit_start_tag(content, in_insertion);
                }
                FrameItem::Tag(Tag::End(loc, ..)) => {
                    if let Some(pos) = self
                        .page_scope_state
                        .marginal_artifacts
                        .iter()
                        .rposition(|active| active == loc)
                    {
                        self.page_scope_state.marginal_artifacts.remove(pos);
                    }
                }
                FrameItem::Link(..) => {
                    self.note_page_content(in_insertion);
                }
            }
        }
    }

    fn visit_group(
        &mut self,
        group: &GroupItem,
        child_ts: Transform,
        clip_rect: Option<Rect2D>,
        in_insertion: bool,
    ) {
        // Typst attaches each laid-out footnote and floating place fragment (and split
        // GridCell/TableCell fragments) to its parent reference. Only treat non-cell
        // parents as out-of-flow deferred insertions so spilled grid/cols/table cells
        // advance `seen_in_flow_content` on the spillover page.
        let is_deferred_insertion = group
            .parent
            .is_some_and(|parent| !self.grid_cell_parents.contains(&parent.location));
        if is_deferred_insertion && let Some(parent) = group.parent {
            self.slide_boundaries
                .record_deferred_page(parent.location, self.page_num);
        }
        let child_in_insertion = in_insertion || is_deferred_insertion;

        let group_bbox = transform_rect(
            0.0,
            0.0,
            group.frame.width().to_pt(),
            group.frame.height().to_pt(),
            child_ts,
        );
        let child_clip = if group.clip.is_some() {
            Some(match clip_rect {
                Some(outer) => intersect_bounds(outer, group_bbox),
                None => group_bbox,
            })
        } else {
            clip_rect
        };

        if let Some(tag) = find_container_tag(&group.frame, &self.seen_container_tags) {
            self.seen_container_tags.insert(tag.location);
            self.role_seq += 1;
            let id = if tag.id.is_empty() {
                format!(
                    "slide_{:02}.{}_{:02}",
                    self.page_num, tag.role, self.role_seq
                )
            } else {
                tag.id
            };
            let parent_id = self.container_stack.last().map(|c| c.id.clone());
            let z_index = self.z_counter;
            self.containers.push(ContainerRecord {
                id: id.clone(),
                role: tag.role.clone(),
                asset_path: tag.asset_path.clone(),
                page: self.page_num,
                bbox: group_bbox,
                parent_id,
                z_index,
                clipped: group.clip.is_some(),
                utilization_pct: 0.0,
            });
            self.container_stack.push(ActiveContainer {
                id,
                role: tag.role,
                asset_path: tag.asset_path,
                bbox: group_bbox,
            });
            let active_idx = self.container_stack.len() - 1;
            self.walk_frame(
                &group.frame,
                child_ts,
                child_clip,
                Some(active_idx),
                child_in_insertion,
            );
            self.container_stack.pop();
        } else {
            self.walk_frame(&group.frame, child_ts, child_clip, None, child_in_insertion);
        }

        if !child_in_insertion
            && group.frame.kind() == FrameKind::Hard
            && group.frame.items().next().is_none()
            && (group.frame.width().to_pt() > 0.0 || group.frame.height().to_pt() > 0.0)
        {
            self.note_page_content(false);
        }
    }

    fn visit_start_tag(&mut self, content: &typst::foundations::Content, in_insertion: bool) {
        if let Some(artifact) = content.to_packed::<ArtifactElem>()
            && matches!(
                artifact.kind.get(StyleChain::default()),
                ArtifactKind::Header | ArtifactKind::Footer | ArtifactKind::Background
            )
            && let Some(loc) = content.location()
        {
            self.page_scope_state.marginal_artifacts.push(loc);
            return;
        }

        let Some(meta) = content.to_packed::<MetadataElem>() else {
            return;
        };
        let Value::Dict(dict) = &meta.value else {
            return;
        };

        if dict_bool(dict, "sculta_doc_config") == Some(true) {
            apply_doc_config_dict(dict, self.config);
            *self.has_doc_setup = true;
            return;
        }

        if dict_bool(dict, "sculta_slide") == Some(true)
            && let Some(role) = dict_str(dict, "role")
        {
            self.note_page_content(in_insertion);
            let id = dict_str(dict, "sculta_id").filter(|id| !id.is_empty());
            if let Some(scope) = dict_location(dict, "sculta_slide_scope") {
                self.slide_boundaries
                    .starts
                    .push((scope, self.page_num, role.clone(), id.clone()));
            }
            self.slide_role = Some(role);
            self.slide_id = id;
        }

        if let Some(scope) = dict_location(dict, "sculta_slide_end") {
            if !in_insertion && !self.page_scope_state.seen_in_flow_content {
                self.page_scope_state.leading_ends.push(scope);
            } else {
                self.slide_boundaries.record_end(scope, self.page_num);
            }
        }

        if let Some(scope) = dict_location(dict, "sculta_slide_note")
            && let Some(note) = dict_location(dict, "note")
        {
            self.slide_boundaries.deferred_scopes.push((note, scope));
        }

        if let Some(scope) = dict_location(dict, "sculta_slide_float")
            && let Some(float_loc) = dict_location(dict, "float")
        {
            self.slide_boundaries
                .deferred_scopes
                .push((float_loc, scope));
        }
    }

    fn visit_text(
        &mut self,
        text: &typst::text::TextItem,
        item_ts: Transform,
        clip_rect: Option<Rect2D>,
    ) {
        if text.text.trim().is_empty() {
            return;
        }

        let local = text.bbox();
        let x0 = local.min.x.to_pt();
        let y0 = local.min.y.to_pt();
        let x1 = local.max.x.to_pt();
        let y1 = local.max.y.to_pt();
        if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
            return;
        }

        let mut bbox = transform_rect(x0, y0, x1, y1, item_ts);
        if !bbox.x0.is_finite()
            || !bbox.y0.is_finite()
            || !bbox.x1.is_finite()
            || !bbox.y1.is_finite()
        {
            return;
        }
        let metrics = text.font.metrics();
        let em_top = -metrics.ascender.at(text.size).to_pt().abs();
        let em_bot = metrics.descender.at(text.size).to_pt().abs();
        let mut em_bbox = transform_rect(x0, em_top, x1, em_bot, item_ts);
        if !em_bbox.x0.is_finite()
            || !em_bbox.y0.is_finite()
            || !em_bbox.x1.is_finite()
            || !em_bbox.y1.is_finite()
        {
            em_bbox = bbox;
        }
        if let Some(clip) = clip_rect {
            bbox = intersect_bounds(bbox, clip);
            em_bbox = intersect_bounds(em_bbox, clip);
            if bbox.area() <= 0.0 {
                return;
            }
        }

        let z_index = self.z_counter;
        self.z_counter += 1;

        let baseline_y = Point::zero().transform(item_ts).y.to_pt();
        let info = text.font.info();
        let font_family = info.family.clone();
        self.fonts.insert(font_family.clone());
        let font_weight = info.variant.weight.to_number();
        let font_size_pt = text.size.to_pt();
        let fill_rgba = paint_to_rgba(&text.fill);
        let span = text
            .glyphs
            .first()
            .map(|g| g.span.0)
            .unwrap_or_else(Span::detached);
        let line = resolve_line(self.main_source, span);

        let active = self.container_stack.last();
        self.texts.push(TextLeaf {
            id: self.texts.len(),
            page: self.page_num,
            z_index,
            bbox,
            em_bbox,
            baseline_y,
            text: text.text.to_string(),
            font_family,
            font_size_pt,
            font_weight,
            fill_rgba,
            container_id: active.map(|c| c.id.clone()),
            container_role: active.map(|c| c.role.clone()),
            line,
            is_marginal: !self.page_scope_state.marginal_artifacts.is_empty(),
        });
    }

    fn visit_shape(
        &mut self,
        shape: &typst::visualize::Shape,
        _span: Span,
        item_ts: Transform,
        clip_rect: Option<Rect2D>,
        owner_container_idx: &mut Option<usize>,
    ) {
        let local = shape.bbox(true);
        let hollow_ring = if shape.stroke.is_none()
            && shape.fill.is_some()
            && let Geometry::Curve(curve) = &shape.geometry
        {
            extract_hollow_ring(curve, shape.fill_rule, local, item_ts)
        } else {
            None
        };
        let mut bbox = transform_rect(
            local.min.x.to_pt(),
            local.min.y.to_pt(),
            local.max.x.to_pt(),
            local.max.y.to_pt(),
            item_ts,
        );
        if let Some(clip) = clip_rect {
            bbox = intersect_bounds(bbox, clip);
            if bbox.area() <= 0.0 {
                return;
            }
        }
        let z_index = self.z_counter;
        self.z_counter += 1;

        let fill_rgba = shape.fill.as_ref().and_then(paint_to_rgba);
        let has_complex_fill = matches!(shape.fill, Some(Paint::Gradient(_) | Paint::Tiling(_)));
        let stroke_rgba = shape
            .stroke
            .as_ref()
            .and_then(|st| paint_to_rgba(&st.paint));
        let stroke_width_pt = shape
            .stroke
            .as_ref()
            .map(|st| st.thickness.to_pt())
            .unwrap_or(0.0);
        let is_line = matches!(shape.geometry, Geometry::Line(_));

        let mut owns_container_id = None;
        if let Some(idx) = *owner_container_idx
            && let Some(active) = self.container_stack.get(idx)
            && is_matching_container_box(bbox, active.bbox)
        {
            owns_container_id = Some(active.id.clone());
        }

        let container_id = self.container_stack.last().map(|c| c.id.clone());
        self.shapes.push(ShapeLeaf {
            id: self.shapes.len(),
            page: self.page_num,
            z_index,
            bbox,
            fill_rgba,
            has_complex_fill,
            hollow_ring,
            stroke_rgba,
            stroke_width_pt,
            is_line,
            container_id,
            owns_container_id,
            is_marginal: !self.page_scope_state.marginal_artifacts.is_empty(),
        });
    }

    fn visit_image(
        &mut self,
        image: &typst::visualize::Image,
        size: typst::layout::Axes<typst::layout::Abs>,
        span: Span,
        item_ts: Transform,
        clip_rect: Option<Rect2D>,
    ) {
        let mut bbox = transform_rect(0.0, 0.0, size.x.to_pt(), size.y.to_pt(), item_ts);
        if let Some(clip) = clip_rect {
            bbox = intersect_bounds(bbox, clip);
            if bbox.area() <= 0.0 {
                return;
            }
        }
        let z_index = self.z_counter;
        self.z_counter += 1;

        let is_raster = matches!(image.format(), ImageFormat::Raster(_));
        let svg_min_text = if let ImageKind::Svg(svg) = image.kind() {
            std::str::from_utf8(svg.data().as_slice())
                .ok()
                .and_then(|xml| {
                    inspect_svg_min_text(
                        xml,
                        image.width(),
                        image.height(),
                        bbox.width(),
                        bbox.height(),
                    )
                })
        } else {
            None
        };
        let line = resolve_line(self.main_source, span);
        let active = self.container_stack.last();
        let container_id = active.map(|c| c.id.clone());
        let asset_path = active.and_then(|c| c.asset_path.clone());

        self.images.push(ImageLeaf {
            id: self.images.len(),
            page: self.page_num,
            z_index,
            bbox,
            intrinsic_w: image.width(),
            intrinsic_h: image.height(),
            is_raster,
            svg_min_text,
            asset_path,
            container_id,
            line,
            is_marginal: !self.page_scope_state.marginal_artifacts.is_empty(),
        });
    }
}

fn find_container_tag(frame: &Frame, seen: &HashSet<TypstLocation>) -> Option<ContainerTagMatch> {
    // Check direct metadata items in this frame first.
    if let Some(hit) = direct_container_tag(frame, seen) {
        return Some(hit);
    }

    // If a styled Hard block wraps its inset/content in an immediate Soft frame, inspect one level
    // into Soft children without crossing into nested Hard containers (such as child cards).
    if frame.kind() == FrameKind::Hard {
        for (_, item) in frame.items() {
            if let FrameItem::Group(inner) = item
                && inner.frame.kind() == FrameKind::Soft
                && let Some(hit) = direct_container_tag(&inner.frame, seen)
            {
                return Some(hit);
            }
        }
    }
    None
}

fn direct_container_tag(frame: &Frame, seen: &HashSet<TypstLocation>) -> Option<ContainerTagMatch> {
    for (_, item) in frame.items() {
        if let FrameItem::Tag(Tag::Start(content, _)) = item
            && let Some(meta) = content.to_packed::<MetadataElem>()
            && let Value::Dict(dict) = &meta.value
            && dict_bool(dict, "sculta_container") == Some(true)
            && let Some(location) = content.location()
            && !seen.contains(&location)
        {
            let role = dict_str(dict, "role")?;
            let id = dict_str(dict, "sculta_id").unwrap_or_default();
            let asset_path = dict_str(dict, "asset_path").filter(|s| !s.trim().is_empty());
            return Some(ContainerTagMatch {
                role,
                id,
                asset_path,
                location,
            });
        }
    }
    None
}

fn is_matching_container_box(shape: Rect2D, container: Rect2D) -> bool {
    (shape.x0 - container.x0).abs() <= 2.5
        && (shape.y0 - container.y0).abs() <= 2.5
        && (shape.x1 - container.x1).abs() <= 2.5
        && (shape.y1 - container.y1).abs() <= 2.5
}

fn apply_doc_config_dict(dict: &Dict, config: &mut DocConfigMeta) {
    if let Some(fmt) = dict_str(dict, "format") {
        config.format = fmt;
    }
    if let Some(theme) = dict_str(dict, "theme") {
        config.theme = theme;
    }
    if let Some(min_font) = dict_f64(dict, "min_font_pt") {
        config.min_font_pt = min_font;
    }
    if let Some(safe_margin) = dict_f64(dict, "safe_margin_pt") {
        config.safe_margin_pt = safe_margin;
    }
    if let Some(ver) = dict_str(dict, "version").filter(|s| !s.trim().is_empty()) {
        config.version = Some(ver);
    }
    if let Some(status) = dict_str(dict, "status").filter(|s| !s.trim().is_empty()) {
        config.status = status;
    }
    if let Some(date) = dict_str(dict, "date").filter(|s| !s.trim().is_empty()) {
        config.date = Some(date);
    }
    if let Some(single_sheet) = dict_bool(dict, "single_sheet") {
        config.single_sheet = single_sheet;
    }
}

fn dict_bool(dict: &Dict, key: &str) -> Option<bool> {
    match dict.get(key).ok()? {
        Value::Bool(v) => Some(*v),
        _ => None,
    }
}

fn dict_location(dict: &Dict, key: &str) -> Option<TypstLocation> {
    let Value::Dyn(value) = dict.get(key).ok()? else {
        return None;
    };
    value.downcast::<TypstLocation>().copied()
}

fn dict_str(dict: &Dict, key: &str) -> Option<String> {
    match dict.get(key).ok()? {
        Value::Str(s) => Some(s.as_str().to_owned()),
        _ => None,
    }
}

fn dict_f64(dict: &Dict, key: &str) -> Option<f64> {
    match dict.get(key).ok()? {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        Value::Length(len) => len.abs.to_pt().into(),
        _ => None,
    }
}

fn resolve_line(main_source: Option<&Source>, span: Span) -> Option<u32> {
    let source = main_source?;
    if span.id() != Some(source.id()) {
        return None;
    }
    let node = source.find(span)?;
    let line0 = source.lines().byte_to_line(node.range().start)?;
    u32::try_from(line0 + 1).ok()
}

fn intersect_bounds(a: Rect2D, b: Rect2D) -> Rect2D {
    let x0 = a.x0.max(b.x0);
    let y0 = a.y0.max(b.y0);
    let x1 = a.x1.min(b.x1);
    let y1 = a.y1.min(b.y1);
    if x1 <= x0 || y1 <= y0 {
        Rect2D::new(x0, y0, x0, y0)
    } else {
        Rect2D::new(x0, y0, x1, y1)
    }
}

fn transform_rect(x0: f64, y0: f64, x1: f64, y1: f64, ts: Transform) -> Rect2D {
    use typst::layout::Abs;
    let corners = [
        Point::new(Abs::pt(x0), Abs::pt(y0)).transform(ts),
        Point::new(Abs::pt(x1), Abs::pt(y0)).transform(ts),
        Point::new(Abs::pt(x0), Abs::pt(y1)).transform(ts),
        Point::new(Abs::pt(x1), Abs::pt(y1)).transform(ts),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pt in corners {
        let px = pt.x.to_pt();
        let py = pt.y.to_pt();
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    Rect2D::new(min_x, min_y, max_x, max_y)
}

fn paint_to_rgba(paint: &Paint) -> Option<[u8; 4]> {
    let Paint::Solid(color) = paint else {
        return None;
    };
    Some(color_to_rgba(color))
}

fn color_to_rgba(color: &Color) -> [u8; 4] {
    let rgba = color.to_rgb();
    let to_u8 = |c: f32| -> u8 { (c.clamp(0.0, 1.0) * 255.0).round() as u8 };
    [
        to_u8(rgba.red),
        to_u8(rgba.green),
        to_u8(rgba.blue),
        to_u8(rgba.alpha),
    ]
}

/// Alpha-composites `fg` RGBA over opaque `bg` RGBA.
#[must_use]
pub fn composite_rgba_over_opaque(fg: [u8; 4], bg: [u8; 4]) -> [u8; 4] {
    if fg[3] == 255 {
        return fg;
    }
    if fg[3] == 0 {
        return bg;
    }
    let a = f64::from(fg[3]) / 255.0;
    let inv = 1.0 - a;
    let blend = |f: u8, b: u8| -> u8 {
        (f64::from(f) * a + f64::from(b) * inv)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [
        blend(fg[0], bg[0]),
        blend(fg[1], bg[1]),
        blend(fg[2], bg[2]),
        255,
    ]
}

fn compute_page_metrics(page: &mut ExtractedPage, safe_margin_pt: f64) {
    page.min_font_pt = page.texts.iter().map(|t| t.font_size_pt).reduce(f64::min);

    let safe_rect = if safe_margin_pt > 0.0
        && safe_margin_pt * 2.0 < page.width_pt
        && safe_margin_pt * 2.0 < page.height_pt
    {
        Rect2D::new(
            safe_margin_pt,
            safe_margin_pt,
            page.width_pt - safe_margin_pt,
            page.height_pt - safe_margin_pt,
        )
    } else {
        Rect2D::new(0.0, 0.0, page.width_pt, page.height_pt)
    };

    let page_area = (page.width_pt * page.height_pt).max(1.0);
    let mut occ = [false; OCCUPANCY_GRID_DIM * OCCUPANCY_GRID_DIM];
    let mut body_occ = [false; OCCUPANCY_GRID_DIM * OCCUPANCY_GRID_DIM];

    for text in &page.texts {
        let pad_y = 0.2 * text.font_size_pt;
        let padded = Rect2D::new(
            text.bbox.x0,
            text.bbox.y0 - pad_y,
            text.bbox.x1,
            text.bbox.y1 + pad_y,
        );
        mark_grid(&mut occ, OCCUPANCY_GRID_DIM, safe_rect, padded);
        if !text.is_marginal {
            mark_grid(&mut body_occ, OCCUPANCY_GRID_DIM, safe_rect, padded);
        }
    }
    for img in &page.images {
        mark_grid(&mut occ, OCCUPANCY_GRID_DIM, safe_rect, img.bbox);
        if !img.is_marginal {
            mark_grid(&mut body_occ, OCCUPANCY_GRID_DIM, safe_rect, img.bbox);
        }
    }
    for shape in &page.shapes {
        if shape.owns_container_id.is_none() && shape.bbox.area() < 0.85 * page_area {
            mark_grid(&mut occ, OCCUPANCY_GRID_DIM, safe_rect, shape.bbox);
            if !shape.is_marginal {
                mark_grid(&mut body_occ, OCCUPANCY_GRID_DIM, safe_rect, shape.bbox);
            }
        }
    }

    let filled = occ.iter().filter(|&&b| b).count();
    let body_filled = body_occ.iter().filter(|&&b| b).count();
    let total = occ.len() as f64;
    page.content_area_ratio = (filled as f64 / total).clamp(0.0, 1.0);
    page.body_content_area_ratio = (body_filled as f64 / total).clamp(0.0, 1.0);
    page.whitespace_ratio = (1.0 - page.content_area_ratio).clamp(0.0, 1.0);

    for container in &mut page.containers {
        if container.bbox.area() <= 0.0 {
            container.utilization_pct = 0.0;
            continue;
        }
        let mut cell_grid = [false; UTILIZATION_GRID_DIM * UTILIZATION_GRID_DIM];
        for text in &page.texts {
            let owned = text.container_id.as_deref() == Some(container.id.as_str())
                || (text.z_index > container.z_index
                    && text.bbox.intersection_area(&container.bbox) > 0.5 * text.bbox.area());
            if owned {
                mark_grid(
                    &mut cell_grid,
                    UTILIZATION_GRID_DIM,
                    container.bbox,
                    text.bbox,
                );
            }
        }
        for img in &page.images {
            let owned = img.container_id.as_deref() == Some(container.id.as_str())
                || (img.z_index > container.z_index
                    && img.bbox.intersection_area(&container.bbox) > 0.5 * img.bbox.area());
            if owned {
                mark_grid(
                    &mut cell_grid,
                    UTILIZATION_GRID_DIM,
                    container.bbox,
                    img.bbox,
                );
            }
        }
        let used = cell_grid.iter().filter(|&&b| b).count();
        container.utilization_pct =
            ((used as f64 / cell_grid.len() as f64) * 100.0).clamp(0.0, 100.0);
    }
}

fn mark_grid(grid: &mut [bool], dim: usize, bounds: Rect2D, item: Rect2D) {
    let w = bounds.width();
    let h = bounds.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let ix0 = item.x0.max(bounds.x0);
    let iy0 = item.y0.max(bounds.y0);
    let ix1 = item.x1.min(bounds.x1);
    let iy1 = item.y1.min(bounds.y1);
    if ix1 <= ix0 || iy1 <= iy0 {
        return;
    }

    let dim_f = dim as f64;
    let cx0 = (((ix0 - bounds.x0) / w) * dim_f)
        .floor()
        .clamp(0.0, dim_f - 1.0) as usize;
    let cy0 = (((iy0 - bounds.y0) / h) * dim_f)
        .floor()
        .clamp(0.0, dim_f - 1.0) as usize;
    let cx1 = (((ix1 - bounds.x0) / w) * dim_f).ceil().clamp(1.0, dim_f) as usize;
    let cy1 = (((iy1 - bounds.y0) / h) * dim_f).ceil().clamp(1.0, dim_f) as usize;

    for row in cy0..cy1.min(dim) {
        for col in cx0..cx1.min(dim) {
            grid[row * dim + col] = true;
        }
    }
}

struct SvgScope {
    tag: String,
    font_size: f64,
    scale: f64,
    ignored: bool,
    in_text: bool,
}

fn inspect_svg_min_text(
    svg_xml: &str,
    intrinsic_w: f64,
    intrinsic_h: f64,
    rendered_w: f64,
    rendered_h: f64,
) -> Option<SvgMinText> {
    if rendered_w <= 0.0 || rendered_h <= 0.0 {
        return None;
    }
    let cleaned = strip_xml_comments(svg_xml);
    let (vb_w, vb_h) = parse_svg_viewbox_dims(&cleaned).unwrap_or((intrinsic_w, intrinsic_h));
    if vb_w <= 0.0 || vb_h <= 0.0 || !vb_w.is_finite() || !vb_h.is_finite() {
        return None;
    }
    let base_scale = (rendered_w / vb_w).min(rendered_h / vb_h);
    if base_scale <= 0.0 || !base_scale.is_finite() {
        return None;
    }

    let mut stack: Vec<SvgScope> = Vec::new();
    let mut best: Option<SvgMinText> = None;
    let mut cursor = 0usize;
    let bytes = cleaned.as_bytes();

    while cursor < bytes.len() {
        let Some(rel_lt) = cleaned[cursor..].find('<') else {
            let tail = &cleaned[cursor..];
            record_svg_text_candidate(tail, &stack, base_scale, vb_w, &mut best);
            break;
        };
        let lt = cursor + rel_lt;
        if lt > cursor {
            record_svg_text_candidate(&cleaned[cursor..lt], &stack, base_scale, vb_w, &mut best);
        }

        if cleaned[lt..].starts_with("<![CDATA[") {
            let body_start = lt + 9;
            let Some(rel_end) = cleaned[body_start..].find("]]>") else {
                break;
            };
            let body_end = body_start + rel_end;
            record_svg_text_candidate(
                &cleaned[body_start..body_end],
                &stack,
                base_scale,
                vb_w,
                &mut best,
            );
            cursor = body_end + 3;
            continue;
        }

        let Some(tag_end) = find_xml_tag_end(&cleaned, lt + 1) else {
            break;
        };
        let raw_tag = cleaned[lt + 1..tag_end].trim();
        cursor = tag_end + 1;

        if raw_tag.is_empty() || raw_tag.starts_with('?') || raw_tag.starts_with('!') {
            continue;
        }

        if let Some(closing) = raw_tag.strip_prefix('/') {
            let name = xml_tag_name(closing).to_ascii_lowercase();
            if let Some(pos) = stack.iter().rposition(|s| s.tag == name) {
                stack.truncate(pos);
            }
            continue;
        }

        let (tag_body, self_closing) = match raw_tag.strip_suffix('/') {
            Some(stripped) => (stripped.trim(), true),
            None => (raw_tag, false),
        };
        let name = xml_tag_name(tag_body).to_ascii_lowercase();
        let attrs = tag_body[name.len().min(tag_body.len())..].trim();

        let (parent_font, parent_scale, parent_ignored, parent_in_text) = match stack.last() {
            Some(top) => (top.font_size, top.scale, top.ignored, top.in_text),
            // Matches usvg 0.49 default root font size used by Typst 0.15 SVG rendering.
            None => (12.0, 1.0, false, false),
        };
        let ignored = parent_ignored
            || matches!(
                name.as_str(),
                "defs" | "style" | "title" | "desc" | "clippath" | "mask"
            );
        let in_text = !ignored && (parent_in_text || name == "text" || name == "tspan");

        let font_size = parse_svg_font_size(attrs, parent_font).unwrap_or(parent_font);
        let local_scale = parse_svg_transform_scale(attrs).unwrap_or(1.0);
        let scale = parent_scale * local_scale;

        if !self_closing {
            stack.push(SvgScope {
                tag: name,
                font_size,
                scale,
                ignored,
                in_text,
            });
        }
    }

    best
}

fn record_svg_text_candidate(
    raw_text: &str,
    stack: &[SvgScope],
    base_scale: f64,
    vb_w: f64,
    best: &mut Option<SvgMinText>,
) {
    let Some(scope) = stack.last() else {
        return;
    };
    if !scope.in_text || scope.ignored {
        return;
    }
    let decoded = decode_xml_entities(raw_text);
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        return;
    }
    let has_tall_word = trimmed.split_whitespace().any(svg_word_has_tall_glyph);
    if !has_tall_word {
        return;
    }
    let raw_font_units = scope.font_size * scope.scale;
    if raw_font_units <= 0.0 || !raw_font_units.is_finite() {
        return;
    }
    let rendered_font_pt = raw_font_units * base_scale;
    let should_replace = match best {
        Some(existing) => rendered_font_pt < existing.rendered_font_pt,
        None => true,
    };
    if should_replace {
        *best = Some(SvgMinText {
            rendered_font_pt,
            raw_font_units,
            viewbox_width: vb_w,
            snippet: truncate_chars(trimmed, 32),
        });
    }
}

fn strip_xml_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 4..];
        if let Some(end) = after_start.find("-->") {
            rest = &after_start[end + 3..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn find_xml_tag_end(input: &str, start: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in input[start..].bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(start + idx),
            None => {}
        }
    }
    None
}

fn xml_tag_name(raw: &str) -> &str {
    let end = raw
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(raw.len());
    &raw[..end]
}

fn parse_svg_viewbox_dims(svg_xml: &str) -> Option<(f64, f64)> {
    let mut cursor = 0usize;
    while let Some(rel_lt) = svg_xml[cursor..].find('<') {
        let lt = cursor + rel_lt;
        let tag_end = find_xml_tag_end(svg_xml, lt + 1)?;
        let raw_tag = svg_xml[lt + 1..tag_end].trim();
        cursor = tag_end + 1;
        if raw_tag.starts_with('/') || raw_tag.starts_with('?') || raw_tag.starts_with('!') {
            continue;
        }
        let name = xml_tag_name(raw_tag).to_ascii_lowercase();
        let local = name.rsplit(':').next().unwrap_or(name.as_str());
        if local != "svg" {
            continue;
        }
        let attrs = raw_tag[name.len().min(raw_tag.len())..].trim();
        let vb = extract_xml_attr_case_insensitive(attrs, "viewBox")?;
        let parts: Vec<f64> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
            return Some((parts[2], parts[3]));
        }
        return None;
    }
    None
}

fn extract_xml_attr_case_insensitive(attrs: &str, target: &str) -> Option<String> {
    let mut rest = attrs;
    while !rest.is_empty() {
        rest = rest.trim_start();
        if rest.is_empty() || rest == "/" {
            break;
        }
        let name_end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        rest = rest[name_end..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            continue;
        };
        let after_eq = after_eq.trim_start();
        let mut chars = after_eq.chars();
        let Some(quote) = chars.next() else {
            break;
        };
        if quote != '"' && quote != '\'' {
            let val_end = after_eq
                .find(|c: char| c.is_ascii_whitespace() || c == '/')
                .unwrap_or(after_eq.len());
            let val = &after_eq[..val_end];
            if name.eq_ignore_ascii_case(target) {
                return Some(val.to_owned());
            }
            rest = &after_eq[val_end..];
            continue;
        }
        let quoted_rest = &after_eq[quote.len_utf8()..];
        let Some(close_idx) = quoted_rest.find(quote) else {
            break;
        };
        let val = &quoted_rest[..close_idx];
        if name.eq_ignore_ascii_case(target) {
            return Some(val.to_owned());
        }
        rest = &quoted_rest[close_idx + quote.len_utf8()..];
    }
    None
}

fn parse_svg_font_size(attrs: &str, parent_font: f64) -> Option<f64> {
    if let Some(style) = extract_xml_attr_case_insensitive(attrs, "style") {
        let mut resolved = None;
        for decl in style.split(';') {
            if let Some((prop, val)) = decl.split_once(':') {
                let prop = prop.trim();
                let val = val.trim();
                if prop.eq_ignore_ascii_case("font-size")
                    && let Some(parsed) = parse_svg_length_units(val, parent_font)
                {
                    resolved = Some(parsed);
                } else if prop.eq_ignore_ascii_case("font")
                    && let Some(parsed) = parse_svg_font_shorthand(val, parent_font)
                {
                    resolved = Some(parsed);
                }
            }
        }
        if resolved.is_some() {
            return resolved;
        }
    }
    let raw = extract_xml_attr_case_insensitive(attrs, "font-size")?;
    parse_svg_length_units(raw.trim(), parent_font)
}

fn parse_svg_font_shorthand(val: &str, parent_font: f64) -> Option<f64> {
    for raw_tok in val.split_whitespace() {
        let tok = raw_tok.split('/').next().unwrap_or(raw_tok).trim();
        if tok.is_empty() {
            continue;
        }
        let lower = tok.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "italic"
                | "oblique"
                | "normal"
                | "bold"
                | "bolder"
                | "lighter"
                | "small-caps"
                | "condensed"
                | "expanded"
                | "100"
                | "200"
                | "300"
                | "400"
                | "500"
                | "600"
                | "700"
                | "800"
                | "900"
        ) {
            continue;
        }
        return parse_svg_length_units(tok, parent_font);
    }
    None
}

fn parse_svg_length_units(raw: &str, parent_font: f64) -> Option<f64> {
    let s = raw.trim();
    if let Some(num) = s.strip_suffix("px").or_else(|| s.strip_suffix("PX")) {
        let v = num.trim().parse::<f64>().ok()?;
        return (v > 0.0 && v.is_finite()).then_some(v);
    }
    if let Some(num) = s.strip_suffix("pt").or_else(|| s.strip_suffix("PT")) {
        let v = num.trim().parse::<f64>().ok()?;
        return (v > 0.0 && v.is_finite()).then_some(v * 4.0 / 3.0);
    }
    if let Some(num) = s.strip_suffix("em").or_else(|| s.strip_suffix("EM")) {
        let v = num.trim().parse::<f64>().ok()?;
        return (v > 0.0 && v.is_finite()).then_some(v * parent_font);
    }
    if let Some(num) = s.strip_suffix('%') {
        let v = num.trim().parse::<f64>().ok()?;
        return (v > 0.0 && v.is_finite()).then_some(parent_font * v / 100.0);
    }
    let v = s.parse::<f64>().ok()?;
    (v > 0.0 && v.is_finite()).then_some(v)
}

fn parse_svg_transform_scale(attrs: &str) -> Option<f64> {
    let tf = extract_xml_attr_case_insensitive(attrs, "transform")?;
    let mut scale = 1.0_f64;
    let mut matched = false;
    let mut rest = tf.as_str();
    while let Some(open) = rest.find('(') {
        let fn_name = rest[..open]
            .rsplit(|c: char| c.is_ascii_whitespace() || c == ',' || c == ')')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find(')') else {
            break;
        };
        let args: Vec<f64> = after_open[..close]
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if fn_name == "scale" && !args.is_empty() {
            let sx = args[0].abs();
            let sy = args.get(1).copied().unwrap_or(args[0]).abs();
            let s = sx.min(sy);
            if s > 0.0 && s.is_finite() {
                scale *= s;
                matched = true;
            }
        } else if fn_name == "matrix" && args.len() == 6 {
            let sx = (args[0] * args[0] + args[1] * args[1]).sqrt();
            let sy = (args[2] * args[2] + args[3] * args[3]).sqrt();
            let s = sx.min(sy);
            if s > 0.0 && s.is_finite() {
                scale *= s;
                matched = true;
            }
        }
        rest = &after_open[close + 1..];
    }
    matched.then_some(scale)
}

fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';') else {
            out.push('&');
            out.push_str(after);
            return out;
        };
        let entity = &after[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                if let Ok(code) = u32::from_str_radix(&entity[2..], 16)
                    && let Some(ch) = char::from_u32(code)
                {
                    out.push(ch);
                }
            }
            _ if entity.starts_with('#') => {
                if let Ok(code) = entity[1..].parse::<u32>()
                    && let Some(ch) = char::from_u32(code)
                {
                    out.push(ch);
                }
            }
            _ => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

fn svg_word_has_tall_glyph(word: &str) -> bool {
    let mut alnum_count = 0usize;
    let mut has_tall = false;
    for ch in word.chars() {
        if ch.is_alphanumeric() {
            alnum_count += 1;
            if ch.is_uppercase()
                || ch.is_ascii_digit()
                || matches!(
                    ch,
                    'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 't' | 'p' | 'g' | 'j' | 'q' | 'y'
                )
            {
                has_tall = true;
            }
        }
    }
    alnum_count >= 2 && has_tall
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut iter = text.chars();
    let prefix: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

fn point_in_subpaths(subpaths: &[Vec<(f64, f64)>], px: f64, py: f64, is_even_odd: bool) -> bool {
    let mut winding = 0_i32;
    for poly in subpaths {
        if poly.len() < 3 {
            continue;
        }
        let mut prev = poly[poly.len() - 1];
        for &curr in poly {
            if prev.1 <= py {
                if curr.1 > py
                    && ((curr.0 - prev.0) * (py - prev.1) - (px - prev.0) * (curr.1 - prev.1)) > 0.0
                {
                    winding += 1;
                }
            } else if curr.1 <= py
                && ((curr.0 - prev.0) * (py - prev.1) - (px - prev.0) * (curr.1 - prev.1)) < 0.0
            {
                winding -= 1;
            }
            prev = curr;
        }
    }
    if is_even_odd {
        winding % 2 != 0
    } else {
        winding != 0
    }
}

/// Detects hollow border-ring `Curve` shapes emitted by Typst's `fill_segment` for
/// rounded bordered blocks and preserves their flattened page-space subpaths so interior
/// text ignores the border while text overlapping the border band still checks contrast.
fn extract_hollow_ring(
    curve: &Curve,
    fill_rule: FillRule,
    local: typst::layout::Rect,
    item_ts: Transform,
) -> Option<HollowRing> {
    use typst::layout::Abs;

    let x0 = local.min.x.to_pt();
    let y0 = local.min.y.to_pt();
    let x1 = local.max.x.to_pt();
    let y1 = local.max.y.to_pt();
    let w = x1 - x0;
    let h = y1 - y0;
    let bbox_area = w * h;
    if w <= 2.0 || h <= 2.0 || !bbox_area.is_finite() {
        return None;
    }

    let to_page = |pt: (f64, f64)| -> (f64, f64) {
        let p = Point::new(Abs::pt(pt.0), Abs::pt(pt.1)).transform(item_ts);
        (p.x.to_pt(), p.y.to_pt())
    };

    let mut local_subpaths: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut page_subpaths: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut cur_local: Vec<(f64, f64)> = Vec::new();
    let mut cur_page: Vec<(f64, f64)> = Vec::new();
    let mut cur = (0.0_f64, 0.0_f64);
    let mut start = (0.0_f64, 0.0_f64);
    let mut signed_area_2 = 0.0_f64;

    let flush = |cur_l: &mut Vec<(f64, f64)>,
                 cur_p: &mut Vec<(f64, f64)>,
                 out_l: &mut Vec<Vec<(f64, f64)>>,
                 out_p: &mut Vec<Vec<(f64, f64)>>| {
        if cur_l.len() >= 3 {
            out_l.push(std::mem::take(cur_l));
            out_p.push(std::mem::take(cur_p));
        } else {
            cur_l.clear();
            cur_p.clear();
        }
    };

    for item in &curve.0 {
        match *item {
            CurveItem::Move(pt) => {
                if !cur_local.is_empty() {
                    if (cur.0 - start.0).abs() > 1e-6 || (cur.1 - start.1).abs() > 1e-6 {
                        signed_area_2 += cur.0 * start.1 - start.0 * cur.1;
                    }
                    flush(
                        &mut cur_local,
                        &mut cur_page,
                        &mut local_subpaths,
                        &mut page_subpaths,
                    );
                }
                cur = (pt.x.to_pt(), pt.y.to_pt());
                start = cur;
                cur_local.push(cur);
                cur_page.push(to_page(cur));
            }
            CurveItem::Line(pt) => {
                let next = (pt.x.to_pt(), pt.y.to_pt());
                signed_area_2 += cur.0 * next.1 - next.0 * cur.1;
                cur_local.push(next);
                cur_page.push(to_page(next));
                cur = next;
            }
            CurveItem::Cubic(c1, c2, end) => {
                let p0 = cur;
                let p1 = (c1.x.to_pt(), c1.y.to_pt());
                let p2 = (c2.x.to_pt(), c2.y.to_pt());
                let p3 = (end.x.to_pt(), end.y.to_pt());
                let mut prev = p0;
                for step in 1..=6 {
                    let t = f64::from(step) / 6.0;
                    let mt = 1.0 - t;
                    let next = (
                        mt * mt * mt * p0.0
                            + 3.0 * mt * mt * t * p1.0
                            + 3.0 * mt * t * t * p2.0
                            + t * t * t * p3.0,
                        mt * mt * mt * p0.1
                            + 3.0 * mt * mt * t * p1.1
                            + 3.0 * mt * t * t * p2.1
                            + t * t * t * p3.1,
                    );
                    signed_area_2 += prev.0 * next.1 - next.0 * prev.1;
                    cur_local.push(next);
                    cur_page.push(to_page(next));
                    prev = next;
                }
                cur = p3;
            }
            CurveItem::Close => {
                if (cur.0 - start.0).abs() > 1e-6 || (cur.1 - start.1).abs() > 1e-6 {
                    signed_area_2 += cur.0 * start.1 - start.0 * cur.1;
                }
                flush(
                    &mut cur_local,
                    &mut cur_page,
                    &mut local_subpaths,
                    &mut page_subpaths,
                );
                cur = start;
            }
        }
    }
    if !cur_local.is_empty() {
        if (cur.0 - start.0).abs() > 1e-6 || (cur.1 - start.1).abs() > 1e-6 {
            signed_area_2 += cur.0 * start.1 - start.0 * cur.1;
        }
        flush(
            &mut cur_local,
            &mut cur_page,
            &mut local_subpaths,
            &mut page_subpaths,
        );
    }

    let is_even_odd = matches!(fill_rule, FillRule::EvenOdd);
    let center_inside = point_in_subpaths(
        &local_subpaths,
        0.5 * (x0 + x1),
        0.5 * (y0 + y1),
        is_even_odd,
    );
    let fill_fraction = (signed_area_2.abs() * 0.5) / bbox_area;
    if !center_inside && fill_fraction < 0.50 {
        Some(HollowRing {
            subpaths: page_subpaths,
            is_even_odd,
        })
    } else {
        None
    }
}

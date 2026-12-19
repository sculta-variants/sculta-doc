// @sculta/doc:0.1.0 semantic standard library for Sculta-Doc.
// Wraps Typst layout primitives with curated high-contrast theme tokens,
// format-aware typography scales, balanced slide composition, and metadata tags.

#let _sculta_state = state("sculta-doc-config", (
  format: "deck-16x9",
  theme: "slate-light",
  min_font: 11pt,
  body_font: 13pt,
  safe_margin: 36pt,
  version: "",
  status: "draft",
  date: "",
  footer: "",
  single_sheet: false,
  bg: rgb("#f8fafc"),
  surface: rgb("#ffffff"),
  surface_alt: rgb("#f1f5f9"),
  border: rgb("#cbd5e1"),
  divider: rgb("#e2e8f0"),
  ink: rgb("#0f172a"),
  muted: rgb("#475569"),
  accent: rgb("#1d4ed8"),
  accent_soft: rgb("#eff6ff"),
  accent_2: rgb("#0f766e"),
  success: rgb("#166534"),
  success_soft: rgb("#dcfce7"),
  warn: rgb("#92400e"),
  warn_soft: rgb("#fef3c7"),
  danger: rgb("#991b1b"),
  danger_soft: rgb("#fee2e2"),
))

#let _theme_tokens(theme) = {
  if theme == "slate-dark" {
    (
      bg: rgb("#0f172a"),
      surface: rgb("#1e293b"),
      surface_alt: rgb("#273449"),
      border: rgb("#334155"),
      divider: rgb("#334155"),
      ink: rgb("#f8fafc"),
      muted: rgb("#cbd5e1"),
      accent: rgb("#60a5fa"),
      accent_soft: rgb("#172a46"),
      accent_2: rgb("#2dd4bf"),
      success: rgb("#4ade80"),
      success_soft: rgb("#123524"),
      warn: rgb("#fbbf24"),
      warn_soft: rgb("#3a2809"),
      danger: rgb("#f87171"),
      danger_soft: rgb("#3f171a"),
    )
  } else if theme == "editorial-light" {
    (
      bg: rgb("#faf8f5"),
      surface: rgb("#ffffff"),
      surface_alt: rgb("#f2ede6"),
      border: rgb("#d6cfc2"),
      divider: rgb("#e5dfd5"),
      ink: rgb("#1c1917"),
      muted: rgb("#57534e"),
      accent: rgb("#3730a3"),
      accent_soft: rgb("#eef2ff"),
      accent_2: rgb("#9a3412"),
      success: rgb("#166534"),
      success_soft: rgb("#dcfce7"),
      warn: rgb("#92400e"),
      warn_soft: rgb("#fef3c7"),
      danger: rgb("#991b1b"),
      danger_soft: rgb("#fee2e2"),
    )
  } else if theme == "midnight-dark" {
    (
      bg: rgb("#0b1120"),
      surface: rgb("#151f32"),
      surface_alt: rgb("#1e2d47"),
      border: rgb("#2b3f5f"),
      divider: rgb("#24344f"),
      ink: rgb("#f1f5f9"),
      muted: rgb("#cbd5e1"),
      accent: rgb("#38bdf8"),
      accent_soft: rgb("#0e2b40"),
      accent_2: rgb("#34d399"),
      success: rgb("#4ade80"),
      success_soft: rgb("#0f2e1f"),
      warn: rgb("#fcd34d"),
      warn_soft: rgb("#352608"),
      danger: rgb("#fb7185"),
      danger_soft: rgb("#3a1521"),
    )
  } else {
    (
      bg: rgb("#f8fafc"),
      surface: rgb("#ffffff"),
      surface_alt: rgb("#f1f5f9"),
      border: rgb("#cbd5e1"),
      divider: rgb("#e2e8f0"),
      ink: rgb("#0f172a"),
      muted: rgb("#475569"),
      accent: rgb("#1d4ed8"),
      accent_soft: rgb("#eff6ff"),
      accent_2: rgb("#0f766e"),
      success: rgb("#166534"),
      success_soft: rgb("#dcfce7"),
      warn: rgb("#92400e"),
      warn_soft: rgb("#fef3c7"),
      danger: rgb("#991b1b"),
      danger_soft: rgb("#fee2e2"),
    )
  }
}

#let _page_dims(format) = {
  if format == "deck-16x9" {
    (width: 960pt, height: 540pt)
  } else if format == "deck-4x3" {
    (width: 800pt, height: 600pt)
  } else if format == "letter" {
    (width: 612pt, height: 792pt)
  } else if format == "a4" {
    (width: 595.28pt, height: 841.89pt)
  } else if format == "poster-a1" {
    (width: 1683.78pt, height: 2383.94pt)
  } else {
    (width: 960pt, height: 540pt)
  }
}

#let _format_defaults(format) = {
  if format == "deck-16x9" or format == "deck-4x3" {
    (floor: 11pt, body: 13.5pt, margin: 36pt, title: if format == "deck-16x9" { 27pt } else { 25pt }, cover: if format == "deck-16x9" { 42pt } else { 36pt }, metric: 30pt)
  } else if format == "poster-a1" {
    (floor: 14pt, body: 19pt, margin: 56pt, title: 46pt, cover: 52pt, metric: 42pt)
  } else {
    (floor: 8.5pt, body: 10.5pt, margin: 48pt, title: 20pt, cover: 26pt, metric: 24pt)
  }
}

#let _tone_pair(cfg, tone) = {
  if tone == "success" {
    (fg: cfg.success, bg: cfg.success_soft)
  } else if tone == "warn" {
    (fg: cfg.warn, bg: cfg.warn_soft)
  } else if tone == "danger" {
    (fg: cfg.danger, bg: cfg.danger_soft)
  } else if tone == "neutral" {
    (fg: cfg.muted, bg: cfg.surface_alt)
  } else if tone == "accent_2" or tone == "teal" {
    (fg: cfg.accent_2, bg: cfg.surface_alt)
  } else if tone == "info" or tone == "accent" {
    (fg: cfg.accent, bg: cfg.accent_soft)
  } else if type(tone) == color {
    (fg: tone, bg: cfg.surface_alt)
  } else {
    (fg: cfg.accent, bg: cfg.accent_soft)
  }
}

#let _tag(id, role) = {
  if id != none {
    metadata((sculta_id: id, role: role))
  }
}

#let _container_tag(id, role, asset-path: none) = {
  if asset-path != none {
    metadata((
      sculta_container: true,
      role: role,
      sculta_id: if id != none { id } else { "" },
      asset_path: asset-path,
    ))
  } else {
    metadata((
      sculta_container: true,
      role: role,
      sculta_id: if id != none { id } else { "" },
    ))
  }
}

#let doc-setup(
  format: "deck-16x9",
  theme: "slate-light",
  min_font: auto,
  body_font: auto,
  safe_margin: auto,
  font: auto,
  version: none,
  status: "draft",
  date: none,
  single_sheet: auto,
  footer: none,
  body,
) = {
  let t = _theme_tokens(theme)
  let dims = _page_dims(format)
  let defaults = _format_defaults(format)
  let resolved_min_font = if min_font == auto { defaults.floor } else { min_font }
  let resolved_body_font = if body_font != auto {
    body_font
  } else if resolved_min_font < defaults.floor {
    resolved_min_font
  } else {
    calc.max(resolved_min_font, defaults.body)
  }
  let resolved_margin = if safe_margin == auto { defaults.margin } else { safe_margin }
  let resolved_font = if font == auto {
    ("IBM Plex Sans", "Libertinus Serif")
  } else {
    font
  }
  let version_str = if version != none { str(version) } else { "" }
  let date_str = if date != none { str(date) } else { "" }
  let footer_str = if footer != none { str(footer) } else { "" }
  let is_single_sheet = if single_sheet == auto { format == "poster-a1" } else { single_sheet }

  _sculta_state.update((
    format: format,
    theme: theme,
    min_font: resolved_min_font,
    body_font: resolved_body_font,
    safe_margin: resolved_margin,
    version: version_str,
    status: status,
    date: date_str,
    footer: footer_str,
    single_sheet: is_single_sheet,
    bg: t.bg,
    surface: t.surface,
    surface_alt: t.surface_alt,
    border: t.border,
    divider: t.divider,
    ink: t.ink,
    muted: t.muted,
    accent: t.accent,
    accent_soft: t.accent_soft,
    accent_2: t.accent_2,
    success: t.success,
    success_soft: t.success_soft,
    warn: t.warn,
    warn_soft: t.warn_soft,
    danger: t.danger,
    danger_soft: t.danger_soft,
  ))

  let is_paged_brief = format == "letter" or format == "a4"
  let footer_reserve = if resolved_min_font <= 9.5pt { 26pt } else { resolved_min_font * 1.5 + 14pt }
  set page(
    width: dims.width,
    height: dims.height,
    margin: if is_paged_brief {
      (top: resolved_margin, bottom: resolved_margin + footer_reserve, left: resolved_margin, right: resolved_margin)
    } else {
      resolved_margin
    },
    footer-descent: if is_paged_brief { 8pt } else { 30% },
    footer: if is_paged_brief {
      context {
        let cur = here().page()
        let on_slide_page = query(metadata).any(m =>
          type(m.value) == dictionary
            and m.value.at("sculta_slide", default: false)
            and m.location().page() == cur
        )
        let total = counter(page).final().first()
        if not on_slide_page and (total > 1 or footer_str != "") {
          std.stack(
            dir: ttb,
            spacing: 3pt,
            line(length: 100%, stroke: 0.5pt + t.divider),
            std.grid(
              columns: (1fr, auto),
              text(size: resolved_min_font, fill: t.muted, footer_str),
              text(size: resolved_min_font, weight: "bold", fill: t.muted, "Page " + counter(page).display("1 / 1", both: true)),
            ),
          )
        }
      }
    } else {
      none
    },
    fill: t.bg,
  )
  set text(
    font: resolved_font,
    size: resolved_body_font,
    fill: t.ink,
  )
  show heading.where(level: 1): it => {
    set block(above: 1.15em, below: 0.65em)
    set text(size: calc.max(resolved_body_font * 1.65, 16pt), weight: "bold", fill: t.ink)
    it
  }
  show heading.where(level: 2): it => {
    set block(above: 1.15em, below: 0.68em)
    set text(size: calc.max(resolved_body_font * 1.28, 12.5pt), weight: "bold", fill: t.ink)
    it
  }
  show heading.where(level: 3): it => {
    set block(above: 0.9em, below: 0.45em)
    set text(size: calc.max(resolved_body_font * 1.08, 10.5pt), weight: "bold", fill: t.accent)
    it
  }
  show raw.where(block: false): it => box(
    fill: t.surface_alt,
    inset: (x: 1.5pt, y: 0pt),
    outset: (y: 0.4pt),
    radius: 2pt,
    // Typst applies an internal 0.8em scale to raw text, so 1.15em yields 0.92x surrounding size
    // (preserving 12pt deck -> 11.04pt and 9.5pt letter -> 8.74pt above lint floors).
    text(font: ("JetBrains Mono", "DejaVu Sans Mono"), size: 1.15em, fill: t.ink, it),
  )
  show raw.where(block: true): it => block(
    width: 100%,
    inset: 9pt,
    radius: 4pt,
    fill: t.surface_alt,
    stroke: 0.5pt + t.border,
    text(font: ("JetBrains Mono", "DejaVu Sans Mono"), size: 1.15em, fill: t.ink, it),
  )
  set par(leading: 0.75em, spacing: 0.9em)
  set list(spacing: 0.55em, marker: text(fill: t.accent, weight: "bold")[•])
  set enum(spacing: 0.55em)
  metadata((
    sculta_doc_config: true,
    format: format,
    theme: theme,
    min_font_pt: resolved_min_font.pt(),
    safe_margin_pt: resolved_margin.pt(),
    version: version_str,
    status: status,
    date: date_str,
    single_sheet: is_single_sheet,
  ))
  body
}

// Anchor the slide start with a zero-size non-floating placement so empty slides
// claim a page. Close with bare metadata (TagElem only) so trailing weak pagebreaks
// collapse naturally instead of forcing a blank page, and track deferred footnotes
// and floats via their Typst frame parents.
#let _slide-scope(role, id, body) = context {
  let scope = here()
  place(
    top + left,
    float: false,
    scope: "column",
    metadata((
      sculta_slide: true,
      sculta_slide_scope: scope,
      role: role,
      sculta_id: if id != none { id } else { "" },
    )),
  )
  show footnote: it => metadata((sculta_slide_note: scope, note: it.location())) + it
  show place.where(float: true): it => metadata((sculta_slide_float: scope, float: it.location())) + it
  body
  metadata((sculta_slide_end: scope))
}

#let badge(label, tone: "accent", id: none) = {
  context {
    let cfg = _sculta_state.get()
    let pair = _tone_pair(cfg, tone)
    let font_sz = calc.max(cfg.min_font, if cfg.format == "poster-a1" { 14pt } else if cfg.format == "deck-16x9" or cfg.format == "deck-4x3" { 11pt } else { 8.5pt })
    box(
      fill: pair.bg,
      stroke: 0.6pt + pair.fg,
      radius: 99pt,
      inset: (x: 8pt, y: 3pt),
      baseline: 15%,
    )[
      #_tag(id, "badge")
      #text(size: font_sz, weight: "bold", fill: pair.fg, label)
    ]
  }
}

#let cover-slide(title: "", subtitle: none, kicker: none, meta: none, tag: none, highlights: (), page-num: true, id: none) = {
  pagebreak(weak: true)
  _slide-scope("section-page", id, context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    let left_meta = if meta != none {
      meta
    } else if cfg.footer != "" {
      cfg.footer
    } else {
      ""
    }
    let version_date = if cfg.version != "" {
      if cfg.date != "" { "v" + cfg.version + "  ·  " + cfg.date } else { "v" + cfg.version }
    } else if cfg.date != "" {
      cfg.date
    } else {
      ""
    }
    let num_label = if page-num { counter(page).display("1 / 1", both: true) } else { "" }
    let right_meta = if version_date != "" and num_label != "" {
      version_date + "  ·  " + num_label
    } else if version_date != "" {
      version_date
    } else {
      num_label
    }
    let highlight_items = if highlights == none {
      ()
    } else if type(highlights) == array {
      highlights
    } else {
      (highlights,)
    }
    v(1fr)
    block(
      width: 100%,
      fill: cfg.surface,
      stroke: (left: 5pt + cfg.accent, rest: 0.75pt + cfg.border),
      radius: 8pt,
      inset: (x: 34pt, y: 30pt),
    )[
      #block(width: 72pt, height: 4pt, radius: 2pt, fill: cfg.accent)
      #v(14pt)
      #if tag != none {
        badge(tag, tone: "accent")
        v(12pt)
      } else if kicker != none {
        badge(upper(kicker), tone: "accent")
        v(10pt)
      }
      #text(size: defaults.cover, weight: "bold", fill: cfg.ink, title)
      #if subtitle != none {
        v(12pt)
        block(width: 88%)[
          #text(size: calc.max(defaults.body + 2pt, floor_sz), fill: cfg.muted, subtitle)
        ]
      }
      #if highlight_items.len() > 0 {
        v(18pt)
        line(length: 100%, stroke: 0.5pt + cfg.divider)
        v(12pt)
        std.grid(
          columns: highlight_items.map(_ => 1fr),
          column-gutter: 12pt,
          ..highlight_items.map(item => block(
            width: 100%,
            fill: cfg.accent_soft,
            stroke: 0.5pt + cfg.border,
            radius: 4pt,
            inset: (x: 10pt, y: 7pt),
            text(size: floor_sz, weight: "bold", fill: cfg.ink, item),
          )),
        )
      }
    ]
    v(1.2fr)
    if left_meta != "" or right_meta != "" {
      v(12pt)
      block(width: 100%, breakable: false)[
        #line(length: 100%, stroke: 0.75pt + cfg.divider)
        #v(6pt)
        #std.grid(
          columns: (1fr, auto),
          text(size: floor_sz, fill: cfg.muted, left_meta),
          text(size: floor_sz, weight: "bold", fill: cfg.muted, right_meta),
        )
      ]
    }
  })
}

#let slide(title: none, kicker: none, subtitle: none, footer: auto, page-num: true, id: none, body) = {
  pagebreak(weak: true)
  _slide-scope("slide", id, context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    let resolved_footer = if footer == auto {
      if cfg.footer != "" { cfg.footer } else if kicker != none { kicker } else { "" }
    } else if footer == none {
      ""
    } else {
      str(footer)
    }
    if resolved_footer != "" or page-num {
      let num_label = if page-num { counter(page).display("1 / 1", both: true) } else { "" }
      place(
        bottom + left,
        float: false,
        scope: "column",
        block(width: 100%)[
          #line(length: 100%, stroke: 0.5pt + cfg.divider)
          #v(5pt)
          #std.grid(
            columns: (1fr, auto),
            text(size: floor_sz, fill: cfg.muted, resolved_footer),
            text(size: floor_sz, weight: "bold", fill: cfg.muted, num_label),
          )
        ],
      )
    }
    if kicker != none {
      text(size: floor_sz, weight: "bold", fill: cfg.accent, tracking: 0.08em, upper(kicker))
      v(3pt)
    }
    if title != none {
      text(size: defaults.title, weight: "bold", fill: cfg.ink, title)
      if subtitle != none {
        v(4pt)
        text(size: calc.max(cfg.body_font, floor_sz), fill: cfg.muted, subtitle)
      }
      v(8pt)
      block(width: 100%, height: 1.5pt, fill: cfg.divider, align(left, block(width: 64pt, height: 1.5pt, fill: cfg.accent)))
      v(12pt)
    }
    body
  })
}

#let section-page(title: "", subtitle: none, kicker: none, id: none) = {
  pagebreak(weak: true)
  _slide-scope("section-page", id, context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    align(horizon + left)[
      #box(
        inset: (left: 18pt, y: 6pt),
        stroke: (left: 4pt + cfg.accent),
      )[
        #if kicker != none {
          text(size: floor_sz, weight: "bold", fill: cfg.accent, tracking: 0.1em, upper(kicker))
          v(8pt)
        }
        #text(size: defaults.cover, weight: "bold", fill: cfg.ink, title)
        #if subtitle != none {
          v(10pt)
          text(size: calc.max(defaults.body + 2pt, floor_sz), fill: cfg.muted, subtitle)
        }
      ]
    ]
  })
}

#let cols(gutter: 18pt, widths: auto, id: none, ..children) = {
  _tag(id, "cols")
  let items = children.pos()
  let col_spec = if widths == auto {
    items.map(_ => 1fr)
  } else {
    // Convert ratio percentages (e.g. (55%, 45%)) to fractional units so column-gutter
    // never pushes the row past the right safe margin.
    widths.map(w => if type(w) == ratio { (w / 1%) * 1fr } else { w })
  }
  std.grid(
    columns: col_spec,
    column-gutter: gutter,
    ..items,
  )
}

#let grid(columns: 2, gutter: 14pt, row-gutter: 14pt, id: none, ..children) = {
  _tag(id, "grid")
  std.grid(
    columns: columns,
    column-gutter: gutter,
    row-gutter: row-gutter,
    ..children.pos(),
  )
}

#let stack(gap: 12pt, dir: ttb, id: none, ..children) = {
  _tag(id, "stack")
  std.stack(dir: dir, spacing: gap, ..children.pos())
}

#let card(title: none, density: "normal", height: auto, accent: none, variant: "panel", id: none, body) = {
  let pad = if density == "compact" { 10pt } else { 14pt }
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let fill_col = if variant == "flat" { cfg.surface_alt } else { cfg.surface }
    let base_stroke = if variant == "flat" {
      if accent != none {
        (left: 3pt + _tone_pair(cfg, accent).fg)
      } else {
        none
      }
    } else if accent != none {
      let ac = _tone_pair(cfg, accent).fg
      (top: 2.5pt + ac, rest: 0.75pt + cfg.border)
    } else {
      0.75pt + cfg.border
    }
    block(
      width: 100%,
      height: height,
      inset: pad,
      radius: 6pt,
      fill: fill_col,
      stroke: base_stroke,
    )[
      #_container_tag(id, "card")
      #if title != none {
        text(size: calc.max(defaults.body + 1.5pt, cfg.min_font * 1.15), weight: "bold", fill: cfg.ink, title)
        v(6pt)
      }
      #body
    ]
  }
}

#let metric(value, label: "", delta: none, tone: "accent", id: none) = {
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let pair = _tone_pair(cfg, tone)
    let label_sz = calc.max(cfg.min_font, defaults.floor)
    block(
      width: 100%,
      inset: 12pt,
      radius: 6pt,
      fill: cfg.surface,
      stroke: (top: 3pt + pair.fg, rest: 0.75pt + cfg.border),
    )[
      #_container_tag(id, "metric")
      #text(size: defaults.metric, weight: "bold", fill: pair.fg, value)
      #if label != "" {
        v(4pt)
        text(size: label_sz, fill: cfg.muted, label)
      }
      #if delta != none {
        v(6pt)
        badge(delta, tone: tone)
      }
    ]
  }
}

#let callout(tone: "info", title: none, id: none, body) = {
  context {
    let cfg = _sculta_state.get()
    let pair = _tone_pair(cfg, tone)
    block(
      width: 100%,
      inset: 12pt,
      radius: 4pt,
      fill: pair.bg,
      stroke: (left: 3.5pt + pair.fg, rest: 0.5pt + cfg.border),
    )[
      #_container_tag(id, "callout")
      #if title != none {
        text(weight: "bold", fill: pair.fg, title)
        v(4pt)
      }
      #text(fill: cfg.ink, body)
    ]
  }
}

#let bar-chart(items: (), title: none, unit: "", max-val: auto, id: none) = {
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let label_sz = calc.max(cfg.min_font, defaults.floor)
    let computed_max = if max-val != auto {
      float(max-val)
    } else if items.len() > 0 {
      calc.max(..items.map(it => float(it.at("value", default: 1))))
    } else {
      1.0
    }
    let denom = if computed_max > 0 { computed_max } else { 1.0 }
    let bar_h = if cfg.format == "poster-a1" { 20pt } else if cfg.format == "deck-16x9" or cfg.format == "deck-4x3" { 13pt } else { 10pt }
    block(
      width: 100%,
      inset: 12pt,
      radius: 6pt,
      fill: cfg.surface,
      stroke: 0.75pt + cfg.border,
    )[
      #_container_tag(id, "bar-chart")
      #if title != none {
        text(size: calc.max(defaults.body + 1pt, label_sz), weight: "bold", fill: cfg.ink, title)
        v(8pt)
      }
      #std.stack(
        dir: ttb,
        spacing: 8pt,
        ..items.map(it => {
          let lbl = it.at("label", default: "")
          let val = float(it.at("value", default: 0))
          let frac = calc.max(0.02, calc.min(1.0, if "pct" in it { float(it.pct) } else { val / denom }))
          let disp = if "display" in it { str(it.display) } else { str(it.at("value", default: "")) + unit }
          let tone = it.at("tone", default: "accent")
          let bar_col = _tone_pair(cfg, tone).fg
          std.grid(
            columns: (32%, 1fr, auto),
            column-gutter: 10pt,
            align: horizon,
            text(size: label_sz, fill: cfg.ink, lbl),
            block(width: 100%, height: bar_h, radius: 3pt, fill: cfg.surface_alt, clip: true)[
              #align(left, block(width: frac * 100%, height: bar_h, radius: 3pt, fill: bar_col))
            ],
            text(size: label_sz, weight: "bold", fill: cfg.ink, disp),
          )
        }),
      )
    ]
  }
}

#let timeline(items: (), id: none) = {
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let label_sz = calc.max(cfg.min_font, defaults.floor)
    let is_landscape = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    block(width: 100%, inset: (y: 4pt))[
      #_container_tag(id, "timeline")
      #if is_landscape and items.len() > 0 {
        std.grid(
          columns: items.map(_ => 1fr),
          column-gutter: 14pt,
          ..items.map(it => {
            let tone = it.at("tone", default: "accent")
            let pair = _tone_pair(cfg, tone)
            block(
              width: 100%,
              inset: 10pt,
              radius: 5pt,
              fill: cfg.surface,
              stroke: (top: 3pt + pair.fg, rest: 0.75pt + cfg.border),
            )[
              #badge(it.at("date", default: ""), tone: tone)
              #v(6pt)
              #text(size: calc.max(defaults.body, label_sz), weight: "bold", fill: cfg.ink, it.at("title", default: ""))
              #if "detail" in it and it.detail != "" {
                v(4pt)
                text(size: label_sz, fill: cfg.muted, it.detail)
              }
            ]
          }),
        )
      } else {
        std.stack(
          dir: ttb,
          spacing: 8pt,
          ..items.map(it => {
            let tone = it.at("tone", default: "accent")
            let pair = _tone_pair(cfg, tone)
            block(
              width: 100%,
              inset: (left: 12pt, y: 6pt, right: 8pt),
              stroke: (left: 2.5pt + pair.fg),
            )[
              #badge(it.at("date", default: ""), tone: tone)
              #h(8pt)
              #text(size: calc.max(defaults.body, label_sz), weight: "bold", fill: cfg.ink, it.at("title", default: ""))
              #if "detail" in it and it.detail != "" {
                v(3pt)
                text(size: label_sz, fill: cfg.muted, it.detail)
              }
            ]
          }),
        )
      }
    ]
  }
}

#let comparison(left-title: "Before", right-title: "After", id: none, left, right) = {
  _tag(id, "comparison")
  cols(gutter: 16pt)[
    #card(title: left-title, accent: "danger", left)
  ][
    #card(title: right-title, accent: "success", right)
  ]
}

#let table-clean(columns: auto, headers: (), rows: (), align: auto, variant: "minimal", id: none) = {
  context {
    let cfg = _sculta_state.get()
    let col_spec = if columns == auto and headers.len() > 0 {
      headers.map(_ => 1fr)
    } else {
      columns
    }
    let tbl_stroke = if variant == "boxed" {
      0.5pt + cfg.border
    } else {
      (_, y) => if y == 0 {
        (bottom: 1.25pt + cfg.accent)
      } else {
        (bottom: 0.5pt + cfg.divider)
      }
    }
    let tbl_align = if align == auto {
      left + horizon
    } else {
      align
    }
    block(width: 100%, inset: (y: 4pt))[
      #_container_tag(id, "table-clean")
      #table(
        columns: col_spec,
        align: tbl_align,
        inset: (x: 10pt, y: 7pt),
        stroke: tbl_stroke,
        fill: (_, y) => if y == 0 { cfg.accent_soft } else if calc.odd(y) { cfg.surface } else { cfg.bg },
        ..headers.map(h => text(weight: "bold", fill: cfg.ink, h)),
        ..rows.flatten(),
      )
    ]
  }
}

#let figure-ref(path, caption: none, fit: "contain", width: 100%, height: auto, frame: false, id: none) = {
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let cap_sz = calc.max(cfg.min_font, defaults.floor)
    // Include the caption's descenders in the tagged block's layout bounds.
    show figure.caption: set text(bottom-edge: "bounds", size: cap_sz, fill: cfg.muted)
    let inner = if frame {
      block(
        width: 100%,
        inset: 8pt,
        radius: 6pt,
        fill: cfg.surface,
        stroke: 0.6pt + cfg.border,
        align(center, image(path, width: width, height: height, fit: fit)),
      )
    } else {
      image(path, width: width, height: height, fit: fit)
    }
    block(width: 100%, inset: (top: 4pt, bottom: 8pt))[
      #_container_tag(id, "figure-ref", asset-path: path)
      #figure(
        inner,
        caption: caption,
      )
    ]
  }
}

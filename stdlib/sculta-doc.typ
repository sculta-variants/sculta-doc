// @sculta/doc:0.1.0 semantic standard library for Sculta-Doc.
// Wraps Typst layout primitives with deterministic theme tokens and metadata tags.

#let _sculta_state = state("sculta-doc-config", (
  format: "deck-16x9",
  theme: "slate-light",
  min_font: 11pt,
  safe_margin: 36pt,
  version: none,
  status: "draft",
  date: none,
  bg: rgb("#f8fafc"),
  surface: rgb("#ffffff"),
  border: rgb("#cbd5e1"),
  ink: rgb("#0f172a"),
  muted: rgb("#475569"),
  accent: rgb("#1d4ed8"),
  accent_soft: rgb("#eff6ff"),
))

#let _theme_tokens(theme) = {
  if theme == "slate-dark" {
    (
      bg: rgb("#0f172a"),
      surface: rgb("#1e293b"),
      border: rgb("#334155"),
      ink: rgb("#f8fafc"),
      muted: rgb("#cbd5e1"),
      accent: rgb("#60a5fa"),
      accent_soft: rgb("#1e3a5f"),
    )
  } else {
    (
      bg: rgb("#f8fafc"),
      surface: rgb("#ffffff"),
      border: rgb("#cbd5e1"),
      ink: rgb("#0f172a"),
      muted: rgb("#475569"),
      accent: rgb("#1d4ed8"),
      accent_soft: rgb("#eff6ff"),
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
  min_font: 11pt,
  safe_margin: 36pt,
  font: auto,
  version: none,
  status: "draft",
  date: none,
  body,
) = {
  let t = _theme_tokens(theme)
  let dims = _page_dims(format)
  let resolved_font = if font == auto {
    ("IBM Plex Sans", "Libertinus Serif")
  } else {
    font
  }
  let version_str = if version != none { str(version) } else { "" }
  let date_str = if date != none { str(date) } else { "" }

  _sculta_state.update((
    format: format,
    theme: theme,
    min_font: min_font,
    safe_margin: safe_margin,
    version: version_str,
    status: status,
    date: date_str,
    bg: t.bg,
    surface: t.surface,
    border: t.border,
    ink: t.ink,
    muted: t.muted,
    accent: t.accent,
    accent_soft: t.accent_soft,
  ))

  set page(
    width: dims.width,
    height: dims.height,
    margin: safe_margin,
    fill: t.bg,
  )
  set text(
    font: resolved_font,
    size: min_font,
    fill: t.ink,
  )
  show raw: set text(font: ("JetBrains Mono", "DejaVu Sans Mono"), size: 1.2em)
  set par(leading: 0.65em)
  metadata((
    sculta_doc_config: true,
    format: format,
    theme: theme,
    min_font_pt: min_font.pt(),
    safe_margin_pt: safe_margin.pt(),
    version: version_str,
    status: status,
    date: date_str,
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

#let slide(title: none, kicker: none, id: none, body) = {
  pagebreak(weak: true)
  _slide-scope("slide", id, context {
    let cfg = _sculta_state.get()
    if kicker != none {
      text(size: 11pt, weight: "bold", fill: cfg.accent, tracking: 0.08em, upper(kicker))
      v(2pt)
    }
    if title != none {
      text(size: 22pt, weight: "bold", fill: cfg.ink, title)
      v(10pt)
      line(length: 100%, stroke: 0.75pt + cfg.border)
      v(12pt)
    }
    body
  })
}

#let section-page(title: "", subtitle: none, id: none) = {
  pagebreak(weak: true)
  _slide-scope("section-page", id, context {
    let cfg = _sculta_state.get()
    align(horizon + left)[
      #box(
        inset: (left: 16pt),
        stroke: (left: 4pt + cfg.accent),
      )[
        #text(size: 30pt, weight: "bold", fill: cfg.ink, title)
        #if subtitle != none {
          v(8pt)
          text(size: 14pt, fill: cfg.muted, subtitle)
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
    widths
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

#let card(title: none, density: "normal", height: auto, id: none, body) = {
  let pad = if density == "compact" { 10pt } else { 14pt }
  context {
    let cfg = _sculta_state.get()
    block(
      width: 100%,
      height: height,
      inset: pad,
      radius: 6pt,
      fill: cfg.surface,
      stroke: 0.75pt + cfg.border,
    )[
      #_container_tag(id, "card")
      #if title != none {
        text(size: calc.max(13pt, cfg.min_font * 1.15), weight: "bold", fill: cfg.ink, title)
        v(6pt)
      }
      #body
    ]
  }
}

#let metric(value, label: "", id: none) = {
  context {
    let cfg = _sculta_state.get()
    block(
      width: 100%,
      inset: 12pt,
      radius: 6pt,
      fill: cfg.surface,
      stroke: 0.75pt + cfg.border,
    )[
      #_container_tag(id, "metric")
      #text(size: 22pt, weight: "bold", fill: cfg.accent, value)
      #if label != "" {
        v(3pt)
        text(size: cfg.min_font, fill: cfg.muted, label)
      }
    ]
  }
}

#let callout(tone: "info", title: none, id: none, body) = {
  let accent_color = if tone == "warn" {
    rgb("#b45309")
  } else if tone == "danger" {
    rgb("#b91c1c")
  } else if tone == "success" {
    rgb("#15803d")
  } else {
    rgb("#1d4ed8")
  }
  context {
    let cfg = _sculta_state.get()
    block(
      width: 100%,
      inset: 12pt,
      radius: 4pt,
      fill: cfg.accent_soft,
      stroke: (left: 3pt + accent_color, rest: 0.5pt + cfg.border),
    )[
      #_container_tag(id, "callout")
      #if title != none {
        text(weight: "bold", fill: cfg.ink, title)
        v(4pt)
      }
      #text(fill: cfg.ink, body)
    ]
  }
}

#let comparison(left-title: "Before", right-title: "After", id: none, left, right) = {
  _tag(id, "comparison")
  cols(gutter: 16pt)[
    #card(title: left-title, left)
  ][
    #card(title: right-title, right)
  ]
}

#let table-clean(columns: auto, headers: (), rows: (), id: none) = {
  context {
    let cfg = _sculta_state.get()
    let col_spec = if columns == auto and headers.len() > 0 {
      headers.map(_ => 1fr)
    } else {
      columns
    }
    block(width: 100%, inset: (y: 4pt))[
      #_container_tag(id, "table-clean")
      #table(
        columns: col_spec,
        inset: 8pt,
        stroke: 0.5pt + cfg.border,
        fill: (_, y) => if y == 0 { cfg.accent_soft } else if calc.odd(y) { cfg.surface } else { cfg.bg },
        ..headers.map(h => text(weight: "bold", fill: cfg.ink, h)),
        ..rows.flatten(),
      )
    ]
  }
}

#let figure-ref(path, caption: none, fit: "contain", width: 100%, id: none) = {
  // Include the caption's descenders in the tagged block's layout bounds.
  show figure.caption: set text(bottom-edge: "bounds")
  block(width: 100%, inset: (y: 4pt))[
    #_container_tag(id, "figure-ref", asset-path: path)
    #figure(
      image(path, width: width, fit: fit),
      caption: caption,
    )
  ]
}

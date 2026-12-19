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
  hero_bg: rgb("#0f172a"),
  hero_ink: rgb("#f8fafc"),
  hero_muted: rgb("#cbd5e1"),
  hero_accent: rgb("#60a5fa"),
  hero_border: rgb("#334155"),
  on_accent: rgb("#ffffff"),
))

#let _sculta_hero_stack = state("sculta-hero-stack", (false,))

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
      hero_bg: rgb("#172a46"),
      hero_ink: rgb("#f8fafc"),
      hero_muted: rgb("#cbd5e1"),
      hero_accent: rgb("#93c5fd"),
      hero_border: rgb("#3b82f6"),
      on_accent: rgb("#0f172a"),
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
      hero_bg: rgb("#1c1917"),
      hero_ink: rgb("#faf8f5"),
      hero_muted: rgb("#d6cfc2"),
      hero_accent: rgb("#a5b4fc"),
      hero_border: rgb("#44403c"),
      on_accent: rgb("#ffffff"),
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
      hero_bg: rgb("#0e2b40"),
      hero_ink: rgb("#f1f5f9"),
      hero_muted: rgb("#cbd5e1"),
      hero_accent: rgb("#7dd3fc"),
      hero_border: rgb("#38bdf8"),
      on_accent: rgb("#0b1120"),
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
      hero_bg: rgb("#0f172a"),
      hero_ink: rgb("#f8fafc"),
      hero_muted: rgb("#cbd5e1"),
      hero_accent: rgb("#60a5fa"),
      hero_border: rgb("#334155"),
      on_accent: rgb("#ffffff"),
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
    (floor: 11pt, body: 13.5pt, margin: 36pt, title: if format == "deck-16x9" { 27pt } else { 25pt }, cover: if format == "deck-16x9" { 40pt } else { 34pt }, metric: 30pt)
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

#let _as_content(v) = {
  if type(v) == content {
    v
  } else {
    str(v)
  }
}

#let _hero_scope(cfg, body) = {
  let is_brief = cfg.format == "letter" or cfg.format == "a4"
  set text(fill: cfg.hero_ink)
  set list(marker: text(fill: cfg.hero_accent, weight: "bold")[•])
  show heading.where(level: 1): it => block(above: 1.0em, below: 0.55em)[
    #text(
      size: if is_brief { calc.max(cfg.body_font * 2.1, 21pt) } else { calc.max(cfg.body_font * 1.65, 16pt) },
      weight: "bold",
      fill: cfg.hero_ink,
      it.body,
    )
  ]
  show heading.where(level: 2): it => block(
    above: if is_brief { 1.05em } else { 1.15em },
    below: if is_brief { 0.45em } else { 0.68em },
  )[
    #text(
      size: if is_brief { calc.max(cfg.body_font * 1.32, 13pt) } else { calc.max(cfg.body_font * 1.28, 12.5pt) },
      weight: "bold",
      fill: cfg.hero_ink,
      it.body,
    )
  ]
  show heading.where(level: 3): it => block(above: 0.9em, below: 0.45em)[
    #text(
      size: calc.max(cfg.body_font * 1.08, 10.5pt),
      weight: "bold",
      fill: cfg.hero_accent,
      it.body,
    )
  ]
  _sculta_hero_stack.update(s => s + (true,))
  body
  _sculta_hero_stack.update(s => s.slice(0, calc.max(1, s.len() - 1)))
}

#let _normal_scope(cfg, body) = {
  let is_brief = cfg.format == "letter" or cfg.format == "a4"
  set text(fill: cfg.ink)
  set list(marker: text(fill: cfg.accent, weight: "bold")[•])
  show heading.where(level: 1): it => block(above: 1.0em, below: 0.55em)[
    #text(
      size: if is_brief { calc.max(cfg.body_font * 2.1, 21pt) } else { calc.max(cfg.body_font * 1.65, 16pt) },
      weight: "bold",
      fill: cfg.ink,
      it.body,
    )
  ]
  show heading.where(level: 2): it => block(
    above: if is_brief { 1.05em } else { 1.15em },
    below: if is_brief { 0.45em } else { 0.68em },
  )[
    #text(
      size: if is_brief { calc.max(cfg.body_font * 1.32, 13pt) } else { calc.max(cfg.body_font * 1.28, 12.5pt) },
      weight: "bold",
      fill: cfg.ink,
      it.body,
    )
  ]
  show heading.where(level: 3): it => block(above: 0.9em, below: 0.45em)[
    #text(
      size: calc.max(cfg.body_font * 1.08, 10.5pt),
      weight: "bold",
      fill: cfg.accent,
      it.body,
    )
  ]
  _sculta_hero_stack.update(s => s + (false,))
  body
  _sculta_hero_stack.update(s => s.slice(0, calc.max(1, s.len() - 1)))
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

#let _accent_panel(
  id,
  role,
  fill: none,
  border: none,
  accent: none,
  edge: "top",
  strip: 3pt,
  height: auto,
  inset: 12pt,
  breakable: true,
  body,
) = {
  if accent == none {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: inset,
      radius: 5pt,
      fill: fill,
      stroke: border,
    )[
      #_container_tag(id, role)
      #body
    ]
  } else if edge == "left" {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: 0pt,
      radius: 0pt,
      fill: fill,
      stroke: border,
    )[
      #_container_tag(id, role)
      #std.grid(
        columns: (strip, 1fr),
        rows: if height != auto { (1fr,) } else { auto },
        fill: (x, _) => if x == 0 { accent } else { none },
        [],
        block(
          width: 100%,
          height: if height != auto { 100% } else { auto },
          inset: inset,
          body,
        ),
      )
    ]
  } else if height != auto {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: 0pt,
      radius: 0pt,
      fill: fill,
      stroke: border,
    )[
      #_container_tag(id, role)
      #std.grid(
        rows: (strip, 1fr),
        block(width: 100%, height: strip, fill: accent),
        block(width: 100%, height: 100%, inset: inset, body),
      )
    ]
  } else {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: 0pt,
      radius: 0pt,
      fill: fill,
      stroke: border,
    )[
      #_container_tag(id, role)
      #block(width: 100%, height: strip, above: 0pt, below: 0pt, fill: accent)
      #block(width: 100%, inset: inset, above: 0pt, below: 0pt, body)
    ]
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
    hero_bg: t.hero_bg,
    hero_ink: t.hero_ink,
    hero_muted: t.hero_muted,
    hero_accent: t.hero_accent,
    hero_border: t.hero_border,
    on_accent: t.on_accent,
  ))

  let is_deck = format == "deck-16x9" or format == "deck-4x3"
  let is_paged_brief = format == "letter" or format == "a4"
  let has_footer_band = is_deck or is_paged_brief
  let footer_reserve = if is_deck {
    resolved_min_font * 1.5 + 14pt
  } else if is_paged_brief {
    if resolved_min_font <= 9.5pt { 26pt } else { resolved_min_font * 1.5 + 14pt }
  } else {
    0pt
  }
  set page(
    width: dims.width,
    height: dims.height,
    margin: if has_footer_band {
      (top: resolved_margin, bottom: resolved_margin + footer_reserve, left: resolved_margin, right: resolved_margin)
    } else {
      resolved_margin
    },
    footer-descent: if has_footer_band { 0pt } else { 30% },
    footer: if has_footer_band {
      context {
        let cur = here().page()
        let slide_metas = query(<sculta-slide>).filter(m => m.location().page() == cur)
        let fsz = calc.max(resolved_min_font, defaults.floor)
        let footer_node = if slide_metas.len() > 0 {
          let fm = slide_metas.last().value.at("footer", default: none)
          if type(fm) == dictionary {
            let left = fm.at("left", default: "")
            let right_prefix = fm.at("right_prefix", default: "")
            let show_num = fm.at("show_page_num", default: false)
            let num_label = if show_num { counter(page).display("1 / 1", both: true) } else { "" }
            let right = if right_prefix != "" and num_label != "" {
              right_prefix + "  ·  " + num_label
            } else if right_prefix != "" {
              right_prefix
            } else {
              num_label
            }
            if left != "" or right != "" {
              std.stack(
                dir: ttb,
                spacing: 3.5pt,
                line(length: 100%, stroke: 0.5pt + t.divider),
                std.grid(
                  columns: (1fr, auto),
                  column-gutter: 12pt,
                  text(size: fsz, fill: t.muted, left),
                  text(size: fsz, weight: "bold", fill: t.muted, right),
                ),
              )
            }
          }
        } else if is_paged_brief {
          let total = counter(page).final().first()
          if total > 1 or footer_str != "" {
            std.stack(
              dir: ttb,
              spacing: 3pt,
              line(length: 100%, stroke: 0.5pt + t.divider),
              std.grid(
                columns: (1fr, auto),
                column-gutter: 12pt,
                text(size: resolved_min_font, fill: t.muted, footer_str),
                text(size: resolved_min_font, weight: "bold", fill: t.muted, "Page " + counter(page).display("1 / 1", both: true)),
              ),
            )
          }
        }
        if footer_node != none {
          block(width: 100%, height: 100%, inset: (bottom: resolved_margin + 1pt), align(bottom, footer_node))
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
    set block(above: 1.0em, below: 0.55em)
    set text(
      size: if is_paged_brief { calc.max(resolved_body_font * 2.1, 21pt) } else { calc.max(resolved_body_font * 1.65, 16pt) },
      weight: "bold",
      fill: t.ink,
    )
    it
  }
  show heading.where(level: 2): it => {
    set block(
      above: if is_paged_brief { 1.05em } else { 1.15em },
      below: if is_paged_brief { 0.45em } else { 0.68em },
    )
    set text(
      size: if is_paged_brief { calc.max(resolved_body_font * 1.32, 13pt) } else { calc.max(resolved_body_font * 1.28, 12.5pt) },
      weight: "bold",
      fill: t.ink,
    )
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
#let _slide-scope(role, id, footer_meta: none, body) = context {
  let scope = here()
  let cfg = _sculta_state.get()
  let defaults = _format_defaults(cfg.format)
  let floor_sz = calc.max(cfg.min_font, defaults.floor)
  let has_footer_band = cfg.format == "deck-16x9" or cfg.format == "deck-4x3" or cfg.format == "letter" or cfg.format == "a4"
  place(
    top + left,
    float: false,
    scope: "column",
    [#metadata((
      sculta_slide: true,
      sculta_slide_scope: scope,
      role: role,
      sculta_id: if id != none { id } else { "" },
      footer: footer_meta,
    )) <sculta-slide>],
  )
  show footnote: it => metadata((sculta_slide_note: scope, note: it.location())) + it
  show place.where(float: true): it => metadata((sculta_slide_float: scope, float: it.location())) + it
  body
  if not has_footer_band and type(footer_meta) == dictionary {
    let left_meta = footer_meta.at("left", default: "")
    let right_prefix = footer_meta.at("right_prefix", default: "")
    let show_num = footer_meta.at("show_page_num", default: false)
    let num_label = if show_num { counter(page).display("1 / 1", both: true) } else { "" }
    let right_meta = if right_prefix != "" and num_label != "" {
      right_prefix + "  ·  " + num_label
    } else if right_prefix != "" {
      right_prefix
    } else {
      num_label
    }
    if left_meta != "" or right_meta != "" {
      v(1fr)
      v(12pt)
      block(width: 100%, breakable: false, inset: (bottom: 4pt))[
        #line(length: 100%, stroke: 0.75pt + cfg.divider)
        #v(6pt)
        #std.grid(
          columns: (1fr, auto),
          column-gutter: 12pt,
          text(size: floor_sz, fill: cfg.muted, left_meta),
          text(size: floor_sz, weight: "bold", fill: cfg.muted, right_meta),
        )
      ]
    }
  }
  metadata((sculta_slide_end: scope))
}

#let badge(label, tone: "accent", id: none) = {
  context {
    let cfg = _sculta_state.get()
    let pair = if tone == "hero" {
      (fg: cfg.hero_accent, bg: cfg.hero_bg)
    } else {
      _tone_pair(cfg, tone)
    }
    let font_sz = calc.max(cfg.min_font, if cfg.format == "poster-a1" { 14pt } else if cfg.format == "deck-16x9" or cfg.format == "deck-4x3" { 11pt } else { 8.5pt })
    box(
      fill: pair.bg,
      stroke: (if tone == "hero" { 0.75pt } else { 0.5pt }) + pair.fg,
      radius: 99pt,
      inset: (x: 8.5pt, y: 4.5pt),
      baseline: 12%,
    )[
      #_tag(id, "badge")
      #text(size: font_sz, weight: "bold", fill: pair.fg, label)
    ]
  }
}

#let doc-header(title: "", subtitle: none, kicker: none, meta: none, tag: none, id: none) = {
  context {
    let cfg = _sculta_state.get()
    let in_hero = _sculta_hero_stack.get().last()
    let defaults = _format_defaults(cfg.format)
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    let h_sz = defaults.title + 5pt
    let bar_col = if in_hero { cfg.hero_accent } else { cfg.ink }
    let kicker_col = if in_hero { cfg.hero_accent } else { cfg.accent }
    let title_col = if in_hero { cfg.hero_ink } else { cfg.ink }
    let muted_col = if in_hero { cfg.hero_muted } else { cfg.muted }
    let rule_col = if in_hero { cfg.hero_border } else { cfg.divider }
    let badge_tone = if in_hero { "hero" } else { "accent" }
    block(width: 100%, above: 1.2em, below: 10pt)[
      #_tag(id, "doc-header")
      #set text(fill: title_col)
      #block(width: 100%, height: 2pt, fill: bar_col)
      #if kicker != none or meta != none or tag != none {
        v(6pt)
        std.grid(
          columns: (1fr, auto),
          column-gutter: 12pt,
          align: horizon,
          if kicker != none {
            text(size: floor_sz, weight: "bold", fill: kicker_col, tracking: 0.08em, upper(kicker))
          } else {
            []
          },
          if meta != none or tag != none {
            std.stack(
              dir: ltr,
              spacing: 8pt,
              ..if meta != none { (align(horizon, text(size: floor_sz, fill: muted_col, meta)),) } else { () },
              ..if tag != none { (badge(tag, tone: badge_tone),) } else { () },
            )
          } else {
            []
          },
        )
      }
      #block(width: 100%, above: calc.max(8pt, h_sz * 0.40), below: calc.max(10pt, h_sz * 0.40))[
        #set par(leading: 0.62em)
        #text(font: ("IBM Plex Serif", "IBM Plex Sans"), size: h_sz, weight: "bold", fill: title_col, title)
      ]
      #if subtitle != none {
        block(width: 100%, above: 0pt, below: calc.max(8pt, defaults.body * 0.65))[
          #set par(leading: 0.62em)
          #text(size: calc.max(defaults.body + 1.5pt, floor_sz), fill: muted_col, subtitle)
        ]
      }
      #line(length: 100%, stroke: 0.75pt + rule_col)
    ]
  }
}

#let cover-slide(title: "", subtitle: none, kicker: none, meta: none, tag: none, highlights: (), aside: none, page-num: true, id: none) = {
  pagebreak(weak: true)
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    let is_landscape = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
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
    let highlight_items = if highlights == none {
      ()
    } else if type(highlights) == array {
      highlights
    } else {
      (highlights,)
    }
    let accent_cycle = (cfg.accent, cfg.accent_2, cfg.ink)
    let render_highlight_card = (i, item) => {
      let item_tone = if type(item) == dictionary { item.at("tone", default: auto) } else { auto }
      let item_accent = if item_tone == auto { accent_cycle.at(calc.rem(i, 3)) } else { _tone_pair(cfg, item_tone).fg }
      _accent_panel(
        none,
        "card",
        fill: cfg.surface,
        border: 0.75pt + cfg.border,
        accent: item_accent,
        edge: "left",
        strip: 3.5pt,
        inset: (x: 14pt, y: 10pt),
        breakable: false,
      )[
        #if type(item) == dictionary {
          std.stack(
            dir: ttb,
            spacing: 6pt,
            text(size: 22pt, weight: "bold", fill: item_accent, _as_content(item.at("value", default: ""))),
            text(size: floor_sz, fill: cfg.muted, _as_content(item.at("label", default: ""))),
          )
        } else {
          text(size: calc.max(defaults.body, floor_sz), weight: "bold", fill: cfg.ink, _as_content(item))
        }
      ]
    }
    let render_chip = item => {
      let chip_content = if type(item) == dictionary {
        let val = item.at("value", default: "")
        let lbl = item.at("label", default: "")
        if val != "" and lbl != "" {
          [#_as_content(val) · #_as_content(lbl)]
        } else if val != "" {
          _as_content(val)
        } else {
          _as_content(lbl)
        }
      } else {
        _as_content(item)
      }
      badge(chip_content, tone: "neutral")
    }
    _slide-scope("section-page", id, footer_meta: (left: left_meta, right_prefix: version_date, show_page_num: page-num), {
      v(1fr)
      if is_landscape and (aside != none or highlight_items.len() > 0) {
        std.grid(
          columns: (58fr, 42fr),
          column-gutter: 28pt,
          align: horizon,
          [
            #block(width: 48pt, height: 3.5pt, radius: 2pt, fill: cfg.accent)
            #v(calc.max(12pt, defaults.cover * 0.35))
            #if tag != none or kicker != none {
              std.stack(
                dir: ltr,
                spacing: 10pt,
                ..if tag != none { (badge(tag, tone: "accent"),) } else { () },
                ..if kicker != none { (align(horizon, text(size: floor_sz, weight: "bold", fill: cfg.accent, tracking: 0.08em, upper(kicker))),) } else { () },
              )
              v(calc.max(12pt, defaults.cover * 0.42))
            }
            #block(width: 100%, above: 0pt, below: calc.max(12pt, defaults.cover * 0.42))[
              #set par(leading: 0.62em)
              #text(size: defaults.cover, weight: "bold", fill: cfg.ink, title)
            ]
            #if subtitle != none {
              text(size: calc.max(defaults.body + 1.5pt, floor_sz), fill: cfg.muted, subtitle)
            }
            #if aside != none and highlight_items.len() > 0 {
              v(16pt)
              std.grid(
                columns: highlight_items.map(_ => auto),
                column-gutter: 8pt,
                row-gutter: 8pt,
                ..highlight_items.map(render_chip),
              )
            }
          ],
          if aside != none {
            aside
          } else {
            std.stack(
              dir: ttb,
              spacing: 10pt,
              ..highlight_items.enumerate().map(((i, item)) => render_highlight_card(i, item)),
            )
          },
        )
      } else {
        block(
          width: 100%,
          inset: (left: 22pt, y: 8pt),
          stroke: (left: 4pt + cfg.accent),
        )[
          #if tag != none or kicker != none {
            std.stack(
              dir: ltr,
              spacing: 10pt,
              ..if tag != none { (badge(tag, tone: "accent"),) } else { () },
              ..if kicker != none { (align(horizon, text(size: floor_sz, weight: "bold", fill: cfg.accent, tracking: 0.08em, upper(kicker))),) } else { () },
            )
            v(calc.max(12pt, defaults.cover * 0.42))
          }
          #block(width: 100%, above: 0pt, below: calc.max(12pt, defaults.cover * 0.42))[
            #set par(leading: 0.62em)
            #text(size: defaults.cover, weight: "bold", fill: cfg.ink, title)
          ]
          #if subtitle != none {
            block(width: 92%)[
              #text(size: calc.max(defaults.body + 1.5pt, floor_sz), fill: cfg.muted, subtitle)
            ]
          }
        ]
        if aside != none {
          v(16pt)
          aside
        }
        if highlight_items.len() > 0 {
          v(20pt)
          if highlight_items.len() <= 3 and is_landscape {
            std.grid(
              columns: highlight_items.map(_ => 1fr),
              column-gutter: 12pt,
              ..highlight_items.enumerate().map(((i, item)) => render_highlight_card(i, item)),
            )
          } else {
            std.stack(
              dir: ttb,
              spacing: 10pt,
              ..highlight_items.enumerate().map(((i, item)) => render_highlight_card(i, item)),
            )
          }
        }
      }
      v(1.1fr)
    })
  }
}

#let slide(title: none, kicker: none, subtitle: none, footer: auto, page-num: true, id: none, body) = {
  pagebreak(weak: true)
  context {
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
    _slide-scope("slide", id, footer_meta: (left: resolved_footer, right_prefix: "", show_page_num: page-num), {
      if kicker != none {
        block(width: 100%, above: 0pt, below: calc.max(8pt, defaults.title * 0.40))[
          #text(size: floor_sz, weight: "bold", fill: cfg.accent, tracking: 0.08em, upper(kicker))
        ]
      }
      if title != none {
        block(width: 100%, above: 0pt, below: calc.max(9pt, defaults.title * 0.40))[
          #set par(leading: 0.62em)
          #text(size: defaults.title, weight: "bold", fill: cfg.ink, title)
        ]
        if subtitle != none {
          block(width: 100%, above: 0pt, below: calc.max(9pt, defaults.body * 0.65))[
            #set par(leading: 0.62em)
            #text(size: calc.max(cfg.body_font, floor_sz), fill: cfg.muted, subtitle)
          ]
        }
        block(width: 100%, height: 1.5pt, fill: cfg.divider, align(left, block(width: 64pt, height: 1.5pt, fill: cfg.accent)))
        v(12pt)
      }
      body
    })
  }
}

#let section-page(title: "", subtitle: none, kicker: none, id: none) = {
  pagebreak(weak: true)
  _slide-scope("section-page", id, footer_meta: none, context {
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
          v(calc.max(12pt, defaults.cover * 0.42))
        }
        #block(width: 100%, above: 0pt, below: calc.max(12pt, defaults.cover * 0.42))[
          #set par(leading: 0.62em)
          #text(size: defaults.cover, weight: "bold", fill: cfg.ink, title)
        ]
        #if subtitle != none {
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
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let is_brief = cfg.format == "letter" or cfg.format == "a4"
    let pad = if is_brief {
      if density == "compact" { 7pt } else { 10pt }
    } else if cfg.format == "poster-a1" {
      if density == "compact" { 13pt } else { 18pt }
    } else {
      if density == "compact" { 9pt } else { 13pt }
    }
    let is_hero = variant == "hero"
    let is_flat = variant == "flat"
    let fill_col = if is_hero {
      cfg.hero_bg
    } else if is_flat {
      cfg.surface_alt
    } else {
      cfg.surface
    }
    let outer_border = if is_hero {
      0.75pt + cfg.hero_border
    } else if is_flat {
      none
    } else {
      0.75pt + cfg.border
    }
    let ac = if accent == none {
      none
    } else if is_hero {
      cfg.hero_accent
    } else {
      _tone_pair(cfg, accent).fg
    }
    let title_col = if is_hero { cfg.hero_ink } else { cfg.ink }
    let inner_content = [
      #if title != none {
        text(size: calc.max(defaults.body + 1.5pt, cfg.min_font * 1.15), weight: "bold", fill: title_col, title)
        v(5pt)
      }
      #if is_hero {
        _hero_scope(cfg, body)
      } else {
        _normal_scope(cfg, body)
      }
    ]
    _accent_panel(
      id,
      "card",
      fill: fill_col,
      border: outer_border,
      accent: ac,
      edge: if is_flat { "left" } else { "top" },
      strip: if is_flat { 3pt } else { 2.5pt },
      height: height,
      inset: pad,
      inner_content,
    )
  }
}

#let metric(value, label: "", delta: none, tone: "accent", variant: "panel", id: none) = {
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let is_hero = variant == "hero"
    let pair = _tone_pair(cfg, tone)
    let top_col = if is_hero { cfg.hero_accent } else { pair.fg }
    let border_col = if is_hero { cfg.hero_border } else { cfg.border }
    let fill_col = if is_hero { cfg.hero_bg } else { cfg.surface }
    let val_col = if is_hero { cfg.hero_ink } else { pair.fg }
    let lbl_col = if is_hero { cfg.hero_muted } else { cfg.muted }
    let delta_tone = if is_hero { "hero" } else { tone }
    let label_sz = calc.max(cfg.min_font, defaults.floor)
    _accent_panel(
      id,
      "metric",
      fill: fill_col,
      border: 0.75pt + border_col,
      accent: top_col,
      edge: "top",
      strip: 3pt,
      inset: 12pt,
      breakable: false,
    )[
      #std.stack(
        dir: ttb,
        spacing: if cfg.format == "poster-a1" { 14pt } else if cfg.format == "deck-16x9" or cfg.format == "deck-4x3" { 8pt } else { 6pt },
        text(size: defaults.metric, weight: "bold", fill: val_col, value),
        ..if label != "" { (text(size: label_sz, fill: lbl_col, label),) } else { () },
        ..if delta != none { (badge(delta, tone: delta_tone),) } else { () },
      )
    ]
  }
}

#let callout(tone: "info", title: none, variant: "panel", id: none, body) = {
  context {
    let cfg = _sculta_state.get()
    let is_hero = variant == "hero"
    let pair = _tone_pair(cfg, tone)
    let accent_col = if is_hero { cfg.hero_accent } else { pair.fg }
    let fill_col = if is_hero { cfg.hero_bg } else { pair.bg }
    let border_col = if is_hero { cfg.hero_border } else { cfg.border }
    let title_col = if is_hero { cfg.hero_accent } else { pair.fg }
    _accent_panel(
      id,
      "callout",
      fill: fill_col,
      border: 0.5pt + border_col,
      accent: accent_col,
      edge: "left",
      strip: 3.5pt,
      inset: 12pt,
    )[
      #if title != none {
        text(weight: "bold", fill: title_col, title)
        v(4pt)
      }
      #if is_hero {
        _hero_scope(cfg, body)
      } else {
        _normal_scope(cfg, body)
      }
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
    let in_hero = _sculta_hero_stack.get().last()
    let defaults = _format_defaults(cfg.format)
    let label_sz = calc.max(cfg.min_font, defaults.floor)
    let is_landscape = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    let render_card = it => {
      let tone = it.at("tone", default: "accent")
      let pair = _tone_pair(cfg, tone)
      _accent_panel(
        none,
        "card",
        fill: cfg.surface,
        border: 0.75pt + cfg.border,
        accent: pair.fg,
        edge: "top",
        strip: 3pt,
        inset: 10pt,
        breakable: false,
      )[
        #badge(it.at("date", default: ""), tone: tone)
        #v(6pt)
        #text(size: calc.max(defaults.body, label_sz), weight: "bold", fill: cfg.ink, it.at("title", default: ""))
        #if "detail" in it and it.detail != "" {
          v(4pt)
          text(size: label_sz, fill: cfg.muted, it.detail)
        }
      ]
    }
    let render_vertical = () => std.stack(
      dir: ttb,
      spacing: 8pt,
      ..items.map(it => {
        let tone = it.at("tone", default: "accent")
        let pair = _tone_pair(cfg, tone)
        let strip_col = if in_hero { cfg.hero_accent } else { pair.fg }
        let title_col = if in_hero { cfg.hero_ink } else { cfg.ink }
        let detail_col = if in_hero { cfg.hero_muted } else { cfg.muted }
        let date_tone = if in_hero { "hero" } else { tone }
        block(
          width: 100%,
          inset: (left: 12pt, y: 6pt, right: 8pt),
          stroke: (left: 2.5pt + strip_col),
        )[
          #badge(it.at("date", default: ""), tone: date_tone)
          #h(8pt)
          #text(size: calc.max(defaults.body, label_sz), weight: "bold", fill: title_col, it.at("title", default: ""))
          #if "detail" in it and it.detail != "" {
            v(3pt)
            text(size: label_sz, fill: detail_col, it.detail)
          }
        ]
      }),
    )
    block(width: 100%, inset: (y: 4pt))[
      #_container_tag(id, "timeline")
      #if is_landscape and items.len() > 0 {
        layout(avail => {
          if avail.width >= items.len() * 135pt {
            std.grid(
              columns: items.map(_ => 1fr),
              column-gutter: 12pt,
              ..items.map(render_card),
            )
          } else if items.len() >= 3 and avail.width >= 270pt {
            std.grid(
              columns: (1fr, 1fr),
              column-gutter: 10pt,
              row-gutter: 10pt,
              ..items.map(render_card),
            )
          } else {
            render_vertical()
          }
        })
      } else {
        render_vertical()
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

#let table-clean(columns: auto, headers: (), rows: (), align: auto, variant: "minimal", highlight-col: none, id: none) = {
  context {
    let cfg = _sculta_state.get()
    let has_headers = headers.len() > 0
    let col_spec = if columns == auto and has_headers {
      headers.map(_ => 1fr)
    } else {
      columns
    }
    let hl = if type(highlight-col) == int { highlight-col } else { none }
    let num_cols = if type(col_spec) == array {
      col_spec.len()
    } else if type(col_spec) == int {
      col_spec
    } else {
      headers.len()
    }
    let flat_cells = rows.flatten()
    let body_cells = if hl == none or num_cols <= 0 {
      flat_cells
    } else {
      let out = ()
      let col_idx = 0
      for c in flat_cells {
        if type(c) == content and (c.func() == table.hline or c.func() == table.vline) {
          out.push(c)
        } else {
          if calc.rem(col_idx, num_cols) == hl {
            out.push(text(weight: "bold", fill: cfg.ink)[#c])
          } else {
            out.push(c)
          }
          col_idx += 1
        }
      }
      out
    }
    let tbl_inset = if cfg.format == "letter" or cfg.format == "a4" {
      (x: 8pt, y: 5.5pt)
    } else if cfg.format == "poster-a1" {
      (x: 14pt, y: 10pt)
    } else {
      (x: 10pt, y: 8pt)
    }
    let tbl_stroke = if variant == "boxed" {
      0.5pt + cfg.border
    } else {
      (_, y) => if has_headers and y == 0 {
        (bottom: 1.5pt + cfg.ink)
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
      #set text(fill: cfg.ink)
      #table(
        columns: col_spec,
        align: tbl_align,
        inset: tbl_inset,
        stroke: tbl_stroke,
        fill: (x, y) => if has_headers and y == 0 {
          if hl != none and x == hl { cfg.accent } else { cfg.surface_alt }
        } else if hl != none and x == hl {
          cfg.accent_soft
        } else if calc.odd(y) {
          cfg.surface
        } else {
          cfg.bg
        },
        ..headers.enumerate().map(((i, h)) => {
          let fg = if hl != none and i == hl { cfg.on_accent } else { cfg.ink }
          text(weight: "bold", fill: fg)[#h]
        }),
        ..body_cells,
      )
    ]
  }
}

#let figure-ref(path, caption: none, fit: "contain", width: 100%, height: auto, frame: false, id: none) = {
  context {
    let cfg = _sculta_state.get()
    let in_hero = _sculta_hero_stack.get().last()
    let defaults = _format_defaults(cfg.format)
    let cap_sz = calc.max(cfg.min_font, defaults.floor)
    let cap_col = if in_hero { cfg.hero_muted } else { cfg.muted }
    // Include the caption's descenders in the tagged block's layout bounds.
    show figure.caption: set text(bottom-edge: "bounds", size: cap_sz, fill: cap_col)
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

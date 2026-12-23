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
  hero_muted: rgb("#e2e8f0"),
  hero_accent: rgb("#60a5fa"),
  hero_border: rgb("#334155"),
  hero_chip: rgb("#1e293b"),
  on_accent: rgb("#ffffff"),
))

#let _sculta_hero_stack = state("sculta-hero-stack", (false,))
#let _sculta_grid_row = state("sculta-grid-row", (none,))
#let _sculta_grid_depth = state("sculta-grid-depth", 0)
#let _ctx_func = (context {}).func()
#let _seq_func = [a#strong[b]].func()
#let _is_grid_special(it) = type(it) == content and it.func() in (std.grid.cell, std.grid.hline, std.grid.vline, std.grid.header, std.grid.footer)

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

#let _remaining_page_height(cfg, avail_h) = {
  let pg_h = _page_dims(cfg.format).height
  let is_deck = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
  let is_brief = cfg.format == "letter" or cfg.format == "a4"
  let footer_reserve = if is_deck {
    cfg.min_font * 1.5 + 14pt
  } else if is_brief {
    if cfg.min_font <= 9.5pt { 26pt } else { cfg.min_font * 1.5 + 14pt }
  } else {
    0pt
  }
  calc.min(avail_h, pg_h - cfg.safe_margin - footer_reserve - here().position().y)
}

#let _with_grid_row(row_info, body) = {
  if type(body) != content {
    body
  } else if _is_grid_special(body) {
    if body.func() == std.grid.cell and body.has("body") {
      let f = body.fields()
      let inner = f.remove("body")
      std.grid.cell(..f)[#_sculta_grid_row.update(s => s + (row_info,))#inner#_sculta_grid_row.update(s => s.slice(0, calc.max(1, s.len() - 1)))]
    } else {
      body
    }
  } else {
    [#_sculta_grid_row.update(s => s + (row_info,))#body#_sculta_grid_row.update(s => s.slice(0, calc.max(1, s.len() - 1)))]
  }
}

#let _query_grid_cells(grid_loc) = {
  let end_meta = query(selector(<sculta-grid-end>).after(grid_loc)).find(m => m.value == grid_loc)
  if end_meta != none {
    query(selector(<sculta-grid-cell>).after(grid_loc).before(end_meta.location()))
      .filter(m => m.value.grid_loc == grid_loc)
  } else {
    ()
  }
}

#let _resolve_grid_panel(cfg, height, row_info, render_panel, with_extra: false) = {
  let emit = (h, tagged, extra) => if with_extra {
    render_panel(h, tagged, extra)
  } else {
    render_panel(h, tagged)
  }
  if height != auto or row_info == none {
    emit(height, true, 0pt)
  } else {
    layout(avail => {
      let finite_w = avail.width != float.inf * 1pt and avail.width > 20pt
      if not finite_w {
        emit(auto, true, 0pt)
      } else {
        let nat_h = measure(width: avail.width, emit(auto, false, 0pt)).height
        [#metadata((grid_loc: row_info.grid_loc, row: row_info.row, cell: row_info.cell, h: nat_h)) <sculta-grid-cell>]
        let row_cells = _query_grid_cells(row_info.grid_loc).filter(m => m.value.row == row_info.row)
        let counts = (:)
        for m in row_cells {
          let ck = str(m.value.cell)
          counts.insert(ck, counts.at(ck, default: 0) + 1)
        }
        let all_single_panel = counts.len() >= 2 and counts.values().all(n => n == 1)
        let sibling_hs = row_cells.map(m => m.value.h)
        let min_h = if sibling_hs.len() > 0 { calc.min(..sibling_hs) } else { nat_h }
        let max_h = if sibling_hs.len() > 0 { calc.max(..sibling_hs) } else { nat_h }
        let is_brief = cfg.format == "letter" or cfg.format == "a4"
        let pg_h = _page_dims(cfg.format).height
        let footer_reserve = if is_brief {
          if cfg.min_font <= 9.5pt { 26pt } else { cfg.min_font * 1.5 + 14pt }
        } else {
          0pt
        }
        let page_remaining = pg_h - cfg.safe_margin - footer_reserve - here().position().y
        let fits_page = if is_brief {
          max_h <= avail.height + 0.5pt and max_h <= page_remaining - 4pt
        } else {
          max_h <= avail.height + 0.5pt
        }
        let max_delta = if is_brief { 140pt } else { 180pt }
        let stretch_h = if all_single_panel and max_h > 0pt and fits_page and (max_h - min_h) <= max_delta {
          max_h
        } else {
          auto
        }
        let extra_h = if stretch_h != auto {
          calc.max(0pt, stretch_h - nat_h)
        } else {
          0pt
        }
        emit(stretch_h, true, extra_h)
      }
    })
  }
}

#let _unwrap_single(item) = {
  if type(item) == content and item.has("children") {
    let meaningful = item.children.filter(c => {
      if c == [ ] or c == parbreak() or c == linebreak() {
        false
      } else if c.has("text") and c.text.trim() == "" {
        false
      } else {
        true
      }
    })
    if meaningful.len() == 1 {
      _unwrap_single(meaningful.first())
    } else {
      meaningful
    }
  } else {
    (item,)
  }
}

#let _is_single_cell_item(item) = {
  if type(item) != content or _is_grid_special(item) {
    false
  } else {
    let parts = _unwrap_single(item)
    parts.len() == 2 and type(parts.at(0)) == content and parts.at(0).func() == metadata and parts.at(0).at("label", default: none) == <sculta-panel> and type(parts.at(1)) == content and parts.at(1).func() == _ctx_func
  }
}

#let _contains_panel(item) = {
  if type(item) != content {
    false
  } else if item.func() == metadata and item.at("label", default: none) == <sculta-panel> {
    true
  } else if item.has("children") {
    item.children.any(_contains_panel)
  } else if item.has("body") {
    _contains_panel(item.body)
  } else {
    false
  }
}

#let _has_breakable_space(item) = {
  if type(item) == str {
    item.match(regex("[ \\t\\n\\r]")) != none
  } else if type(item) == content {
    let f = item.func()
    if f in (box, image, line, rect, circle, ellipse, polygon, curve) {
      false
    } else if item == [ ] or item == linebreak() or item == parbreak() {
      true
    } else if item.has("text") and type(item.text) == str {
      item.text.match(regex("[ \\t\\n\\r]")) != none
    } else if item.has("children") {
      item.children.any(_has_breakable_space)
    } else if item.has("body") {
      _has_breakable_space(item.body)
    } else if item.has("child") {
      _has_breakable_space(item.child)
    } else {
      false
    }
  } else {
    false
  }
}

#let _br_wrap_atom(atom, m) = if m == "strong" {
  strong(atom)
} else if m == "emph" {
  emph(atom)
} else {
  atom
}

#let _br_flush_cur(runs, cur) = if cur.len() > 0 {
  (runs: runs + (cur.fold([], (acc, x) => [#acc#x]),), cur: ())
} else {
  (runs: runs, cur: ())
}

#let _br_append_text(s, m, runs, cur, is_raw: false) = {
  let parts = s.split(regex("[ \\t\\n\\r]+"))
  let cur_runs = runs
  let cur_buf = cur
  for (idx, part) in parts.enumerate() {
    if idx > 0 {
      let flushed = _br_flush_cur(cur_runs, cur_buf)
      cur_runs = flushed.runs
      cur_buf = flushed.cur
    }
    if part != "" {
      let atom = if is_raw { raw(part) } else { part }
      cur_buf.push(_br_wrap_atom(atom, m))
    }
  }
  (ok: true, runs: cur_runs, cur: cur_buf)
}

#let _collect_breakable_runs_walk(node, m, runs, cur) = {
  if type(node) == str {
    _br_append_text(node, m, runs, cur)
  } else if type(node) == content {
    if node == [ ] or node == linebreak() or node == parbreak() {
      let flushed = _br_flush_cur(runs, cur)
      (ok: true, runs: flushed.runs, cur: flushed.cur)
    } else {
      let f = node.func()
      if f == raw and not node.at("block", default: false) and node.has("text") and type(node.text) == str and not node.has("lang") and not node.has("tab-size") {
        _br_append_text(node.text, m, runs, cur, is_raw: true)
      } else if f == strong and node.has("body") and not node.has("delta") {
        if m == "plain" {
          _collect_breakable_runs_walk(node.body, "strong", runs, cur)
        } else {
          (ok: false, runs: (), cur: ())
        }
      } else if f == emph and node.has("body") {
        if m == "plain" {
          _collect_breakable_runs_walk(node.body, "emph", runs, cur)
        } else {
          (ok: false, runs: (), cur: ())
        }
      } else if f == smartquote {
        cur.push(_br_wrap_atom(node, m))
        (ok: true, runs: runs, cur: cur)
      } else if f in (box, image, line, rect, circle, ellipse, polygon, curve) {
        cur.push(_br_wrap_atom(node, m))
        (ok: true, runs: runs, cur: cur)
      } else if f == text and node.has("text") and type(node.text) == str {
        _br_append_text(node.text, m, runs, cur)
      } else if f == _seq_func and node.has("children") {
        let st = (ok: true, runs: runs, cur: cur)
        for ch in node.children {
          st = _collect_breakable_runs_walk(ch, m, st.runs, st.cur)
          if not st.ok {
            return st
          }
        }
        st
      } else {
        (ok: false, runs: (), cur: ())
      }
    }
  } else {
    (ok: false, runs: (), cur: ())
  }
}

#let _collect_breakable_runs(item, mode: "plain") = {
  let res = _collect_breakable_runs_walk(item, mode, (), ())
  if not res.ok {
    (ok: false, runs: ())
  } else {
    let flushed = _br_flush_cur(res.runs, res.cur)
    (ok: true, runs: flushed.runs)
  }
}

#let _cell_min_width_sound(raw_item, rendered_item, wrap_cell) = {
  if not _has_breakable_space(raw_item) {
    (ok: true, width: measure([#rendered_item]).width)
  } else {
    let res = _collect_breakable_runs(raw_item)
    if not res.ok {
      (ok: false, width: 0pt)
    } else if res.runs.len() == 0 {
      (ok: true, width: 0pt)
    } else {
      (ok: true, width: calc.max(..res.runs.map(r => measure(wrap_cell(r)).width)))
    }
  }
}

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
      success_soft: rgb("#102a24"),
      warn: rgb("#fbbf24"),
      warn_soft: rgb("#2b2112"),
      danger: rgb("#f87171"),
      danger_soft: rgb("#2f171d"),
      hero_bg: rgb("#172a46"),
      hero_ink: rgb("#f8fafc"),
      hero_muted: rgb("#e2e8f0"),
      hero_accent: rgb("#93c5fd"),
      hero_border: rgb("#3b82f6"),
      hero_chip: rgb("#0f172a"),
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
      hero_muted: rgb("#e7e5e4"),
      hero_accent: rgb("#a5b4fc"),
      hero_border: rgb("#44403c"),
      hero_chip: rgb("#292524"),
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
      hero_muted: rgb("#e2e8f0"),
      hero_accent: rgb("#7dd3fc"),
      hero_border: rgb("#38bdf8"),
      hero_chip: rgb("#070d19"),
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
      hero_muted: rgb("#e2e8f0"),
      hero_accent: rgb("#60a5fa"),
      hero_border: rgb("#334155"),
      hero_chip: rgb("#1e293b"),
      on_accent: rgb("#ffffff"),
    )
  }
}

#let _format_defaults(format) = {
  if format == "deck-16x9" {
    (floor: 11pt, body: 14pt, margin: 36pt, title: 29pt, cover: 48pt, metric: 36pt)
  } else if format == "deck-4x3" {
    (floor: 11pt, body: 14pt, margin: 36pt, title: 27pt, cover: 40pt, metric: 34pt)
  } else if format == "poster-a1" {
    (floor: 14pt, body: 21pt, margin: 56pt, title: 52pt, cover: 64pt, metric: 52pt)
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
  tagged: true,
  body,
) = {
  if accent == none {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: inset,
      radius: 6pt,
      fill: fill,
      stroke: border,
    )[
      #if tagged { _container_tag(id, role) }
      #body
    ]
  } else if edge == "left" {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: 0pt,
      radius: (top-right: 6pt, bottom-right: 6pt),
      fill: fill,
      stroke: border,
    )[
      #if tagged { _container_tag(id, role) }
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
  } else {
    block(
      width: 100%,
      height: height,
      breakable: breakable,
      inset: 0pt,
      radius: 6pt,
      fill: fill,
      stroke: border,
    )[
      #if tagged { _container_tag(id, role) }
      #block(
        width: 100%,
        height: strip,
        above: 0pt,
        below: 0pt,
        radius: (top-left: 5.5pt, top-right: 5.5pt),
        fill: accent,
      )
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
    hero_chip: t.hero_chip,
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
    background: if is_deck {
      align(top, std.grid(
        columns: (72fr, 28fr),
        block(width: 100%, height: 3.5pt, fill: t.accent),
        block(width: 100%, height: 3.5pt, fill: t.accent_2),
      ))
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
  set raw(theme: none)
  let raw_floor = calc.max(resolved_min_font, defaults.floor)
  show raw.where(block: false): it => context {
    let in_hero = _sculta_hero_stack.get().last()
    let raw_bg = if in_hero { t.hero_chip } else { t.surface_alt }
    let raw_fg = if in_hero { t.hero_ink } else { t.ink }
    // `text.size` here already includes raw's 0.8em show-set, so 1.15x yields 0.92x surrounding
    // prose size, and `raw_floor` enforces an absolute floor inside smaller text scopes.
    let raw_sz = calc.max(text.size * 1.15, raw_floor)
    highlight(
      fill: raw_bg,
      radius: 2pt,
      extent: 1pt,
      text(font: ("JetBrains Mono", "DejaVu Sans Mono"), size: raw_sz, fill: raw_fg, it),
    )
  }
  show raw.where(block: true): it => context {
    let in_hero = _sculta_hero_stack.get().last()
    let raw_bg = if in_hero { t.hero_chip } else { t.surface_alt }
    let raw_fg = if in_hero { t.hero_ink } else { t.ink }
    let raw_stroke = if in_hero { 0.5pt + t.hero_border } else { 0.5pt + t.border }
    let raw_sz = calc.max(text.size * 1.15, raw_floor)
    block(
      width: 100%,
      inset: 9pt,
      radius: 4pt,
      fill: raw_bg,
      stroke: raw_stroke,
      text(font: ("JetBrains Mono", "DejaVu Sans Mono"), size: raw_sz, fill: raw_fg, it),
    )
  }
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
      (fg: cfg.hero_bg, bg: cfg.hero_accent)
    } else {
      _tone_pair(cfg, tone)
    }
    let poster = cfg.format == "poster-a1"
    let deck = cfg.format in ("deck-16x9", "deck-4x3")
    let font_sz = calc.max(cfg.min_font, if poster { 15pt } else if deck { 11.5pt } else { 8.5pt })
    box(
      fill: pair.bg,
      stroke: if tone == "hero" { none } else { 0.5pt + pair.fg },
      radius: 99pt,
      inset: if poster { (x: 11pt, y: 5.5pt) } else { (x: if deck { 9pt } else { 8.5pt }, y: 4.5pt) },
      baseline: 12%,
    )[
      #_tag(id, "badge")
      #text(size: font_sz, weight: "bold", fill: pair.fg, label)
    ]
  }
}

// Validate public arguments before passing them to Typst layout and numeric functions.
#let _check_text(arg, v) = {
  assert(v == none or type(v) in (str, symbol, content), message: arg + " must be none, a string, a symbol, or content")
}

#let _tufte_num(val) = {
  if type(val) == str {
    let normalized = val.replace(
      regex("(^|[\\s($])-(\\d)"),
      m => m.captures.at(0) + "\u{2212}" + m.captures.at(1),
    )
    text(features: ("tnum",), normalized)
  } else if type(val) == content {
    text(features: ("tnum",))[#val]
  } else {
    text(features: ("tnum",), val)
  }
}

#let doc-header(title: "", subtitle: none, kicker: none, meta: none, tag: none, variant: "editorial", authors: none, id: none) = {
  assert(variant in ("editorial", "hero"), message: "doc-header variant must be editorial or hero")
  _check_text("doc-header authors", authors)
  context {
    let cfg = _sculta_state.get()
    let poster = cfg.format == "poster-a1"
    let banner = variant == "hero"
    let in_hero = banner or _sculta_hero_stack.get().last()
    let defaults = _format_defaults(cfg.format)
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    let h_sz = if poster { defaults.cover } else { defaults.title + 5pt }
    let bar_col = if in_hero { cfg.hero_accent } else { cfg.ink }
    let kicker_col = if in_hero { cfg.hero_accent } else { cfg.accent }
    let title_col = if in_hero { cfg.hero_ink } else { cfg.ink }
    let muted_col = if in_hero { cfg.hero_muted } else { cfg.muted }
    let rule_col = if in_hero { cfg.hero_border } else { cfg.divider }
    let badge_tone = if in_hero { "hero" } else { "accent" }
    block(
      width: 100%,
      above: 1.2em,
      below: if poster { 26pt } else { 10pt },
      fill: if banner { cfg.hero_bg },
      stroke: if banner { (top: 4pt + cfg.hero_accent) },
      radius: if banner { 6pt } else { 0pt },
      inset: if not banner { 0pt } else if poster { 28pt } else { 18pt },
    )[
      #_tag(id, "doc-header")
      #set text(fill: title_col)
      #if not banner { block(width: 100%, height: 2pt, fill: bar_col) }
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
      #block(width: 100%, above: calc.max(8pt, h_sz * 0.40), below: calc.max(11pt, h_sz * 0.44))[
        #set par(leading: 0.62em)
        #text(font: ("IBM Plex Serif", "IBM Plex Sans"), size: h_sz, weight: "bold", fill: title_col, title)
      ]
      #if subtitle != none {
        block(width: 100%, above: 0pt, below: calc.max(8pt, defaults.body * 0.65))[
          #set par(leading: 0.62em)
          #text(size: calc.max(if poster { 26pt } else { defaults.body + 1.5pt }, floor_sz), fill: muted_col, subtitle)
        ]
      }
      #if authors != none {
        block(above: if poster { 16pt } else { 8pt }, below: if poster { 18pt } else { 8pt })[
          #text(size: calc.max(if poster { 22pt } else { defaults.body }, floor_sz), fill: muted_col, authors)
        ]
      }
      #if not banner { line(length: 100%, stroke: 0.75pt + rule_col) }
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
    let left_meta = if cfg.footer != "" or meta == none { cfg.footer } else { meta }
    let byline = if cfg.footer != "" { meta }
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
    let is_dark = cfg.theme in ("slate-dark", "midnight-dark")
    let accent_cycle = (cfg.accent, cfg.accent_2, if is_dark { cfg.hero_accent } else { cfg.muted })
    let count = highlight_items.len()
    let split = is_landscape and aside != none
    let strip = is_landscape and aside == none and count >= 1 and count <= 4
    let headline_sz = if split and cfg.format == "deck-16x9" { 44pt } else { defaults.cover }
    let label_sz = calc.max(defaults.body, floor_sz)
    let detail_sz = if strip { calc.max(defaults.body - 1.5pt, 12.5pt, floor_sz) } else { floor_sz }
    let byline_sz = if is_landscape { calc.max(defaults.body - 2pt, 12.5pt, floor_sz) } else { floor_sz }
    let strip_inset = 18pt
    let strip_value_sz = 34pt
    let numeral = (val, size) => text(size: size, weight: "bold", _tufte_num(_as_content(val)))
    let render_highlight_card = (i, item, value_sz: 22pt, height: auto) => {
      let item_tone = if type(item) == dictionary { item.at("tone", default: auto) } else { auto }
      let item_accent = if item_tone == auto { accent_cycle.at(calc.rem(i, 3)) } else { _tone_pair(cfg, item_tone).fg }
      _accent_panel(
        none,
        "card",
        fill: cfg.surface,
        border: 0.5pt + cfg.border,
        accent: item_accent,
        edge: if strip { "top" } else { "left" },
        strip: 3.5pt,
        height: height,
        inset: if strip { (x: strip_inset, y: 15pt) } else { (x: 14pt, y: 10pt) },
        breakable: false,
      )[
        #if type(item) == dictionary {
          let val = item.at("value", default: "")
          let label = item.at("label", default: "")
          let detail = item.at("detail", default: none)
          std.stack(
            dir: ttb,
            spacing: if strip { 8pt } else { 7pt },
            ..if val != "" {
              (text(fill: item_accent, numeral(val, calc.max(value_sz, floor_sz))),)
            } else { () },
            ..if label != "" {
              (text(size: label_sz, weight: "medium", fill: cfg.ink, _as_content(label)),)
            } else { () },
            ..if detail != none and detail != "" {
              (text(size: detail_sz, fill: cfg.muted, _as_content(detail)),)
            } else { () },
          )
        } else {
          text(size: label_sz, weight: "bold", fill: cfg.ink, _as_content(item))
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
    let headline = [
      #if strip or split {
        block(width: 48pt, height: 3.5pt, radius: 2pt, fill: cfg.accent)
        v(10pt)
      }
      #if tag != none or kicker != none {
        std.stack(
          dir: ltr,
          spacing: 10pt,
          ..if tag != none { (badge(tag),) } else { () },
          ..if kicker != none { (align(horizon, text(size: floor_sz, weight: "bold", fill: cfg.accent, tracking: 0.08em, upper(kicker))),) } else { () },
        )
        v(if strip or split { 12pt } else { calc.max(12pt, headline_sz * 0.42) })
      }
      #block(width: 100%, above: 0pt, below: if strip or split { 14pt } else { calc.max(18pt, headline_sz * 0.48) })[
        #set par(leading: 0.62em)
        #text(size: headline_sz, weight: "bold", fill: cfg.ink, title)
      ]
      #if subtitle != none {
        block(width: 100%, above: 0pt, below: 0pt)[
          #set par(leading: 0.75em)
          #text(size: calc.max(defaults.body + if is_landscape { 3.5pt } else { 3pt }, floor_sz), fill: cfg.muted, subtitle)
        ]
      }
      #if byline != none {
        block(above: 9pt, below: 0pt, text(size: byline_sz, fill: cfg.muted, byline))
      }
      #if split and count > 0 {
        block(width: 100%, above: 16pt)[
          #set par(leading: 0.9em)
          #for (i, item) in highlight_items.enumerate() {
            if i > 0 { [#h(4pt) ] }
            box(inset: (bottom: 4pt), render_chip(item))
          }
        ]
      }
    ]
    _slide-scope("section-page", id, footer_meta: (left: left_meta, right_prefix: version_date, show_page_num: page-num), {
      if strip {
        v(0.20fr)
        headline
        v(14pt)
        v(0.62fr)
        layout(avail => {
          let gutter = 16pt
          let column_width = n => (avail.width - gutter * (n - 1)) / n
          let widest = calc.max(..highlight_items.map(item => {
            let val = if type(item) == dictionary { item.at("value", default: "") } else { "" }
            if val == "" { 0pt } else { measure(numeral(val, strip_value_sz)).width }
          }))
          let reflow = count == 4 and widest * 0.8 > column_width(count) - 2 * strip_inset
          let n = if reflow { 2 } else { count }
          let col_w = column_width(n)
          let text_w = col_w - 2 * strip_inset
          let scale = if widest > 0pt { calc.clamp(text_w / widest, 0.8, 1.0) } else { 1.0 }
          let card_at = (i, item, height: auto) => render_highlight_card(i, item, value_sz: strip_value_sz * scale, height: height)
          let cards = ()
          for row in highlight_items.enumerate().chunks(n) {
            let row_h = calc.max(..row.map(((i, item)) => measure(width: col_w, card_at(i, item)).height))
            cards += row.map(((i, item)) => card_at(i, item, height: row_h))
          }
          std.grid(
            columns: (1fr,) * n,
            column-gutter: gutter,
            row-gutter: 12pt,
            ..cards,
          )
        })
        v(0.18fr)
      } else if split {
        v(0.35fr)
        std.grid(
          columns: (56fr, 44fr),
          column-gutter: 32pt,
          align: horizon,
          headline,
          if _is_single_cell_item(aside) {
            aside
          } else {
            block(width: 100%, inset: (left: 18pt, y: 10pt), stroke: (left: 2.5pt + cfg.divider), aside)
          },
        )
        v(0.55fr)
      } else {
        v(0.38fr)
        block(width: 100%, inset: (left: 22pt, y: 8pt), stroke: (left: 4pt + cfg.accent), headline)
        if aside != none {
          v(16pt)
          aside
        }
        if count > 0 {
          v(20pt)
          std.grid(
            columns: if count > 4 { (1fr, 1fr) } else { (1fr,) },
            gutter: 10pt,
            ..highlight_items.enumerate().map(((i, item)) => render_highlight_card(i, item)),
          )
        }
        v(0.62fr)
      }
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
        block(width: 100%, above: 0pt, below: calc.max(10pt, defaults.title * 0.42))[
          #set par(leading: 0.62em)
          #text(size: defaults.title, weight: "bold", fill: cfg.ink, title)
        ]
        if subtitle != none {
          block(width: 100%, above: 0pt, below: calc.max(9pt, defaults.body * 0.65))[
            #set par(leading: 0.62em)
            #text(size: calc.max(cfg.body_font, floor_sz), fill: cfg.muted, subtitle)
          ]
        }
        block(width: 100%, height: 1.5pt, fill: cfg.divider, align(left, block(width: 80pt, height: 2pt, fill: cfg.accent)))
        if cfg.format == "deck-16x9" or cfg.format == "deck-4x3" {
          v(14pt)
          v(0.032fr)
        } else {
          v(12pt)
        }
      }
      body
      if title != none and (cfg.format == "deck-16x9" or cfg.format == "deck-4x3") {
        v(0.038fr)
      }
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

#let _equal_height_grid(col_spec, col_count, gutter, row_gutter, equal_height, items) = {
  let has_special = items.any(_is_grid_special)
  let has_panel_row = not has_special and equal_height != false and type(col_count) == int and col_count >= 2 and items.len() >= 2 and range(calc.ceil(items.len() / col_count)).any(r => {
    let row_items = items.slice(r * col_count, calc.min((r + 1) * col_count, items.len()))
    row_items.filter(_is_single_cell_item).len() >= 2
  })
  if has_panel_row {
    [#_sculta_grid_depth.update(d => d + 1)#context {
      let depth = _sculta_grid_depth.get()
      if depth > 2 {
        std.grid(
          columns: col_spec,
          column-gutter: gutter,
          row-gutter: row_gutter,
          ..items.map(it => _with_grid_row(none, it)),
        )
      } else {
        let grid_loc = here()
        let num_rows = calc.ceil(items.len() / col_count)
        let tagged = ()
        for r in range(num_rows) {
          let start = r * col_count
          let stop = calc.min(start + col_count, items.len())
          let row_items = items.slice(start, stop)
          if row_items.len() >= 2 {
            for (c, it) in row_items.enumerate() {
              if _is_single_cell_item(it) {
                tagged.push(_with_grid_row((grid_loc: grid_loc, row: r, cell: c), it))
              } else {
                tagged.push(_with_grid_row(none, it))
              }
            }
          } else {
            for it in row_items {
              tagged.push(_with_grid_row(none, it))
            }
          }
        }
        [#std.grid(
          columns: col_spec,
          column-gutter: gutter,
          row-gutter: row_gutter,
          ..tagged,
        )#metadata(grid_loc)<sculta-grid-end>]
      }
    }#_sculta_grid_depth.update(d => calc.max(0, d - 1))]
  } else {
    std.grid(
      columns: col_spec,
      column-gutter: gutter,
      row-gutter: row_gutter,
      ..items.map(it => _with_grid_row(none, it)),
    )
  }
}

#let _is_track(v) = v == auto or type(v) in (length, ratio, relative, fraction)

#let _check_height(arg, v) = {
  assert(_is_track(v), message: arg + " must be auto, a relative or absolute length, or a fraction")
}

#let _check_tracks(arg, tracks) = {
  assert(type(tracks) == array and tracks.len() > 0, message: arg + " must be a nonempty array of column widths")
  for w in tracks {
    assert(_is_track(w), message: arg + " contains an invalid column width")
  }
}

#let _check_columns(arg, columns) = {
  if type(columns) == int {
    assert(columns > 0, message: arg + " must be positive")
  } else {
    _check_tracks(arg, if type(columns) == array { columns } else { (columns,) })
  }
}

#let _check_equal_height(name, v) = {
  assert(v == auto or type(v) == bool, message: name + " equal-height must be auto, true, or false")
}

#let cols(gutter: 18pt, widths: auto, equal-height: auto, id: none, ..children) = {
  _check_equal_height("cols", equal-height)
  if widths != auto { _check_tracks("cols widths", widths) }
  _tag(id, "cols")
  let items = children.pos()
  let col_spec = if widths == auto {
    items.map(_ => 1fr)
  } else {
    // Convert ratio percentages (e.g. (55%, 45%)) to fractional units so column-gutter
    // never pushes the row past the right safe margin.
    widths.map(w => if type(w) == ratio { (w / 1%) * 1fr } else { w })
  }
  _equal_height_grid(col_spec, col_spec.len(), gutter, 0pt, equal-height, items)
}

#let grid(columns: 2, gutter: 14pt, row-gutter: 14pt, equal-height: auto, id: none, ..children) = {
  _check_equal_height("grid", equal-height)
  _check_columns("grid columns", columns)
  _tag(id, "grid")
  let items = children.pos()
  let col_count = if type(columns) == int {
    columns
  } else if type(columns) == array {
    columns.len()
  } else {
    0
  }
  _equal_height_grid(columns, col_count, gutter, row-gutter, equal-height, items)
}

#let stack(gap: 12pt, dir: ttb, id: none, ..children) = {
  _tag(id, "stack")
  std.stack(dir: dir, spacing: gap, ..children.pos().map(it => _with_grid_row(none, it)))
}

#let card(title: none, num: none, density: "normal", height: auto, accent: none, variant: "panel", breakable: auto, id: none, body) = [#metadata("sculta-panel")<sculta-panel>#context {
    _check_text("card num", num)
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
    let is_rule = variant == "rule"
    let hero_text = is_hero or (is_rule and _sculta_hero_stack.get().last())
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
      0.5pt + cfg.border
    }
    let ac = if accent == none {
      none
    } else if hero_text {
      cfg.hero_accent
    } else {
      _tone_pair(cfg, accent).fg
    }
    let title_step = if is_brief { 1.5pt } else if cfg.format == "poster-a1" { 6pt } else { 2pt }
    let title_sz = calc.max(defaults.body + title_step, cfg.min_font * 1.15)
    let num_col = if hero_text { cfg.hero_accent } else if ac != none { ac } else { cfg.accent }
    let title_col = if hero_text { cfg.hero_ink } else { cfg.ink }
    let row_info = _sculta_grid_row.get().last()
    let inner_content = [
      #if num != none or title != none {
        if num != none {
          text(size: title_sz, weight: "bold", fill: num_col, _tufte_num(num))
        }
        if title != none {
          if num != none { h(8pt) }
          text(size: title_sz, weight: "bold", fill: title_col, title)
        }
        v(5pt)
      }
      #_with_grid_row(none, {
        if hero_text {
          _hero_scope(cfg, body)
        } else {
          _normal_scope(cfg, body)
        }
      })
    ]
    let can_break = h => h == auto and (breakable == auto or breakable)
    let render_panel = (h, tagged) => if is_rule {
      block(
        width: 100%,
        height: h,
        breakable: can_break(h),
        stroke: (top: if ac != none { 1.5pt + ac } else { 1pt + if hero_text { cfg.hero_border } else { cfg.border } }),
        inset: (top: pad, bottom: 4pt, x: 0pt),
      )[
        #if tagged { _container_tag(id, "card") }
        #inner_content
      ]
    } else {
      let panel = inset => _accent_panel(
        id,
        "card",
        fill: fill_col,
        border: outer_border,
        accent: ac,
        edge: if is_flat { "left" } else { "top" },
        strip: if is_flat { 3pt } else { 2.5pt },
        height: h,
        inset: inset,
        breakable: can_break(h),
        tagged: tagged,
        inner_content,
      )
      // Leave room for type in narrow nested poster columns.
      if cfg.format == "poster-a1" {
        layout(avail => panel((x: calc.min(pad, avail.width * 0.08), y: pad)))
      } else {
        panel(pad)
      }
    }
    _resolve_grid_panel(cfg, height, row_info, render_panel)
  }]

#let _check_number(arg, v) = {
  // Preserve numeric strings accepted by float(), but reject booleans and non-finite values.
  let numeric = type(v) in (int, float, decimal, ratio) or (
    type(v) == str and v.match(regex("^[+−-]?(?:[0-9]+(?:\\.[0-9]*)?|\\.[0-9]+)(?:[eE][+−-]?[0-9]+)?$")) != none
  )
  assert(numeric and calc.abs(float(v)) < float.inf, message: arg + " must be a finite number")
}

#let _check_scalar(arg, v) = {
  assert(type(v) in (str, symbol, int, float, decimal), message: arg + " must be a string, symbol, or number")
}

#let _check_items(arg, items, required: (), optional: ()) = {
  assert(type(items) == array, message: arg + " must be an array of dictionaries")
  for (i, it) in items.enumerate() {
    let path = arg + "[" + str(i) + "]"
    assert(type(it) == dictionary, message: path + " must be a dictionary")
    if "label" in it { _check_text(path + ".label", it.label) }
    for key in required + optional {
      if key in required or key in it {
        _check_number(path + "." + key, it.at(key, default: none))
      }
    }
    for key in ("display", "left-display", "right-display") {
      if key in it {
        _check_scalar(path + "." + key, it.at(key))
      }
    }
  }
}

#let _check_chart(name, title, unit) = {
  _check_text(name + " title", title)
  _check_text(name + " unit", unit)
}

#let _check_bars(arg, items, independent: false) = {
  _check_items(arg, items, optional: ("value", "pct"))
  for (i, it) in items.enumerate() {
    let path = "SCALE_INTEGRITY: " + arg + "[" + str(i) + "]"
    assert("value" in it or "pct" in it or "display" in it, message: path + " needs a value, pct, or display")
    if "value" in it and float(it.value) < 0 {
      panic(path + ".value must be nonnegative, got " + repr(it.value))
    }
    if "pct" in it and (float(it.pct) < 0 or float(it.pct) > 1) {
      panic(path + ".pct must be in 0.0..=1.0, got " + repr(it.pct))
    }
    if independent and "pct" in it and "value" not in it {
      panic(path + ".value is required to scale a percentage independently")
    }
  }
}

#let _tufte_fmt_num(v) = {
  let f = float(v)
  let r = calc.round(f, digits: 2)
  if calc.abs(f) >= 1e-9 and r == 0 {
    str(calc.round(f, digits: 2 - calc.floor(calc.log(calc.abs(f)))))
  } else if calc.abs(r) < 9e18 and r == calc.floor(r) {
    str(int(r))
  } else {
    str(r)
  }
}

#let _tufte_bar_label(v) = {
  if type(v) == int { return str(v) }
  let f = float(v)
  if calc.abs(f) < 1e-9 { return "0" }
  let digits = calc.clamp(14 - calc.floor(calc.log(calc.abs(f))), 0, 10)
  let r = calc.round(f, digits: digits)
  let s = if calc.abs(r) < 9e18 and r == calc.floor(r) { str(int(r)) } else { str(r) }
  if s.split(".").at(1, default: "").len() <= 6 { s } else { _tufte_fmt_num(v) }
}

#let _tufte_unit_suffix(unit) = {
  if unit == none or unit == "" { "" } else if unit == "%" { "%" } else { " " + unit }
}

#let _tufte_ref(name, reference) = {
  if reference == none {
    none
  } else if type(reference) == dictionary {
    _check_number(name + " reference.value", reference.at("value", default: none))
    if "label" in reference {
      _check_scalar(name + " reference.label", reference.label)
    }
    (
      value: float(reference.at("value")),
      label: str(reference.at("label", default: _tufte_fmt_num(reference.at("value")))),
    )
  } else {
    _check_number(name + " reference", reference)
    (
      value: float(reference),
      label: _tufte_fmt_num(reference),
    )
  }
}

#let _tufte_provenance(name, n: none, denominator: none, source: none) = {
  let parts = ()
  if n != none {
    _check_scalar(name + " n", n)
    parts.push("n = " + str(n))
  }
  if denominator != none {
    _check_scalar(name + " denominator", denominator)
    parts.push("denom: " + str(denominator))
  }
  if source != none {
    _check_scalar(name + " source", source)
    parts.push("Source: " + str(source))
  }
  if parts.len() > 0 { parts.join(" · ") } else { none }
}

#let _tufte_panel_wrap(cfg, is_tufte, panel_inset, id, role, height: auto, tagged: true, body) = {
  if is_tufte {
    block(
      width: 100%,
      height: height,
      inset: if cfg.format in ("deck-16x9", "deck-4x3") { (top: 6pt, bottom: 4pt) } else { (top: 8pt, bottom: 6pt) },
      stroke: (top: 1pt + cfg.border),
    )[
      #if tagged { _container_tag(id, role) }
      #body
    ]
  } else {
    block(
      width: 100%,
      height: height,
      breakable: height == auto,
      inset: panel_inset,
      radius: 6pt,
      fill: cfg.surface,
      stroke: 0.75pt + cfg.border,
    )[
      #if tagged { _container_tag(id, role) }
      #body
    ]
  }
}

#let _tufte_check_bar_frac(name, it, denom) = {
  let has_val = "value" in it
  let has_pct = "pct" in it
  let val = float(it.at("value", default: 0))
  if has_val and has_pct {
    let expected = val / denom
    let given = float(it.pct)
    if calc.abs(given - expected) > 0.02 {
      panic("SCALE_INTEGRITY: " + name + " item " + repr(it.at("label", default: "")) + " pct disagrees with value/max")
    }
    calc.max(0.0, calc.min(1.0, expected))
  } else if has_pct {
    calc.max(0.0, calc.min(1.0, float(it.pct)))
  } else {
    calc.max(0.0, calc.min(1.0, val / denom))
  }
}

#let _chart_text_sizes(cfg, defaults, is_deck) = {
  let floor_sz = calc.max(cfg.min_font, defaults.floor)
  if is_deck {
    (calc.max(11.5pt, floor_sz), calc.max(defaults.body - 0.5pt, 13.5pt, floor_sz))
  } else if cfg.format == "poster-a1" {
    (floor_sz, calc.max(defaults.body - 2pt, floor_sz))
  } else {
    (floor_sz, floor_sz)
  }
}

#let _tufte_extent_rail(cfg, min_lbl, max_lbl, label_sz) = {
  layout(avail => {
    let left_t = _tufte_num(min_lbl)
    let right_t = _tufte_num(max_lbl)
    let min_w = measure(text(size: label_sz, left_t)).width
    let max_w = measure(text(size: label_sz, right_t)).width
    std.stack(
      dir: ttb,
      spacing: 2.5pt,
      line(length: 100%, stroke: 0.5pt + cfg.divider),
      if avail.width >= min_w + max_w + 8pt {
        std.grid(
          columns: (auto, 1fr, auto),
          text(size: label_sz, fill: cfg.muted, left_t),
          [],
          text(size: label_sz, fill: cfg.muted, right_t),
        )
      } else {
        align(right, text(size: label_sz, fill: cfg.muted, _tufte_num(min_lbl + "–" + max_lbl)))
      },
    )
  })
}

#let metric(
  value,
  label: "",
  delta: none,
  context-note: none,
  denominator: none,
  source: none,
  sparkline: none,
  tone: "accent",
  variant: "panel",
  height: auto,
  id: none,
) = [#metadata("sculta-panel")<sculta-panel>#context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    _check_height("metric height", height)
    _check_text("metric value", value)
    _check_text("metric label", label)
    if delta != none { _check_text("metric delta", delta) }
    if context-note != none { _check_text("metric context-note", context-note) }
    if sparkline != none { _check_text("metric sparkline", sparkline) }
    let is_hero = variant == "hero"
    let is_tufte = variant == "tufte"
    let pair = _tone_pair(cfg, tone)
    let top_col = if is_hero { cfg.hero_accent } else if is_tufte and tone == "accent" { cfg.border } else { pair.fg }
    let border_col = if is_hero { cfg.hero_border } else { cfg.border }
    let fill_col = if is_hero { cfg.hero_bg } else { cfg.surface }
    let val_col = if is_hero { cfg.hero_ink } else { pair.fg }
    let lbl_col = if is_hero { cfg.hero_muted } else { cfg.muted }
    let delta_tone = if is_hero { "hero" } else { tone }
    let floor_sz = calc.max(defaults.floor, cfg.min_font)
    let is_deck = cfg.format in ("deck-16x9", "deck-4x3")
    let label_sz = calc.max(if is_deck { defaults.body } else { defaults.body - 0.5pt }, floor_sz)
    let note_sz = if is_deck { calc.max(12pt, floor_sz) } else { floor_sz }
    let prov = _tufte_provenance("metric", denominator: denominator, source: source)
    let spacing = if cfg.format == "poster-a1" { 14pt } else if is_deck { 8pt } else { 6pt }
    let metric_inset = if is_deck { (x: 14pt, y: 14pt) } else { 12pt }
    // Keep short numeric values on one line in narrow deck and poster columns.
    let numeral = size => text(size: size, weight: "bold", fill: val_col, _tufte_num(value))
    let value_node = if type(value) == str and cfg.format in ("deck-16x9", "deck-4x3", "poster-a1") {
      layout(avail => {
        let natural = numeral(defaults.metric)
        let width = measure(natural).width
        if width > avail.width {
          let scale = calc.max(0.8, avail.width / width)
          numeral(calc.max(defaults.metric * scale, floor_sz))
        } else { natural }
      })
    } else { numeral(defaults.metric) }
    let inner = std.stack(
      dir: ttb,
      spacing: spacing,
      value_node,
      ..if label != "" { (text(size: label_sz, weight: if is_hero { "medium" } else { "regular" }, fill: lbl_col, label),) } else { () },
      ..if sparkline != none { (sparkline,) } else { () },
      ..if delta != none { (badge(_tufte_num(delta), tone: delta_tone),) } else { () },
      ..if context-note != none { (text(size: note_sz, fill: lbl_col, _tufte_num(context-note)),) } else { () },
      ..if prov != none { (text(size: note_sz, fill: lbl_col, _tufte_num(prov)),) } else { () },
    )
    let row_info = _sculta_grid_row.get().last()
    let render_panel = (h, tagged, extra_h) => if is_tufte {
      block(
        width: 100%,
        height: h,
        breakable: false,
        inset: (top: 8pt, bottom: 6pt, x: 0pt),
        stroke: (top: 1.5pt + top_col),
      )[
        #if tagged { _container_tag(id, "metric") }
        #inner
      ]
    } else {
      let panel_body = if extra_h >= 36pt {
        pad(top: extra_h / 2, inner)
      } else {
        inner
      }
      _accent_panel(
        id,
        "metric",
        fill: fill_col,
        border: 0.75pt + border_col,
        accent: top_col,
        edge: "top",
        strip: 3pt,
        height: h,
        inset: metric_inset,
        breakable: false,
        tagged: tagged,
        panel_body,
      )
    }
    _resolve_grid_panel(cfg, height, row_info, render_panel, with_extra: true)
  }]

#let callout(tone: "info", title: none, variant: "panel", height: auto, id: none, body) = [#metadata("sculta-panel")<sculta-panel>#context {
    let cfg = _sculta_state.get()
    let is_hero = variant == "hero"
    let pair = _tone_pair(cfg, tone)
    let accent_col = if is_hero { cfg.hero_accent } else { pair.fg }
    let fill_col = if is_hero { cfg.hero_bg } else { pair.bg }
    let border_col = if is_hero { cfg.hero_border } else { cfg.border }
    let title_col = if is_hero { cfg.hero_accent } else { pair.fg }
    let row_info = _sculta_grid_row.get().last()
    let inner = [
      #if title != none {
        text(weight: "bold", fill: title_col, title)
        v(4pt)
      }
      #_with_grid_row(none, {
        if is_hero {
          _hero_scope(cfg, body)
        } else {
          _normal_scope(cfg, body)
        }
      })
    ]
    let render_panel = (h, tagged) => _accent_panel(
      id,
      "callout",
      fill: fill_col,
      border: 0.5pt + border_col,
      accent: accent_col,
      edge: "left",
      strip: 3.5pt,
      height: h,
      inset: 12pt,
      breakable: h == auto,
      tagged: tagged,
      inner,
    )
    _resolve_grid_panel(cfg, height, row_info, render_panel)
  }]

#let bar-chart(
  items: (),
  title: none,
  unit: "",
  max-val: auto,
  reference: none,
  source: none,
  n: none,
  denominator: none,
  variant: "panel",
  min-sliver: false,
  height: auto,
  id: none,
) = {
  _check_chart("bar-chart", title, unit)
  _check_height("bar-chart height", height)
  _check_bars("bar-chart items", items)
  if max-val != auto { _check_number("bar-chart max-val", max-val) }
  assert(type(min-sliver) == bool, message: "bar-chart min-sliver must be true or false")
  let _render_bar_chart = () => context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let is_deck = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    let is_tufte = variant == "tufte"
    let (label_sz, row_text_sz) = _chart_text_sizes(cfg, defaults, is_deck)
    let ref_obj = _tufte_ref("bar-chart", reference)
    // Display-only rows have no magnitude and do not determine the scale.
    let data = items.filter(it => "value" in it or "pct" in it)
    let all_pct_only = data.len() > 0 and data.all(it => "pct" in it and "value" not in it)
    let any_pct_only = data.any(it => "pct" in it and "value" not in it)
    if any_pct_only and not all_pct_only {
      panic("SCALE_INTEGRITY: bar-chart cannot mix pct-only and value items on one scale")
    }
    if all_pct_only {
      if max-val != auto and float(max-val) != 1.0 and float(max-val) != 100.0 {
        panic("SCALE_INTEGRITY: bar-chart with pct-only items cannot use arbitrary max-val; supply numeric 'value' fields")
      }
      if ref_obj != none and (ref_obj.value < 0.0 or ref_obj.value > 1.0) {
        panic("SCALE_INTEGRITY: bar-chart with pct-only items requires reference in 0.0..=1.0 (or supply numeric 'value' fields)")
      }
    }
    let raw_vals = data.map(it => float(it.at("value", default: 0)))
    let max_raw = if raw_vals.len() > 0 { calc.max(..raw_vals) } else { 0.0 }
    let all_pct_range = not all_pct_only and raw_vals.len() > 0 and raw_vals.all(v => v >= 0.0 and v <= 100.0) and max_raw >= 10.0
    let display_matches_pct = it => {
      if "display" not in it { return false }
      let m = str(it.display).trim().match(regex("^(\\d+(?:\\.\\d+)?)\\s*%"))
      if m == none { return false }
      calc.abs(float(m.captures.first()) - float(it.at("value", default: 0))) <= 0.5
    }
    let unit_pct_ok = unit == "%" and data.all(it => "display" not in it or display_matches_pct(it))
    let all_pct_display = data.len() > 0 and data.all(display_matches_pct)
    let is_pct_chart = all_pct_range and (unit_pct_ok or all_pct_display)
    let base_max = if all_pct_only {
      1.0
    } else if max-val != auto {
      float(max-val)
    } else if is_pct_chart {
      100.0
    } else if data.len() > 0 {
      max_raw
    } else {
      1.0
    }
    let computed_max = if not all_pct_only and max-val == auto and ref_obj != none and ref_obj.value > base_max {
      ref_obj.value
    } else {
      base_max
    }
    let denom = if computed_max > 0 { computed_max } else { 1.0 }
    let ref_frac = if ref_obj != none {
      if all_pct_only {
        ref_obj.value
      } else {
        let rf = ref_obj.value / denom
        if rf >= 0.0 and rf <= 1.0 { rf } else { none }
      }
    } else {
      none
    }
    let rail_max_label = if all_pct_only {
      "100%"
    } else {
      _tufte_fmt_num(denom) + _tufte_unit_suffix(unit)
    }
    let fracs = items.map(it => _tufte_check_bar_frac("bar-chart", it, denom))
    let has_sliver = min-sliver and fracs.any(f => f > 0.0 and f < 0.015)
    let unit_suffix = _tufte_unit_suffix(unit)
    let prov = _tufte_provenance("bar-chart", n: n, denominator: denominator, source: source)
    let bar_h = if cfg.format == "poster-a1" { 20pt } else if is_deck { 15pt } else { 10pt }
    let row_gap = if is_deck { 10pt } else { 8pt }
    let panel_inset = if is_deck { 14pt } else { 12pt }
    let show_rail = is_tufte or ref_obj != none or unit_suffix != "" or has_sliver or prov != none
    let row_info = _sculta_grid_row.get().last()
    let chart_inner = [
      #if title != none {
        text(size: calc.max(defaults.body + 1pt, label_sz), weight: "bold", fill: cfg.ink, title)
        v(8pt)
      }
      #if items.len() > 0 {
        let disps = items.map(it => if "display" in it {
          str(it.display)
        } else if "value" not in it and "pct" in it {
          _tufte_fmt_num(float(it.pct) * 100.0) + "%"
        } else {
          _tufte_bar_label(it.value) + unit
        })
        let cells = ()
        if ref_obj != none and ref_frac != none {
          cells.push([])
          cells.push(layout(cell => {
            let w = if cell.width == float.inf * 1pt { 120pt } else { cell.width }
            let lbl_node = text(size: label_sz, fill: cfg.muted, _tufte_num(ref_obj.label))
            let lw = measure(lbl_node).width
            let rx = calc.max(0pt, calc.min(calc.max(0pt, w - lw), ref_frac * w - lw / 2))
            box(width: w, height: label_sz * 1.15)[
              #place(top + left, dx: rx, lbl_node)
            ]
          }))
          cells.push([])
        }
        for (i, it) in items.enumerate() {
          let lbl = it.at("label", default: "")
          let frac = fracs.at(i)
          let disp = disps.at(i)
          let tone = it.at("tone", default: "accent")
          let bar_col = _tone_pair(cfg, tone).fg
          let bar_node = if frac > 0.0 {
            let w = if min-sliver and frac < 0.015 { 1.5pt } else { frac * 100% }
            align(left, block(width: w, height: bar_h, radius: if is_tufte { 1.5pt } else { 3pt }, fill: bar_col))
          } else {
            []
          }
          let ref_line_node = if ref_frac != none {
            place(
              top + left,
              dx: ref_frac * 100% - ref_frac * 0.75pt,
              dy: 0pt,
              rect(width: 0.75pt, height: bar_h, fill: cfg.muted),
            )
          } else {
            none
          }
          cells.push(text(size: row_text_sz, fill: cfg.ink, lbl))
          if is_tufte {
            cells.push(block(
              width: 100%,
              height: bar_h,
              fill: none,
              stroke: (left: 0.75pt + cfg.divider),
              clip: false,
            )[
              #bar_node
              #if ref_line_node != none { ref_line_node }
            ])
          } else {
            cells.push(block(width: 100%, height: bar_h, radius: 3pt, fill: cfg.surface_alt, clip: true)[
              #bar_node
              #if ref_line_node != none { ref_line_node }
            ])
          }
          cells.push(text(size: row_text_sz, weight: "bold", fill: cfg.ink, _tufte_num(disp)))
        }
        if show_rail {
          cells.push([])
          cells.push(_tufte_extent_rail(cfg, "0", rail_max_label, label_sz))
          cells.push([])
        }
        layout(avail => {
          let val_col = if avail.width != float.inf * 1pt and avail.width > 60pt {
            let cap_w = avail.width * 0.28
            let max_disp_w = calc.max(..disps.map(d => measure(text(size: row_text_sz, weight: "bold", _tufte_num(d))).width))
            if max_disp_w > cap_w and disps.all(d => type(d) == str) {
              let word_widths = disps
                .map(d => d.split(regex("[ \\t\\n\\r]+")).filter(w => w != ""))
                .flatten()
                .map(w => measure(text(size: row_text_sz, weight: "bold", _tufte_num(w))).width)
              let max_word_w = if word_widths.len() > 0 { calc.max(..word_widths) } else { 0pt }
              if max_word_w <= cap_w {
                cap_w
              } else if max_word_w + 1pt < max_disp_w and max_word_w + 1pt <= avail.width * 0.45 {
                max_word_w + 1pt
              } else {
                auto
              }
            } else {
              auto
            }
          } else {
            auto
          }
          std.grid(
            columns: (32%, 1fr, val_col),
            column-gutter: 10pt,
            row-gutter: row_gap,
            align: (left + horizon, horizon, right + horizon),
            ..cells,
          )
        })
      }
      #if has_sliver {
        v(5pt)
        text(size: label_sz, style: "italic", fill: cfg.muted)[Bars < 1.5% drawn at minimum visible width.]
      }
      #if prov != none {
        v(4pt)
        text(size: label_sz, fill: cfg.muted, _tufte_num(prov))
      }
    ]
    let render_panel = (h, tagged) => _tufte_panel_wrap(cfg, is_tufte, panel_inset, id, "bar-chart", height: h, tagged: tagged, chart_inner)
    if is_tufte {
      render_panel(height, true)
    } else {
      _resolve_grid_panel(cfg, height, row_info, render_panel)
    }
  }
  if variant != "tufte" {
    [#metadata("sculta-panel")<sculta-panel>#_render_bar_chart()]
  } else {
    _render_bar_chart()
  }
}

#let sparkline(
  values,
  width: 64pt,
  height: 14pt,
  tone: "accent",
  show-endpoints: true,
  show-band: none,
  label-last: none,
  id: none,
) = {
  assert(type(values) == array, message: "sparkline values must be an array of numbers")
  for (i, v) in values.enumerate() { _check_number("sparkline values[" + str(i) + "]", v) }
  assert(type(show-endpoints) == bool, message: "sparkline show-endpoints must be true or false")
  if show-band != none {
    assert(type(show-band) == array and show-band.len() == 2, message: "sparkline show-band must contain two numbers")
    for v in show-band { _check_number("sparkline show-band", v) }
  }
  _check_text("sparkline label-last", label-last)
  context {
    let absolute = (arg, v) => {
      let resolved = if type(v) == length { v.to-absolute() } else { none }
      assert(resolved != none and resolved > 0pt, message: "sparkline " + arg + " must be a positive length")
      resolved
    }
    let width = absolute("width", width)
    let height = absolute("height", height)
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let col = _tone_pair(cfg, tone).fg
    let floor_sz = calc.max(cfg.min_font, defaults.floor)
    let lbl_sz = calc.max(text.size * 0.9, floor_sz)
    let vals = values.map(v => float(v))
    let has_band = show-band != none
    let mark_points = show-endpoints or vals.len() == 1
    let plot = box(width: width, height: height, baseline: 20%)[
      #_tag(id, "sparkline")
      #if vals.len() == 0 {
        place(top + left, dy: height / 2 - 0.35pt, rect(width: width, height: 0.7pt, fill: cfg.divider))
      } else {
        let all_y = vals
        if has_band {
          all_y = all_y + (float(show-band.at(0)), float(show-band.at(1)))
        }
        let y_min = calc.min(..all_y)
        let y_max = calc.max(..all_y)
        let span = y_max - y_min
        let y_frac = v => if span > 0.0 { (float(v) - y_min) / span } else { 0.5 }
        let pad_x = if mark_points { 2.5pt } else { 0.5pt }
        let pad_y = if mark_points { 2.5pt } else { 1pt }
        let iw = calc.max(1pt, width - 2 * pad_x)
        let ih = calc.max(1pt, height - 2 * pad_y)
        let pt_y = v => pad_y + (1.0 - y_frac(v)) * ih
        let pt_x = i => if vals.len() <= 1 { pad_x + iw / 2 } else { pad_x + (i / (vals.len() - 1)) * iw }
        if has_band {
          let b_top = pt_y(calc.max(float(show-band.at(0)), float(show-band.at(1))))
          let b_bot = pt_y(calc.min(float(show-band.at(0)), float(show-band.at(1))))
          place(
            top + left,
            dx: 0pt,
            dy: b_top,
            rect(width: width, height: calc.max(1pt, b_bot - b_top), fill: cfg.surface_alt),
          )
        }
        if vals.len() >= 2 {
          let xs = range(vals.len()).map(i => pt_x(i))
          let ys = vals.map(v => pt_y(v))
          let min_x = calc.min(..xs)
          let min_y = calc.min(..ys)
          let cmds = (curve.move((xs.at(0) - min_x, ys.at(0) - min_y)),)
          for i in range(1, vals.len()) {
            cmds.push(curve.line((xs.at(i) - min_x, ys.at(i) - min_y)))
          }
          place(
            top + left,
            dx: min_x,
            dy: min_y,
            curve(stroke: (paint: col, thickness: 1.1pt, cap: "round", join: "round"), ..cmds),
          )
        }
        if mark_points {
          let r_start = if vals.len() == 1 { 1.8pt } else { 1.3pt }
          place(
            top + left,
            dx: pt_x(0) - r_start,
            dy: pt_y(vals.at(0)) - r_start,
            circle(radius: r_start, fill: col),
          )
          if vals.len() >= 2 {
            let last_i = vals.len() - 1
            let r_end = 1.8pt
            place(
              top + left,
              dx: pt_x(last_i) - r_end,
              dy: pt_y(vals.at(last_i)) - r_end,
              circle(radius: r_end, fill: col),
            )
          }
        }
      }
    ]
    if label-last != none {
      box(baseline: 0%)[#plot#h(4pt)#text(size: lbl_sz, weight: "medium", fill: col, _tufte_num(label-last))]
    } else {
      plot
    }
  }
}

#let dot-interval(
  items: (),
  title: none,
  unit: "",
  min-val: auto,
  max-val: auto,
  zero-base: false,
  reference: none,
  source: none,
  n: none,
  variant: "tufte",
  id: none,
) = {
  _check_chart("dot-interval", title, unit)
  _check_items("dot-interval items", items, required: ("value",), optional: ("lo", "hi"))
  if min-val != auto { _check_number("dot-interval min-val", min-val) }
  if max-val != auto { _check_number("dot-interval max-val", max-val) }
  assert(type(zero-base) == bool, message: "dot-interval zero-base must be true or false")
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let is_deck = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    let is_tufte = variant == "tufte"
    let (label_sz, row_text_sz) = _chart_text_sizes(cfg, defaults, is_deck)
    let ref_obj = _tufte_ref("dot-interval", reference)
    let unit_suffix = _tufte_unit_suffix(unit)
    let prov = _tufte_provenance("dot-interval", n: n, source: source)
    let track_h = if cfg.format == "poster-a1" { 18pt } else if is_deck { 14pt } else { 12pt }
    let dot_r = if cfg.format == "poster-a1" { 4pt } else { 3pt }
    let row_gap = if is_deck { 9pt } else { 7pt }
    let panel_inset = if is_deck { 14pt } else { 12pt }
    let all_lo = items.map(it => {
      let v = float(it.at("value", default: 0))
      let lo = float(it.at("lo", default: v))
      let hi = float(it.at("hi", default: v))
      calc.min(v, lo, hi)
    })
    let all_hi = items.map(it => {
      let v = float(it.at("value", default: 0))
      let lo = float(it.at("lo", default: v))
      let hi = float(it.at("hi", default: v))
      calc.max(v, lo, hi)
    })
    if ref_obj != none {
      all_lo.push(ref_obj.value)
      all_hi.push(ref_obj.value)
    }
    let domain_min = if min-val != auto {
      float(min-val)
    } else if all_lo.len() == 0 {
      0.0
    } else if zero-base {
      calc.min(0.0, ..all_lo)
    } else {
      calc.min(..all_lo)
    }
    let raw_max = if max-val != auto {
      float(max-val)
    } else if all_hi.len() == 0 {
      1.0
    } else if zero-base {
      calc.max(0.0, ..all_hi)
    } else {
      calc.max(..all_hi)
    }
    let domain_max = if raw_max > domain_min { raw_max } else { domain_min + 1.0 }
    let span = domain_max - domain_min
    let pos_frac = v => calc.max(0.0, calc.min(1.0, (float(v) - domain_min) / span))
    let ref_frac = if ref_obj != none {
      let rf = (ref_obj.value - domain_min) / span
      if rf >= 0.0 and rf <= 1.0 { rf } else { none }
    } else {
      none
    }
    _tufte_panel_wrap(cfg, is_tufte, panel_inset, id, "dot-interval")[
      #if title != none {
        text(size: calc.max(defaults.body + 1pt, label_sz), weight: "bold", fill: cfg.ink, title)
        v(8pt)
      }
      #if items.len() > 0 {
        let disps = items.map(it => if "display" in it {
          str(it.display)
        } else {
          _tufte_fmt_num(it.at("value", default: 0)) + unit_suffix
        })
        let cells = ()
        if ref_obj != none and ref_frac != none {
          cells.push([])
          cells.push(layout(cell => {
            let w = if cell.width == float.inf * 1pt { 120pt } else { cell.width }
            let lbl_node = text(size: label_sz, fill: cfg.muted, _tufte_num(ref_obj.label))
            let lw = measure(lbl_node).width
            let pad_x = dot_r
            let iw = calc.max(1pt, w - 2 * pad_x)
            let rx = calc.max(0pt, calc.min(calc.max(0pt, w - lw), pad_x + ref_frac * iw - lw / 2))
            box(width: w, height: label_sz * 1.15)[
              #place(top + left, dx: rx, lbl_node)
            ]
          }))
          cells.push([])
        }
        for (i, it) in items.enumerate() {
          let lbl = it.at("label", default: "")
          let val = float(it.at("value", default: 0))
          let lo = float(it.at("lo", default: val))
          let hi = float(it.at("hi", default: val))
          let col = _tone_pair(cfg, it.at("tone", default: "accent")).fg
          let disp = disps.at(i)
          cells.push(text(size: row_text_sz, fill: cfg.ink, lbl))
          cells.push(layout(cell => {
            let w = if cell.width == float.inf * 1pt { 120pt } else { cell.width }
            let pad_x = dot_r
            let iw = calc.max(1pt, w - 2 * pad_x)
            let x_val = pad_x + pos_frac(val) * iw
            let lo_v = calc.min(lo, hi)
            let hi_v = calc.max(lo, hi)
            let x_lo = pad_x + pos_frac(lo_v) * iw
            let x_hi = pad_x + pos_frac(hi_v) * iw
            let cy = track_h / 2
            box(width: w, height: track_h)[
              #place(top + left, dx: pad_x, dy: cy - 0.25pt, rect(width: iw, height: 0.5pt, fill: cfg.divider))
              #if ref_frac != none {
                place(top + left, dx: pad_x + ref_frac * iw - 0.375pt, dy: 0pt, rect(width: 0.75pt, height: track_h, fill: cfg.muted))
              }
              #if hi_v > lo_v {
                place(top + left, dx: x_lo, dy: cy - 0.75pt, rect(width: calc.max(1pt, x_hi - x_lo), height: 1.5pt, fill: col))
                place(top + left, dx: x_lo - 0.5pt, dy: cy - dot_r, rect(width: 1pt, height: dot_r * 2, fill: col))
                place(top + left, dx: x_hi - 0.5pt, dy: cy - dot_r, rect(width: 1pt, height: dot_r * 2, fill: col))
              }
              #place(top + left, dx: x_val - dot_r, dy: cy - dot_r, circle(radius: dot_r, fill: col))
            ]
          }))
          cells.push(text(size: row_text_sz, weight: "bold", fill: cfg.ink, _tufte_num(disp)))
        }
        cells.push([])
        cells.push(_tufte_extent_rail(
          cfg,
          _tufte_fmt_num(domain_min) + unit_suffix,
          _tufte_fmt_num(domain_max) + unit_suffix,
          label_sz,
        ))
        cells.push([])
        std.grid(
          columns: (32%, 1fr, auto),
          column-gutter: 10pt,
          row-gutter: row_gap,
          align: (left + horizon, horizon, right + horizon),
          ..cells,
        )
      }
      #if prov != none {
        v(5pt)
        text(size: label_sz, fill: cfg.muted, _tufte_num(prov))
      }
    ]
  }
}

#let _slope_nudge(entries, base_pad_top, gap) = {
  let sorted = entries.sorted(key: e => (e.y_raw, e.idx))
  let out = (:)
  let prev_bot = none
  let max_bot = 0pt
  for e in sorted {
    let desired = e.y_raw - e.h / 2
    let y_top = if prev_bot == none {
      calc.max(0pt, desired)
    } else {
      calc.max(desired, prev_bot + gap)
    }
    let bot = y_top + e.h
    out.insert(str(e.idx), y_top)
    prev_bot = bot
    if bot > max_bot {
      max_bot = bot
    }
  }
  (positions: out, max_bot: calc.max(base_pad_top, max_bot))
}

#let slopegraph(
  items: (),
  left-label: "",
  right-label: "",
  title: none,
  unit: "",
  source: none,
  n: none,
  variant: "tufte",
  id: none,
) = {
  _check_chart("slopegraph", title, unit)
  _check_items("slopegraph items", items, required: ("left", "right"))
  _check_text("slopegraph left-label", left-label)
  _check_text("slopegraph right-label", right-label)
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let is_deck = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    let is_tufte = variant == "tufte"
    let (label_sz, row_text_sz) = _chart_text_sizes(cfg, defaults, is_deck)
    let unit_suffix = _tufte_unit_suffix(unit)
    let prov = _tufte_provenance("slopegraph", n: n, source: source)
    let panel_inset = if is_deck { 14pt } else { 12pt }
    _tufte_panel_wrap(cfg, is_tufte, panel_inset, id, "slopegraph")[
      #if title != none {
        text(size: calc.max(defaults.body + 1pt, label_sz), weight: "bold", fill: cfg.ink, title)
        v(if is_deck { 6pt } else { 8pt })
      }
      #if items.len() > 0 {
        let all_vals = ()
        for it in items {
          all_vals.push(float(it.at("left", default: 0)))
          all_vals.push(float(it.at("right", default: 0)))
        }
        let v_min = calc.min(..all_vals)
        let v_max = calc.max(..all_vals)
        let v_span = v_max - v_min
        let min_gap = 4pt
        let dot_r = 2.5pt
        layout(avail => {
          let total_w = if avail.width == float.inf * 1pt { 360pt } else { avail.width }
          let gutter = 8pt
          let side_w = calc.max(40pt, (total_w - 2 * gutter) * 0.34)
          let mid_w = calc.max(36pt, total_w - 2 * side_w - 2 * gutter)
          let left_nodes = ()
          let right_nodes = ()
          let left_hs = ()
          let right_hs = ()
          for it in items {
            let lbl = it.at("label", default: "")
            let l_disp = if "left-display" in it {
              str(it.at("left-display"))
            } else {
              _tufte_fmt_num(it.at("left", default: 0)) + unit_suffix
            }
            let r_disp = if "right-display" in it {
              str(it.at("right-display"))
            } else {
              _tufte_fmt_num(it.at("right", default: 0)) + unit_suffix
            }
            let l_node = text(size: row_text_sz, fill: cfg.ink)[#lbl #h(3pt) #text(weight: "bold", _tufte_num(l_disp))]
            let r_node = text(size: row_text_sz, fill: cfg.ink)[#text(weight: "bold", _tufte_num(r_disp)) #h(3pt) #lbl]
            left_nodes.push(l_node)
            right_nodes.push(r_node)
            left_hs.push(measure(width: side_w, l_node).height)
            right_hs.push(measure(width: side_w, r_node).height)
          }
          let pad_v = row_text_sz * 0.75
          let base_plot_h = calc.max(
            96pt,
            calc.max(
              left_hs.fold(0pt, (a, b) => a + b + min_gap),
              right_hs.fold(0pt, (a, b) => a + b + min_gap),
            ) + pad_v,
          )
          let usable_h = calc.max(24pt, base_plot_h - 2 * pad_v)
          let y_raw_of = v => if v_span > 0.0 {
            pad_v + (1.0 - (float(v) - v_min) / v_span) * usable_h
          } else {
            base_plot_h / 2
          }
          let left_entries = items.enumerate().map(((i, it)) => (
            idx: i,
            y_raw: y_raw_of(it.at("left", default: 0)),
            h: left_hs.at(i),
          ))
          let right_entries = items.enumerate().map(((i, it)) => (
            idx: i,
            y_raw: y_raw_of(it.at("right", default: 0)),
            h: right_hs.at(i),
          ))
          let l_nudged = _slope_nudge(left_entries, pad_v, min_gap)
          let r_nudged = _slope_nudge(right_entries, pad_v, min_gap)
          let plot_h = calc.max(base_plot_h, l_nudged.max_bot + 4pt, r_nudged.max_bot + 4pt)
          let x0 = dot_r + 1pt
          let x1 = mid_w - dot_r - 1pt
          let line_w = calc.max(4pt, x1 - x0)
          std.grid(
            columns: (side_w, mid_w, side_w),
            column-gutter: gutter,
            row-gutter: 6pt,
            align: (right + bottom, center + bottom, left + bottom),
            text(size: row_text_sz, weight: "bold", fill: cfg.muted, left-label),
            [],
            text(size: row_text_sz, weight: "bold", fill: cfg.muted, right-label),
            box(width: side_w, height: plot_h)[
              #for i in range(items.len()) {
                let y_top = l_nudged.positions.at(str(i))
                place(top + right, dy: y_top, left_nodes.at(i))
              }
            ],
            box(width: mid_w, height: plot_h)[
              #place(top + left, dx: x0 - 0.35pt, dy: 0pt, rect(width: 0.7pt, height: plot_h, fill: cfg.divider))
              #place(top + left, dx: x1 - 0.35pt, dy: 0pt, rect(width: 0.7pt, height: plot_h, fill: cfg.divider))
              #for (i, it) in items.enumerate() {
                let col = _tone_pair(cfg, it.at("tone", default: "accent")).fg
                let yl = y_raw_of(it.at("left", default: 0))
                let yr = y_raw_of(it.at("right", default: 0))
                let min_y = calc.min(yl, yr)
                place(
                  top + left,
                  dx: x0,
                  dy: min_y,
                  curve(
                    stroke: (paint: col, thickness: 1.25pt, cap: "round"),
                    curve.move((0pt, yl - min_y)),
                    curve.line((line_w, yr - min_y)),
                  ),
                )
                place(top + left, dx: x0 - dot_r, dy: yl - dot_r, circle(radius: dot_r, fill: col))
                place(top + left, dx: x1 - dot_r, dy: yr - dot_r, circle(radius: dot_r, fill: col))
              }
            ],
            box(width: side_w, height: plot_h)[
              #for i in range(items.len()) {
                let y_top = r_nudged.positions.at(str(i))
                place(top + left, dy: y_top, right_nodes.at(i))
              }
            ],
          )
        })
      }
      #if prov != none {
        v(5pt)
        text(size: label_sz, fill: cfg.muted, _tufte_num(prov))
      }
    ]
  }
}

#let small-multiples(
  panels: (),
  columns: 2,
  title: none,
  unit: "",
  shared-max: auto,
  independent-scale: false,
  gutter: 14pt,
  source: none,
  n: none,
  variant: "tufte",
  id: none,
) = {
  _check_chart("small-multiples", title, unit)
  assert(_is_track(gutter) or (type(gutter) == array and gutter.all(_is_track)), message: "small-multiples gutter must be a grid spacing or array of spacings")
  assert(type(columns) == int and columns > 0, message: "small-multiples columns must be a positive integer")
  assert(type(independent-scale) == bool, message: "small-multiples independent-scale must be true or false")
  if shared-max != auto { _check_number("small-multiples shared-max", shared-max) }
  assert(type(panels) == array, message: "small-multiples panels must be an array of dictionaries")
  for (i, p) in panels.enumerate() {
    let path = "small-multiples panels[" + str(i) + "]"
    assert(type(p) == dictionary, message: path + " must be a dictionary")
    if "title" in p { _check_text(path + ".title", p.title) }
    _check_bars(path + ".items", p.at("items", default: ()), independent: independent-scale)
  }
  context {
    let cfg = _sculta_state.get()
    let defaults = _format_defaults(cfg.format)
    let is_deck = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    let is_tufte = variant == "tufte"
    let (label_sz, row_text_sz) = _chart_text_sizes(cfg, defaults, is_deck)
    let unit_suffix = _tufte_unit_suffix(unit)
    let prov = _tufte_provenance("small-multiples", n: n, source: source)
    let bar_h = if cfg.format == "poster-a1" { 18pt } else if is_deck { 10pt } else { 7.5pt }
    let panel_inset = if is_deck { 14pt } else { 12pt }
    let panel_max = p => p.at("items", default: ()).fold(0.0, (m, it) => calc.max(m, float(it.at("value", default: 0))))
    let shared_max = if independent-scale { none } else if shared-max != auto {
      float(shared-max)
    } else {
      panels.fold(0.0, (m, p) => calc.max(m, panel_max(p)))
    }
    let scale = m => if m > 0 { m } else { 1.0 }
    let render_mini = p => {
      let p_title = p.at("title", default: "")
      let p_items = p.at("items", default: ())
      let denom = scale(if independent-scale { panel_max(p) } else { shared_max })
      let cells = ()
      for it in p_items {
        let lbl = it.at("label", default: "")
        let frac = _tufte_check_bar_frac("small-multiples", it, denom)
        let disp = if "display" in it {
          str(it.display)
        } else {
          _tufte_fmt_num(it.at("value", default: 0)) + unit_suffix
        }
        let col = _tone_pair(cfg, it.at("tone", default: "accent")).fg
        cells.push(text(size: row_text_sz, fill: cfg.ink, lbl))
        cells.push(block(
          width: 100%,
          height: bar_h,
          fill: if is_tufte { none } else { cfg.surface_alt },
          stroke: if is_tufte { (left: 0.75pt + cfg.divider) } else { none },
          radius: if is_tufte { 0pt } else { 2pt },
          clip: true,
        )[
          #if frac > 0.0 {
            align(left, block(width: frac * 100%, height: bar_h, radius: 1.5pt, fill: col))
          }
        ])
        cells.push(text(size: row_text_sz, weight: "bold", fill: cfg.ink, _tufte_num(disp)))
      }
      block(
        width: 100%,
        inset: if is_tufte { (top: 6pt, bottom: 2pt, x: 0pt) } else { 8pt },
        stroke: if is_tufte { (top: 0.75pt + cfg.divider) } else { 0.5pt + cfg.border },
        radius: if is_tufte { 0pt } else { 4pt },
        fill: if is_tufte { none } else { cfg.bg },
      )[
        #if p_title != "" {
          text(size: row_text_sz, weight: "bold", fill: cfg.ink, p_title)
          v(5pt)
        }
        #if independent-scale {
          text(size: if is_deck { label_sz } else { row_text_sz }, fill: cfg.muted, _tufte_num("0 – " + _tufte_fmt_num(denom) + unit_suffix))
          v(5pt)
        }
        #if p_items.len() > 0 {
          std.grid(
            columns: (32%, 1fr, auto),
            column-gutter: 6pt,
            row-gutter: 5pt,
            align: (left + horizon, horizon, right + horizon),
            ..cells,
          )
        }
      ]
    }
    _tufte_panel_wrap(cfg, is_tufte, panel_inset, id, "small-multiples")[
      #if title != none {
        text(size: calc.max(defaults.body + 1pt, label_sz), weight: "bold", fill: cfg.ink, title)
        v(8pt)
      }
      #if panels.len() > 0 {
        std.grid(
          columns: range(columns).map(_ => 1fr),
          column-gutter: gutter,
          row-gutter: gutter,
          ..panels.map(render_mini),
        )
        v(6pt)
        let disclosure = if independent-scale {
          "Independent panel scales (0 – panel max)"
        } else {
          "Shared scale: 0 – " + _tufte_fmt_num(scale(shared_max)) + unit_suffix
        }
        text(size: label_sz, fill: cfg.muted, _tufte_num(if prov != none { disclosure + " · " + prov } else { disclosure }))
      } else if prov != none {
        text(size: label_sz, fill: cfg.muted, _tufte_num(prov))
      }
    ]
  }
}

#let timeline(items: (), variant: "auto", id: none) = {
  assert(variant in ("auto", "track", "cards"), message: "timeline variant must be auto, track, or cards")
  _check_items("timeline items", items)
  for (i, it) in items.enumerate() {
    for key in ("date", "title", "detail", "status") {
      if key in it { _check_text("timeline items[" + str(i) + "]." + key, it.at(key)) }
    }
  }
  context {
    let cfg = _sculta_state.get()
    let in_hero = _sculta_hero_stack.get().last()
    let defaults = _format_defaults(cfg.format)
    let is_landscape = cfg.format in ("deck-16x9", "deck-4x3")
    let label_sz = calc.max(cfg.min_font, defaults.floor, if is_landscape { 11.5pt } else { 0pt })
    let has_status = it => "status" in it and it.status != none and it.status != ""
    let track_gutter = 14pt
    let card_inset = 10pt
    let title_sz = calc.max(defaults.body + if is_landscape { 1pt } else { 0pt }, label_sz)
    let detail_sz = if is_landscape { calc.max(defaults.body - 1pt, 13pt, label_sz) } else { label_sz }
    // Measure words in their rendered styles, including the padding on badges.
    // Keep rich content intact since its break opportunities are unknown.
    let words_fit = (value, width, render) => {
      if value == none or value == "" { return true }
      let words = if type(value) == str { value.split(regex("\\s+")) } else { (value,) }
      words.all(word => measure(render(word)).width <= width)
    }
    let items_fit = (width, track: false) => {
      let date_node = if track { word => text(size: label_sz, weight: "bold", upper(word)) } else { badge }
      items.all(it => {
        (
          words_fit(it.at("date", default: none), width, date_node) and
          words_fit(it.at("title", default: none), width, word => text(size: title_sz, weight: "bold", word)) and
          words_fit(it.at("status", default: none), width, badge)
        )
      })
    }
    let render_track = col_w => {
      let n = items.len()
      let dot_r = 5.5pt
      let rail = if in_hero { cfg.hero_border } else { cfg.divider }
      let ring = if in_hero { cfg.hero_bg } else { cfg.bg }
      let title_col = if in_hero { cfg.hero_ink } else { cfg.ink }
      let detail_col = if in_hero { cfg.hero_muted } else { cfg.muted }
      block(width: 100%, breakable: false)[
        #place(left + top, dx: dot_r, dy: dot_r, line(length: (n - 1) * (col_w + track_gutter), stroke: 1.5pt + rail))
        #std.grid(
          columns: items.map(_ => 1fr),
          column-gutter: track_gutter,
          ..items.map(it => {
            let tone = it.at("tone", default: "accent")
            let fg = if in_hero { cfg.hero_accent } else { _tone_pair(cfg, tone).fg }
            let badge_tone = if in_hero { "hero" } else { tone }
            let date = it.at("date", default: none)
            let title = it.at("title", default: none)
            let detail = it.at("detail", default: none)
            std.stack(
              dir: ttb,
              spacing: 7pt,
              circle(radius: dot_r, fill: fg, stroke: 1.5pt + ring),
              ..if date != none { (text(size: label_sz, weight: "bold", fill: fg, upper(date)),) } else { () },
              ..if title != none { (text(size: title_sz, weight: "bold", fill: title_col, title),) } else { () },
              ..if detail != none and detail != "" {
                (text(size: detail_sz, fill: detail_col, detail),)
              } else { () },
              ..if has_status(it) { (badge(it.status, tone: badge_tone),) } else { () },
            )
          }),
        )
      ]
    }
    let render_card = (it, height: auto) => {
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
        height: height,
        inset: card_inset,
        breakable: false,
      )[
        #badge(it.at("date", default: ""), tone: tone)
        #v(6pt)
        #text(size: title_sz, weight: "bold", fill: cfg.ink, it.at("title", default: ""))
        #if "detail" in it and it.detail != none and it.detail != "" {
          v(4pt)
          text(size: detail_sz, fill: cfg.muted, it.detail)
        }
        #if has_status(it) {
          v(6pt)
          badge(it.status, tone: tone)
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
          #text(size: title_sz, weight: "bold", fill: title_col, it.at("title", default: ""))
          #if "detail" in it and it.detail != none and it.detail != "" {
            v(3pt)
            text(size: detail_sz, fill: detail_col, it.detail)
          }
          #if has_status(it) {
            v(6pt)
            badge(it.status, tone: date_tone)
          }
        ]
      }),
    )
    _with_grid_row(none, block(width: 100%, inset: (y: 4pt))[
      #_container_tag(id, "timeline")
      #if is_landscape and items.len() > 0 {
        layout(avail => {
          let min_width = if variant == "track" { 100pt } else { 125pt }
          let n = items.len()
          let track_w = (avail.width - track_gutter * (n - 1)) / n
          let card_gutter = 12pt
          let card_w = (avail.width - card_gutter * (n - 1)) / n
          let pair_gutter = 10pt
          let pair_w = (avail.width - pair_gutter) / 2
          let fits_cards = w => variant != "auto" or items_fit(w - 2 * card_inset)
          if variant != "cards" and n >= 2 and avail.width >= n * min_width and (variant == "track" or items_fit(track_w, track: true)) {
            render_track(track_w)
          } else if avail.width >= n * 135pt and fits_cards(card_w) {
            let row_h = if n >= 2 {
              calc.max(..items.map(it => measure(width: card_w, render_card(it)).height))
            } else {
              auto
            }
            std.grid(
              columns: items.map(_ => 1fr),
              column-gutter: card_gutter,
              ..items.map(it => render_card(it, height: row_h)),
            )
          } else if n >= 3 and avail.width >= 270pt and fits_cards(pair_w) {
            let num_rows = calc.ceil(items.len() / 2)
            let cards = ()
            for r in range(num_rows) {
              let start = r * 2
              let stop = calc.min(start + 2, items.len())
              let row_items = items.slice(start, stop)
              let row_h = if row_items.len() >= 2 {
                calc.max(..row_items.map(it => measure(width: pair_w, render_card(it)).height))
              } else {
                auto
              }
              for it in row_items {
                cards.push(render_card(it, height: row_h))
              }
            }
            std.grid(
              columns: (1fr, 1fr),
              gutter: pair_gutter,
              ..cards,
            )
          } else {
            render_vertical()
          }
        })
      } else {
        render_vertical()
      }
    ])
  }
}

#let comparison(left-title: "Before", right-title: "After", equal-height: auto, id: none, left, right) = {
  _check_equal_height("comparison", equal-height)
  if left-title != none { _check_text("comparison left-title", left-title) }
  if right-title != none { _check_text("comparison right-title", right-title) }
  _check_text("comparison left", left)
  _check_text("comparison right", right)
  _tag(id, "comparison")
  let cmp_body = context {
    let cmp_loc = here()
    let cfg = _sculta_state.get()
    let is_brief = cfg.format == "letter" or cfg.format == "a4"
    _with_grid_row(none, layout(avail => {
      let gutter = 16pt
      let finite_w = avail.width != float.inf * 1pt and avail.width > gutter + 40pt
      let card_h = if equal-height != false and finite_w {
        let col_w = (avail.width - gutter) / 2
        let h1 = measure(width: col_w, card(title: left-title, accent: "danger", height: auto, breakable: true, left)).height
        let h2 = measure(width: col_w, card(title: right-title, accent: "success", height: auto, breakable: true, right)).height
        let max_h = calc.max(h1, h2)
        let fits_page = if is_brief {
          let ready = query(selector(<sculta-cmp-ready>).after(cmp_loc)).any(m => m.value == cmp_loc)
          if ready {
            let remaining_h = _remaining_page_height(cfg, avail.height)
            max_h <= remaining_h - 4pt
          } else {
            false
          }
        } else {
          max_h <= avail.height
        }
        if max_h > 0pt and fits_page { max_h } else { auto }
      } else {
        auto
      }
      let card_breakable = card_h == auto
      let content = cols(gutter: gutter, equal-height: false)[
        #card(title: left-title, accent: "danger", height: card_h, breakable: card_breakable, left)
      ][
        #card(title: right-title, accent: "success", height: card_h, breakable: card_breakable, right)
      ]
      if is_brief and equal-height != false and finite_w {
        [#metadata(cmp_loc)<sculta-cmp-ready>#content]
      } else {
        content
      }
    }))
  }
  if equal-height != false {
    [#_sculta_grid_depth.update(d => d + 1)#cmp_body#_sculta_grid_depth.update(d => calc.max(0, d - 1))]
  } else {
    cmp_body
  }
}

#let table-clean(columns: auto, headers: (), rows: (), align: auto, variant: "minimal", highlight-col: none, num-cols: (), id: none) = {
  _check_columns("table-clean columns", columns)
  let is_alignment = a => a == auto or type(a) == type(left) or type(a) == type(left + horizon)
  assert(is_alignment(align) or type(align) == function or (type(align) == array and align.all(is_alignment)), message: "table-clean align must be an alignment, array of alignments, or function")
  assert(type(headers) == array, message: "table-clean headers must be an array")
  assert(type(rows) == array, message: "table-clean rows must be an array")
  let num_col_list = if num-cols == none { () } else { num-cols }
  let hl = if highlight-col == auto { none } else { highlight-col }
  assert(type(num_col_list) == array and num_col_list.all(i => type(i) == int and i >= 0), message: "table-clean num-cols must be none or an array of nonnegative column indices")
  assert(hl == none or (type(hl) == int and hl >= 0), message: "table-clean highlight-col must be none, auto, or a nonnegative column index")
  let flat_cells = ()
  for (r, row) in rows.enumerate() {
    let cells = if type(row) == array { row.flatten() } else { (row,) }
    for (c, cell) in cells.enumerate() {
      let value = if type(cell) in (int, float, decimal) { str(cell) } else { cell }
      _check_text("table-clean rows[" + str(r) + "][" + str(c) + "]", value)
      flat_cells.push(value)
    }
  }
  context {
    let cfg = _sculta_state.get()
    let is_tufte = variant == "tufte"
    let is_dark = cfg.theme in ("slate-dark", "midnight-dark")
    let has_headers = headers.len() > 0
    let col_spec = if columns == auto and has_headers {
      headers.map(_ => 1fr)
    } else {
      columns
    }
    let col_count = if type(col_spec) == array {
      col_spec.len()
    } else if type(col_spec) == int {
      col_spec
    } else {
      headers.len()
    }
    let is_non_data = c => type(c) == content and c.func() in (table.hline, table.vline, table.header, table.footer)
    let data_cell_count = flat_cells.filter(c => not is_non_data(c)).len()
    let data_row_count = if col_count > 0 { calc.ceil(data_cell_count / col_count) } else { 0 }
    let last_y = (if has_headers { 1 } else { 0 }) + data_row_count - 1
    let body_cells = if (hl == none and num_col_list.len() == 0) or col_count <= 0 {
      flat_cells
    } else {
      let out = ()
      let col_idx = 0
      for c in flat_cells {
        if is_non_data(c) {
          out.push(c)
        } else {
          let ci = calc.rem(col_idx, col_count)
          let formatted = if ci in num_col_list { _tufte_num(c) } else { c }
          if hl != none and ci == hl {
            out.push(text(weight: "bold", fill: cfg.ink)[#formatted])
          } else {
            out.push(formatted)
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
      (x, y) => if has_headers and y == 0 and x == hl {
        if is_dark {
          (top: 2pt + cfg.accent, bottom: 1.5pt + cfg.accent, x: 0.5pt + cfg.border)
        } else {
          (top: 0.5pt + cfg.accent, bottom: 0.5pt + cfg.accent, x: 0.5pt + cfg.border)
        }
      } else if is_dark and has_headers and y == 1 and x == hl {
        // The next row's top stroke takes precedence over the header's bottom stroke.
        (top: 1.5pt + cfg.accent, rest: 0.5pt + cfg.border)
      } else { 0.5pt + cfg.border }
    } else if is_tufte {
      (x, y) => if has_headers and y == 0 {
        if hl != none and x == hl {
          (top: 1.25pt + cfg.accent, bottom: 1pt + cfg.accent)
        } else {
          (top: 1.25pt + cfg.ink, bottom: 0.75pt + cfg.ink)
        }
      } else if not has_headers and y == 0 and y == last_y {
        (top: 1.25pt + cfg.ink, bottom: 0.75pt + cfg.ink)
      } else if not has_headers and y == 0 {
        (top: 1.25pt + cfg.ink)
      } else if y == last_y {
        (bottom: 0.75pt + cfg.ink)
      } else {
        none
      }
    } else {
      (x, y) => if has_headers and y == 0 {
        if hl != none and x == hl {
          (top: 2pt + cfg.accent, bottom: 1.5pt + cfg.accent)
        } else {
          (bottom: 1.5pt + cfg.ink)
        }
      } else {
        (bottom: 0.5pt + cfg.divider)
      }
    }
    let tbl_align = if align == auto {
      if num_col_list.len() > 0 {
        (x, _) => if x in num_col_list { right + horizon } else { left + horizon }
      } else {
        left + horizon
      }
    } else {
      align
    }
    let tbl_fill = if is_tufte {
      (x, _) => if hl != none and x == hl { cfg.accent_soft } else { none }
    } else {
      (x, y) => if has_headers and y == 0 {
        if x != hl { cfg.surface_alt } else if is_dark { cfg.accent_soft } else { cfg.accent }
      } else if hl != none and x == hl {
        cfg.accent_soft
      } else if calc.odd(y) {
        cfg.surface
      } else {
        cfg.bg
      }
    }
    let header_text = (i, h) => {
      let fg = if i != hl { cfg.ink } else if is_tufte { cfg.accent } else if is_dark { cfg.hero_accent } else { cfg.on_accent }
      text(weight: "bold", fill: fg)[#h]
    }
    let hdr_nodes = headers.enumerate().map(((i, h)) => header_text(i, h))
    let has_table_structural = flat_cells.any(c => type(c) == content and c.func() in (table.cell, table.header, table.footer))
    let has_panel_cell = headers.any(_contains_panel) or flat_cells.any(_contains_panel)
    let auto_proportional = columns == auto and has_headers and col_count >= 2 and not has_table_structural and not has_panel_cell
    let render_table = spec => table(
      columns: spec,
      align: tbl_align,
      inset: tbl_inset,
      stroke: tbl_stroke,
      fill: tbl_fill,
      ..hdr_nodes,
      ..body_cells,
    )
    block(width: 100%, inset: (y: 4pt))[
      #_container_tag(id, "table-clean")
      #set text(fill: cfg.ink)
      #_with_grid_row(none, if auto_proportional {
        layout(avail => {
          if avail.width == float.inf * 1pt or avail.width <= 60pt {
            render_table(headers.map(_ => 1fr))
          } else {
            let pad_w = tbl_inset.x * 2 + 6pt
            let raw_data_cells = flat_cells.filter(c => not is_non_data(c))
            let hdr_ws = ()
            let hdr_mins = ()
            let fallback_equal = false
            for i in range(headers.len()) {
              let hw_free = measure(hdr_nodes.at(i)).width
              let hw_bound = measure(width: avail.width, hdr_nodes.at(i)).width
              if hw_bound > hw_free + 2pt {
                fallback_equal = true
                break
              }
              hdr_ws.push(hw_free + pad_w)
              let hres = _cell_min_width_sound(
                headers.at(i),
                hdr_nodes.at(i),
                r => header_text(i, r),
              )
              if not hres.ok {
                fallback_equal = true
                break
              }
              hdr_mins.push(hres.width + pad_w)
            }
            let max_ws = hdr_ws
            let min_ws = if fallback_equal {
              ()
            } else {
              range(col_count).map(i => calc.max(
                calc.min(calc.max(hdr_ws.at(i), 36pt), avail.width * 0.35),
                hdr_mins.at(i),
              ))
            }
            let ci = 0
            if not fallback_equal {
              for c in body_cells {
                if not is_non_data(c) {
                  let col_i = calc.rem(ci, col_count)
                  let raw_c = raw_data_cells.at(ci)
                  let cw_free = measure([#c]).width
                  let cw_bound = measure(width: avail.width, [#c]).width
                  if cw_bound > cw_free + 2pt {
                    fallback_equal = true
                    break
                  }
                  let wrap_cell = r => {
                    let f = if col_i in num_col_list { _tufte_num(r) } else { r }
                    if hl != none and col_i == hl {
                      text(weight: "bold", fill: cfg.ink)[#f]
                    } else {
                      f
                    }
                  }
                  let cres = _cell_min_width_sound(raw_c, c, wrap_cell)
                  if not cres.ok {
                    fallback_equal = true
                    break
                  }
                  let cw_min = cres.width + pad_w
                  if cw_min > min_ws.at(col_i) {
                    min_ws = min_ws.slice(0, col_i) + (cw_min,) + min_ws.slice(col_i + 1)
                  }
                  let cw = calc.max(cw_free + pad_w, cw_min)
                  if cw > max_ws.at(col_i) {
                    max_ws = max_ws.slice(0, col_i) + (cw,) + max_ws.slice(col_i + 1)
                  }
                  ci += 1
                }
              }
            }
            if fallback_equal {
              render_table(headers.map(_ => 1fr))
            } else {
              let eff_ws = range(col_count).map(i => calc.max(max_ws.at(i), min_ws.at(i)))
              let total_eff = eff_ws.fold(0pt, (a, b) => a + b)
              let w_out = if total_eff > 0pt and total_eff <= avail.width {
                let surplus = avail.width - total_eff
                eff_ws.map(mw => mw + surplus * (mw / total_eff))
              } else {
                let even_cap = avail.width / col_count
                let hard_cap = avail.width * 0.28
                let is_compact = eff_ws.map(mw => mw <= even_cap and mw <= hard_cap)
                let compact_count = is_compact.filter(x => x).len()
                let flex_count = col_count - compact_count
                let compact_sum = range(col_count).filter(i => is_compact.at(i)).fold(0pt, (a, i) => a + eff_ws.at(i))
                let flex_min_sum = range(col_count).filter(i => not is_compact.at(i)).fold(0pt, (a, i) => a + min_ws.at(i))
                let distribute_weighted = (indices, budget) => {
                  let min_sum = indices.fold(0pt, (a, i) => a + min_ws.at(i))
                  let res = (:)
                  if min_sum >= budget and min_sum > 0pt {
                    for i in indices {
                      res.insert(str(i), budget * (min_ws.at(i) / min_sum))
                    }
                  } else {
                    let active = indices
                    let rem_budget = budget
                    for _ in range(indices.len()) {
                      if active.len() == 0 {
                        break
                      }
                      let weights = active.map(i => calc.sqrt(calc.max(1.0, eff_ws.at(i).pt())))
                      let w_sum = weights.fold(0.0, (a, b) => a + b)
                      let next_active = ()
                      let pinned_this_round = 0pt
                      let pinned_any = false
                      for (k, i) in active.enumerate() {
                        let raw_w = if w_sum > 0.0 {
                          rem_budget * (weights.at(k) / w_sum)
                        } else {
                          rem_budget / active.len()
                        }
                        if raw_w < min_ws.at(i) {
                          res.insert(str(i), min_ws.at(i))
                          pinned_this_round += min_ws.at(i)
                          pinned_any = true
                        } else {
                          next_active.push((i, raw_w))
                        }
                      }
                      if not pinned_any {
                        for (i, raw_w) in next_active {
                          res.insert(str(i), raw_w)
                        }
                        break
                      }
                      rem_budget = calc.max(0pt, rem_budget - pinned_this_round)
                      active = next_active.map(((i, _)) => i)
                    }
                  }
                  res
                }
                if compact_count > 0 and flex_count > 0 and compact_sum + flex_min_sum <= avail.width {
                  let flex_idxs = range(col_count).filter(i => not is_compact.at(i))
                  let flex_map = distribute_weighted(flex_idxs, avail.width - compact_sum)
                  range(col_count).map(i => if is_compact.at(i) { eff_ws.at(i) } else { flex_map.at(str(i)) })
                } else {
                  let all_map = distribute_weighted(range(col_count), avail.width)
                  range(col_count).map(i => all_map.at(str(i)))
                }
              }
              render_table(w_out.map(w => calc.max(1.0, w.pt()) * 1fr))
            }
          }
        })
      } else {
        render_table(col_spec)
      })
    ]
  }
}

#let figure-ref(path, caption: none, fit: "contain", width: 100%, height: auto, frame: false, id: none) = {
  context {
    let cfg = _sculta_state.get()
    let in_hero = _sculta_hero_stack.get().last()
    let defaults = _format_defaults(cfg.format)
    let is_deck = cfg.format == "deck-16x9" or cfg.format == "deck-4x3"
    let cap_sz = if is_deck {
      calc.max(12pt, defaults.floor, cfg.min_font)
    } else {
      // Maintain the established 17.5pt poster caption scale.
      let offset = if cfg.format == "poster-a1" and cfg.body_font == defaults.body { 3.5pt } else { 1.5pt }
      calc.max(cfg.body_font - offset, defaults.floor, cfg.min_font)
    }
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
        supplement: none,
        numbering: none,
      )
    ]
  }
}

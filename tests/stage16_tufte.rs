//! Stage 1.6 pure-Typst Tufte polish integration tests.

use sculta_core::mcp::{ExitCode, McpBackend, estimate_schema_tokens};
use sculta_doc::frame::extract_document;
use sculta_doc::mcp::ScultaDocMcp;
use sculta_doc::session::{DocSession, EvalRequest, InspectRequest, topic_reference};
use sculta_doc::world::compile_source;

const THEMES: [&str; 4] = [
    "slate-light",
    "slate-dark",
    "editorial-light",
    "midnight-dark",
];

fn assert_clean(code: &str, label: &str) {
    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: String::from(code),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::Success, "{label}: {}", res.json);
    assert_eq!(res.json["ok"], true, "{label}: {}", res.json);
    assert_eq!(res.json["summary"]["errors"], 0, "{label}: {}", res.json);
    assert_eq!(res.json["summary"]["warnings"], 0, "{label}: {}", res.json);
}

#[test]
fn tufte_primitives_pass_all_four_themes_deck_and_letter() {
    for theme in THEMES {
        let deck = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "{theme}", footer: "Stage 1.6 Tufte")[
  #slide(title: "Bars & Intervals", kicker: "Stage 1.6")[
    #cols(gutter: 16pt, widths: (52fr, 48fr))[
      #bar-chart(
        id: "tufte_bars",
        title: "Warm Latency",
        unit: "ms",
        variant: "tufte",
        reference: (value: 50, label: "50 ms SLA"),
        n: 20,
        denominator: "warm runs",
        source: "sculta-bench",
        min-sliver: true,
        items: (
          (label: "Zero Baseline", value: 0, display: "0 ms", tone: "neutral"),
          (label: "Ultra-fast", value: 0.5, display: "0.5 ms", tone: "success"),
          (label: "Baseline", value: 42.3, display: "42.3 ms", tone: "accent"),
          (label: "Slow", value: 98.0, display: "98.0 ms", tone: "danger"),
        ),
      )
    ][
      #dot-interval(
        id: "di_plot",
        title: "Delta with 95% CI",
        unit: "ms",
        zero-base: true,
        reference: (value: 0, label: "0"),
        n: 36,
        source: "paired oracle",
        items: (
          (label: "Sculta-Doc", value: -12.4, lo: -18.2, hi: -6.1, display: "-12.4 ms", tone: "success"),
          (label: "PPTX", value: 4.1, lo: -1.0, hi: 9.8, display: "+4.1 ms", tone: "warn"),
          (label: "Chrome", value: 19.5, lo: 11.2, hi: 28.4, display: "+19.5 ms", tone: "danger"),
        ),
      )
    ]
  ]
  #slide(title: "Metrics & Tufte Table", kicker: "Stage 1.6")[
    #cols(gutter: 16pt, widths: (42fr, 58fr))[
      #metric(
        "165x",
        label: "Warm speedup vs Chrome",
        delta: "-99.4% time",
        context-note: "p50 5.42 ms vs 894.22 ms",
        denominator: "n = 20 tasks",
        source: "stage 1.5.4",
        sparkline: sparkline((12, 18, 15, 29, 44, 62), show-band: (10, 25), label-last: "62x", tone: "success"),
        tone: "success",
        variant: "tufte",
        id: "m_tufte",
      )
    ][
      #table-clean(
        id: "tbl_tufte",
        variant: "tufte",
        headers: ("Tool", "Delta", "Trend", "Score"),
        num-cols: (1, 3),
        rows: (
          ("Sculta", "-4.2", sparkline((9, 6, 4, 4, 3), tone: "success"), "4.24"),
          ("Flat", "0.0", sparkline((5, 5, 5, 5), tone: "neutral"), "3.80"),
          ("Single", "-1.5", sparkline((7,), tone: "accent"), "3.50"),
          ("Empty", "0.0", sparkline((), tone: "neutral"), "0.00"),
        ),
      )
    ]
  ]
  #slide(title: "Slopegraph & Small Multiples", kicker: "Stage 1.6")[
    #cols(gutter: 18pt, widths: (48fr, 52fr))[
      #slopegraph(
        id: "sg_close",
        title: "Pass Rate (Nearly Tied)",
        left-label: "v1.0",
        right-label: "v1.5",
        unit: "%",
        n: 72,
        source: "sculta-bench",
        items: (
          (label: "Provider A", left: 82.0, right: 94.0, tone: "success"),
          (label: "Provider B", left: 82.2, right: 93.8, tone: "accent"),
          (label: "Provider C", left: 82.4, right: 93.6, tone: "warn"),
          (label: "Provider D", left: 61.0, right: 88.0, tone: "accent_2"),
        ),
      )
    ][
      #small-multiples(
        id: "sm_panels",
        title: "Tokens by Tier (Shared Scale)",
        columns: 2,
        unit: "k",
        n: 18,
        source: "smoke-3",
        panels: (
          (title: "Flagship", items: ((label: "Sculta", value: 12, tone: "success"), (label: "Base", value: 30, tone: "neutral"))),
          (title: "Fast", items: ((label: "Sculta", value: 6, tone: "success"), (label: "Base", value: 15, tone: "neutral"))),
          (title: "Zero Test", items: ((label: "Err", value: 0, tone: "danger"), (label: "Base", value: 4, tone: "neutral"))),
          (title: "Negative Disp", items: ((label: "Net", value: 8, display: "-8k", tone: "accent"), (label: "Max", value: 10, tone: "neutral"))),
        ),
      )
    ]
  ]
]
"##
        );
        assert_clean(&deck, &format!("deck-16x9 {theme}"));

        let letter = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}", footer: "Tufte Brief")[
  #doc-header(kicker: "Stage 1.6", title: "Analytical Micro-Visuals", subtitle: "Zero new Rust dependencies.")
  #bar-chart(
    title: "Exact Proportional Bars",
    unit: "%",
    variant: "tufte",
    reference: 50,
    source: "internal",
    items: (
      (label: "Zero", value: 0),
      (label: "Half", value: 50),
      (label: "Full", value: 100),
    ),
  )
  #v(8pt)
  #cols(gutter: 14pt)[
    #metric(
      "-12.5%",
      label: "Cost change",
      context-note: "vs (-8.0%) prior",
      source: "billing",
      sparkline: sparkline((10, 9, 8, 7), label-last: "$-7"),
      variant: "tufte",
    )
  ][
    #dot-interval(
      title: "Latency CI",
      unit: "ms",
      items: (
        (label: "Alpha", value: 5.4, lo: 4.1, hi: 8.2),
        (label: "Beta", value: 9.0, lo: 6.5, hi: 12.1),
      ),
    )
  ]
  #v(8pt)
  #slopegraph(
    title: "v1.0 to v1.5",
    left-label: "v1.0",
    right-label: "v1.5",
    unit: "%",
    items: (
      (label: "Tie 1", left: 50, right: 50, tone: "accent"),
      (label: "Tie 2", left: 50, right: 50, tone: "success"),
      (label: "Tie 3", left: 50, right: 50, tone: "warn"),
    ),
  )
  #v(8pt)
  #small-multiples(
    title: "Uneven Panels",
    columns: 2,
    unit: "ms",
    panels: (
      (title: "Fast", items: ((label: "A", value: 5), (label: "B", value: 10))),
      (title: "Slow", items: ((label: "A", value: 50), (label: "B", value: 100))),
    ),
  )
  #v(8pt)
  #table-clean(
    variant: "tufte",
    headers: ("Metric", "Prev", "Curr"),
    num-cols: (1, 2),
    rows: (
      ("Delta", "-10", "-2"),
      table.hline(stroke: 0.4pt + luma(180)),
      ("Score", "4.0", "4.8"),
    ),
  )
]
"##
        );
        assert_clean(&letter, &format!("letter {theme}"));
    }
}

#[test]
fn bar_chart_conflicting_pct_panics_with_scale_integrity() {
    let bad = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Bad Scale")[
    #bar-chart(
      title: "Lie Factor",
      max-val: 100,
      items: (
        (label: "Dishonest", value: 10, pct: 0.85, display: "10%"),
        (label: "Honest", value: 50, pct: 0.50, display: "50%"),
      ),
    )
  ]
]
"##;
    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: String::from(bad),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::EvalError, "{}", res.json);
    let err_text = res.json.to_string();
    assert!(
        err_text.contains("SCALE_INTEGRITY"),
        "expected SCALE_INTEGRITY error, got: {err_text}"
    );
}

#[test]
fn bar_chart_exact_zero_emits_no_bar_and_pct_alone_is_honored() {
    let doc_values = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Zero Width Integrity")[
    #bar-chart(
      title: "Exact Zero",
      max-val: 100,
      variant: "tufte",
      items: (
        (label: "Zero", value: 0, display: "0%"),
        (label: "Full", value: 100, display: "100%"),
      ),
    )
  ]
]
"##;
    assert_clean(doc_values, "exact zero value tufte bar-chart");
    let comp = compile_source(doc_values, None).expect("compile exact zero chart");
    let ext = extract_document(&comp.document, Some(&comp.main_source));
    let filled_bars: Vec<_> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 15.0).abs() < 0.5 && s.bbox.width() > 1.0 && s.fill_rgba.is_some()
        })
        .collect();
    assert_eq!(
        filled_bars.len(),
        1,
        "expected exactly 1 filled bar (only Full; zero must emit no bar), got: {filled_bars:?}"
    );
    assert!(
        filled_bars[0].bbox.width() > 100.0,
        "expected Full bar to span the track, got width={:.2}",
        filled_bars[0].bbox.width()
    );

    let doc_pct_only = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Pct Only Scale")[
    #bar-chart(
      title: "Pass Rates",
      unit: "%",
      variant: "tufte",
      reference: (value: 0.5, label: "50% target"),
      items: (
        (label: "Zero", pct: 0.0, display: "0%"),
        (label: "Forty", pct: 0.4),
        (label: "Ninety", pct: 0.9, display: "90%"),
      ),
    )
  ]
]
"##;
    assert_clean(doc_pct_only, "pct-only bar-chart with 0..1 reference");
    let comp_pct = compile_source(doc_pct_only, None).expect("compile pct-only chart");
    let ext_pct = extract_document(&comp_pct.document, Some(&comp_pct.main_source));
    let pct_texts: Vec<&str> = ext_pct.pages[0]
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    assert!(
        pct_texts.iter().any(|t| t.trim() == "100%"),
        "expected pct-only rail max label '100%', got: {pct_texts:?}"
    );
    assert!(
        pct_texts.iter().any(|t| t.trim() == "40%"),
        "expected pct-only item without display to format as '40%', got: {pct_texts:?}"
    );
    assert!(
        !pct_texts.iter().any(|t| t.trim() == "1%"),
        "pct-only rail must not print '1%', got: {pct_texts:?}"
    );
    let pct_bars: Vec<_> = ext_pct.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 15.0).abs() < 0.5 && s.bbox.width() > 1.0 && s.fill_rgba.is_some()
        })
        .collect();
    assert_eq!(
        pct_bars.len(),
        2,
        "expected 2 filled bars (40% and 90%; exact 0.0 must emit no bar), got: {pct_bars:?}"
    );

    for bad_pct in ["50", "-0.2"] {
        let bad_val = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Out of Range Pct")[
    #bar-chart(
      max-val: 100,
      items: (
        (label: "Bad", pct: {bad_pct}, display: "bad"),
      ),
    )
  ]
]
"##
        );
        let mut session_pct = DocSession::new();
        let res_pct = session_pct.eval(EvalRequest {
            code: bad_val,
            strict: true,
            ..EvalRequest::default()
        });
        assert_eq!(
            res_pct.exit_code,
            ExitCode::EvalError,
            "pct={bad_pct}: {}",
            res_pct.json
        );
        assert!(
            res_pct.json.to_string().contains("SCALE_INTEGRITY"),
            "expected SCALE_INTEGRITY for pct={bad_pct}, got: {}",
            res_pct.json
        );
    }

    let bad_ref = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Bad Pct Ref")[
    #bar-chart(
      unit: "%",
      reference: (value: 50, label: "50% target"),
      items: (
        (label: "A", pct: 0.9, display: "90%"),
      ),
    )
  ]
]
"##;
    let mut session = DocSession::new();
    let res_ref = session.eval(EvalRequest {
        code: String::from(bad_ref),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(res_ref.exit_code, ExitCode::EvalError, "{}", res_ref.json);
    assert!(
        res_ref.json.to_string().contains("SCALE_INTEGRITY"),
        "expected SCALE_INTEGRITY for pct-only reference > 1, got: {}",
        res_ref.json
    );

    let mixed = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Mixed")[
    #bar-chart(
      max-val: 100,
      items: (
        (label: "Zero", value: 0, display: "0%"),
        (label: "PctOnly", pct: 0.5, display: "50%"),
      ),
    )
  ]
]
"##;
    let mut session2 = DocSession::new();
    let res_mix = session2.eval(EvalRequest {
        code: String::from(mixed),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(res_mix.exit_code, ExitCode::EvalError, "{}", res_mix.json);
    assert!(
        res_mix.json.to_string().contains("SCALE_INTEGRITY"),
        "expected SCALE_INTEGRITY for mixed pct-only and value items, got: {}",
        res_mix.json
    );
}

#[test]
fn dot_interval_zero_base_negative_and_swapped_bounds() {
    let doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "All Negative & Swapped")[
    #dot-interval(
      title: "Latency Delta",
      unit: "ms",
      zero-base: true,
      items: (
        (label: "AllNeg", value: -10, lo: -18, hi: -2),
        (label: "Swapped", value: -5, lo: -2, hi: -8),
      ),
    )
  ]
]
"##;
    assert_clean(
        doc,
        "dot-interval zero-base all-negative and swapped bounds",
    );
    let comp = compile_source(doc, None).expect("compile dot-interval");
    let ext = extract_document(&comp.document, Some(&comp.main_source));
    let texts: Vec<&str> = ext.pages[0].texts.iter().map(|t| t.text.as_str()).collect();
    assert!(
        texts.iter().any(|t| t.trim() == "0 ms"),
        "expected zero-base all-negative rail max '0 ms', got: {texts:?}"
    );
    // Both rows must render horizontal accent whisker bars (height ~1.5pt, width > 5pt) inside the dot-interval container.
    let whiskers: Vec<_> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            s.container_id.as_deref() == Some("slide_01.dot-interval_01")
                && s.fill_rgba == Some([29, 78, 216, 255])
                && (s.bbox.height() - 1.5).abs() < 0.4
                && s.bbox.width() > 5.0
        })
        .collect();
    assert_eq!(
        whiskers.len(),
        2,
        "expected 2 whiskers including swapped lo/hi row, got: {whiskers:?}"
    );
}

#[test]
fn bar_chart_min_sliver_discloses_only_when_triggered() {
    let with_sliver = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Sliver Disclosure")[
    #bar-chart(
      title: "Tiny Bar",
      max-val: 1000,
      min-sliver: true,
      variant: "tufte",
      items: (
        (label: "Tiny", value: 5, display: "5"),
        (label: "Big", value: 1000, display: "1000"),
      ),
    )
  ]
]
"##;
    assert_clean(with_sliver, "min-sliver triggered");
    let comp = compile_source(with_sliver, None).expect("compile sliver");
    let ext = extract_document(&comp.document, Some(&comp.main_source));
    assert!(
        ext.pages[0]
            .texts
            .iter()
            .any(|t| t.text.contains("minimum visible width")),
        "expected sliver disclosure text"
    );

    let without_sliver = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "No Sliver")[
    #bar-chart(
      title: "Proportional",
      max-val: 100,
      min-sliver: true,
      variant: "tufte",
      items: (
        (label: "Zero", value: 0, display: "0"),
        (label: "Half", value: 50, display: "50"),
      ),
    )
  ]
]
"##;
    assert_clean(without_sliver, "min-sliver not triggered by zero");
    let comp2 = compile_source(without_sliver, None).expect("compile no sliver");
    let ext2 = extract_document(&comp2.document, Some(&comp2.main_source));
    assert!(
        !ext2.pages[0]
            .texts
            .iter()
            .any(|t| t.text.contains("minimum visible width")),
        "exact zero must not trigger sliver disclosure"
    );
}

#[test]
fn small_multiples_shared_scale_uses_global_max_and_unicode_minus() {
    let doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Shared Scale")[
    #small-multiples(
      title: "Latency",
      unit: "ms",
      columns: 2,
      panels: (
        (title: "A", items: ((label: "Small", value: 10, display: "-10 ms"),)),
        (title: "B", items: ((label: "Large", value: 100, display: "100 ms"),)),
      ),
    )
  ]
]
"##;
    assert_clean(doc, "small-multiples shared scale");
    let comp = compile_source(doc, None).expect("compile small-multiples");
    let ext = extract_document(&comp.document, Some(&comp.main_source));
    let texts: String = ext.pages[0]
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        texts.contains("Shared scale: 0") && texts.contains("100 ms"),
        "expected shared scale disclosure with global max 100 ms, got: {texts}"
    );
    assert!(
        texts.contains('\u{2212}'),
        "expected Unicode minus U+2212 in rendered output, got: {texts}"
    );

    let bar_widths: Vec<f64> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 10.0).abs() < 0.5 && s.bbox.width() > 1.0 && s.fill_rgba.is_some()
        })
        .map(|s| s.bbox.width())
        .collect();
    assert_eq!(bar_widths.len(), 2, "expected 2 bars: {bar_widths:?}");
    let ratio = bar_widths[0].min(bar_widths[1]) / bar_widths[0].max(bar_widths[1]);
    assert!(
        (ratio - 0.10).abs() < 0.02,
        "expected 10/100 = 0.10 ratio under shared scale, got {ratio:.3} ({bar_widths:?})"
    );
}

#[test]
fn topic_reference_and_mcp_schema_budget_stay_clean() {
    let prim = topic_reference("primitives");
    let prim_str = prim.to_string();
    for name in [
        "dot-interval",
        "sparkline",
        "slopegraph",
        "small-multiples",
        "min-sliver",
        "num-cols",
        "context-note",
    ] {
        assert!(
            prim_str.contains(name),
            "primitives topic missing {name}: {prim_str}"
        );
    }

    let rec = topic_reference("recipes");
    let rec_str = rec.to_string();
    for name in ["dot-interval", "sparkline", "slopegraph", "small-multiples"] {
        assert!(
            rec_str.contains(name),
            "recipes topic missing {name}: {rec_str}"
        );
    }

    let mut session = DocSession::new();
    let inspected = session
        .inspect(InspectRequest {
            topic: Some(String::from("primitives")),
            ..InspectRequest::default()
        })
        .unwrap();
    assert_eq!(inspected["topic"], "primitives");

    let server = ScultaDocMcp::new();
    let tokens = estimate_schema_tokens(&server.tools());
    assert!(
        tokens <= 595,
        "MCP schema token count regressed: {tokens} > 595"
    );
}

#[test]
fn stage161_layer3_polish_regressions() {
    // 1. #cols equal-height alignment: (a) 3 cards, (b) 3 hero metrics, (c) card + callout, (d) panel bar-chart + card.
    // 2. Tuple #grid(columns: (58fr, 42fr)) equal-height alignment: panel bar-chart + card.
    let eq_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Equal Height")[
  #slide(title: "Cols Cards & Metrics")[
    #cols(gutter: 18pt)[
      #card(id: "c1", title: "Short")[One line.]
    ][
      #card(id: "c2", title: "Medium")[Line one.\ Line two.\ Line three.]
    ][
      #card(id: "c3", title: "Tall")[Line one.\ Line two.\ Line three.\ Line four.\ Line five.]
    ]
    #v(14pt)
    #cols(gutter: 18pt)[
      #metric("67%", label: "Conversion", variant: "hero", id: "m1")
    ][
      #metric("$12k", label: "Annual contract value across teams", variant: "hero", id: "m2")
    ][
      #metric("$96k", label: "ARR", delta: "+18% MoM", variant: "hero", id: "m3")
    ]
  ]
  #slide(title: "Callout, Bar-Chart & Tuple Grid")[
    #cols(gutter: 18pt, widths: (55fr, 45fr))[
      #card(id: "cc1", title: "Context")[Line one.\ Line two.\ Line three.\ Line four.]
    ][
      #callout(id: "cc2", tone: "info", title: "Key Note")[Short callout.]
    ]
    #v(14pt)
    #cols(gutter: 18pt, widths: (55fr, 45fr))[
      #bar-chart(id: "bc1", title: "Throughput", items: ((label: "A", value: 10), (label: "B", value: 40), (label: "C", value: 80)))
    ][
      #card(id: "bc2", title: "Takeaway")[Brief summary.]
    ]
  ]
  #slide(title: "Tuple Grid")[
    #grid(columns: (58fr, 42fr), gutter: 18pt)[
      #bar-chart(id: "tbc", title: "Growth", items: ((label: "M1", value: 12), (label: "M3", value: 36), (label: "M6", value: 84)))
    ][
      #card(id: "tcard", title: "Drivers")[Expansion summary.]
    ]
  ]
  #slide(title: "Stretched Hero Metric")[
    #cols(gutter: 18pt, widths: (55fr, 45fr))[
      #bar-chart(id: "mbc", title: "Adoption", items: ((label: "Q1", value: 2), (label: "Q2", value: 5), (label: "Q3", value: 8), (label: "Q4", value: 12)))
    ][
      #metric("$144k", label: "Annual recurring revenue", variant: "hero", id: "mh")
    ]
  ]
]
"##;
    assert_clean(eq_doc, "stage161 equal-height cols and tuple grid");
    let comp_eq = compile_source(eq_doc, None).expect("compile eq_doc");
    assert!(
        comp_eq.warnings.is_empty(),
        "eq_doc Typst warnings: {:?}",
        comp_eq.warnings
    );
    let ext_eq = extract_document(&comp_eq.document, Some(&comp_eq.main_source));
    let find_c = |page_idx: usize, id: &str| {
        ext_eq.pages[page_idx]
            .containers
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("missing container {id} on page {}", page_idx + 1))
    };
    for (page_idx, ids) in [
        (0usize, &["c1", "c2", "c3"][..]),
        (0, &["m1", "m2", "m3"]),
        (1, &["cc1", "cc2"]),
        (1, &["bc1", "bc2"]),
        (2, &["tbc", "tcard"]),
        (3, &["mbc", "mh"]),
    ] {
        let base_y1 = find_c(page_idx, ids[0]).bbox.y1;
        for id in &ids[1..] {
            let y1 = find_c(page_idx, id).bbox.y1;
            assert!(
                (y1 - base_y1).abs() < 0.5,
                "expected equal bottom edge on page {} for {ids:?}: {}={base_y1:.2} vs {id}={y1:.2}",
                page_idx + 1,
                ids[0]
            );
        }
    }
    let m_top_offsets: Vec<f64> = [("m1", "67%"), ("m2", "$12k"), ("m3", "$96k")]
        .iter()
        .map(|(cid, needle)| {
            let card_y0 = find_c(0, cid).bbox.y0;
            let num_y0 = ext_eq.pages[0]
                .texts
                .iter()
                .find(|t| t.text.trim() == *needle)
                .unwrap_or_else(|| panic!("missing metric numeral {needle}"))
                .bbox
                .y0;
            assert!(
                num_y0 - card_y0 < 22.0,
                "expected side-by-side metric {cid} ({needle}) top-aligned near 17pt inset: card_y0={card_y0:.2}, numeral_y0={num_y0:.2}"
            );
            num_y0
        })
        .collect();
    assert!(
        (m_top_offsets[1] - m_top_offsets[2]).abs() < 0.5,
        "expected $12k and $96k metric numerals top-aligned within 0.5pt: {m_top_offsets:?}"
    );
    assert!(
        (m_top_offsets[0] - m_top_offsets[1]).abs() < 3.5,
        "expected 67% vs $12k metric numerals aligned within glyph ascent tolerance (3.5pt): {m_top_offsets:?}"
    );
    let mh_box = find_c(3, "mh").bbox;
    let mh_num = ext_eq.pages[3]
        .texts
        .iter()
        .find(|t| t.text.trim() == "$144k")
        .expect("missing stretched hero numeral $144k");
    assert!(
        mh_num.bbox.y0 >= mh_box.y0 + 17.0 + 18.0,
        "expected stretched hero metric numeral centered below top inset: card_y0={:.2}, numeral_y0={:.2}",
        mh_box.y0,
        mh_num.bbox.y0
    );

    // 3. #table-clean(columns: auto) proportional sizing & mixed cell contents.
    let tbl_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "Tables")[
  #table-clean(
    headers: ("Code", "Meaning", "Client response"),
    rows: (
      ("0", "OK", "Continue immediately with the verified artifact and archive."),
      ("1", "Error", "Fix source syntax and re-run the strict evaluation pass."),
      ("2", "Usage", "Correct the CLI arguments or transaction snapshot state."),
      ("3", "Lint", "Resolve structural diagnostics before exporting final PDF."),
    ),
  )
  #v(10pt)
  #table-clean(
    headers: ("Item", "Trend", "Detail"),
    rows: (
      ("Latency", sparkline((9, 6, 4, 3), tone: "success"), "Decreasing"),
      table.hline(),
      ("Throughput", sparkline((3, 5, 8, 9), tone: "accent"), "Increasing"),
    ),
  )
  #v(10pt)
  #table-clean(
    headers: ("Span", "Value"),
    rows: (
      table.cell(colspan: 2)[Full-width span row],
      ("A", "B"),
    ),
  )
  #v(10pt)
  #table-clean(
    headers: ("Description", "Count"),
    rows: (("Text " * 20, metric("1234")),),
  )
  #v(10pt)
  #table-clean(
    headers: ("Description", "ID"),
    rows: (("Text " * 36, "12345678" * 4),),
  )
  #v(10pt)
  #table-clean(
    headers: ("A", "B"),
    rows: (("X", "Y"), table.footer([F1], [F2])),
  )
]
"##;
    assert_clean(tbl_doc, "stage161 proportional table-clean");
    let comp_tbl = compile_source(tbl_doc, None).expect("compile tbl_doc");
    assert!(
        comp_tbl.warnings.is_empty(),
        "tbl_doc Typst warnings: {:?}",
        comp_tbl.warnings
    );
    let ext_tbl = extract_document(&comp_tbl.document, Some(&comp_tbl.main_source));
    let code_t = ext_tbl.pages[0]
        .texts
        .iter()
        .find(|t| t.text.trim() == "Code")
        .expect("missing Code header");
    let meaning_t = ext_tbl.pages[0]
        .texts
        .iter()
        .find(|t| t.text.trim() == "Meaning")
        .expect("missing Meaning header");
    let code_col_w = meaning_t.bbox.x0 - code_t.bbox.x0;
    assert!(
        code_col_w > 20.0 && code_col_w < 516.0 * 0.22,
        "expected compact proportional Code column (< {:.1}pt), got {code_col_w:.1}pt (code_x0={:.1}, meaning_x0={:.1})",
        516.0 * 0.22,
        code_t.bbox.x0,
        meaning_t.bbox.x0
    );

    let styled_tbl_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "Styled Tables")[
  #table-clean(
    headers: ("Description", "ID"),
    rows: (("Text " * 36, text(size: 12pt, "12345678" * 4)),),
  )
  #v(10pt)
  #table-clean(
    headers: ("Description", text(size: 12pt, "12345678" * 4)),
    rows: (("Text " * 36, "ok"),),
  )
  #v(10pt)
  #table-clean(
    headers: ("Description", "ID"),
    rows: (("Text " * 36, [Ref: 12345678#strong[12345678]1234567812345678]),),
  )
  #v(10pt)
  #table-clean(
    headers: ("Description", "ID"),
    rows: (("Text " * 36, text(size: 12pt)[Ref: #("12345678" * 4)]),),
  )
  #v(10pt)
  #table-clean(
    headers: ("Code", "Policy"),
    rows: (("0", [Client's "fast" retry policy handles transient timeouts cleanly without manual work.]),),
  )
  #v(10pt)
  #table-clean(
    headers: ("Description", "Fallback"),
    rows: (
      ("Text " * 20, raw(block: true, "Ref: " + "12345678" * 4)),
      (none, stack(dir: ltr, [A B], [C D])),
    ),
  )
]
"##;
    assert_clean(
        styled_tbl_doc,
        "stage161 styled and fail-closed table-clean",
    );
    let comp_styled = compile_source(styled_tbl_doc, None).expect("compile styled_tbl_doc");
    assert!(
        comp_styled.warnings.is_empty(),
        "styled_tbl_doc Typst warnings: {:?}",
        comp_styled.warnings
    );
    let ext_styled = extract_document(&comp_styled.document, Some(&comp_styled.main_source));
    let s_code_t = ext_styled.pages[0]
        .texts
        .iter()
        .find(|t| t.text.trim() == "Code")
        .expect("missing Code header in styled_tbl_doc");
    let s_policy_t = ext_styled.pages[0]
        .texts
        .iter()
        .find(|t| t.text.trim() == "Policy")
        .expect("missing Policy header in styled_tbl_doc");
    let s_code_col_w = s_policy_t.bbox.x0 - s_code_t.bbox.x0;
    assert!(
        s_code_col_w > 20.0 && s_code_col_w < 516.0 * 0.25,
        "expected compact proportional Code column with smartquote (< {:.1}pt), got {s_code_col_w:.1}pt (code_x0={:.1}, policy_x0={:.1})",
        516.0 * 0.25,
        s_code_t.bbox.x0,
        s_policy_t.bbox.x0
    );

    // 3b. Multi-row #cols groups rows independently and preserves 1 page.
    let multi_row_cols = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Multi-Row Cols")[
  #slide(title: "Multi-Row Cols")[
    #cols(widths: (1fr, 1fr))[#card(id: "mr1")[A]][#card(id: "mr2")[B]][#card(id: "mr3")[#block(height: 165pt)[C]]][#card(id: "mr4")[D]]
  ]
]
"##;
    assert_clean(multi_row_cols, "stage161 multi-row cols");
    let comp_mr = compile_source(multi_row_cols, None).expect("compile multi_row_cols");
    assert!(
        comp_mr.warnings.is_empty(),
        "multi_row_cols warnings: {:?}",
        comp_mr.warnings
    );
    let ext_mr = extract_document(&comp_mr.document, Some(&comp_mr.main_source));
    assert_eq!(ext_mr.pages.len(), 1, "expected multi-row cols on 1 page");
    let find_mr = |id: &str| {
        ext_mr.pages[0]
            .containers
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("missing container {id}"))
    };
    let (mr1, mr2, mr3, mr4) = (
        find_mr("mr1"),
        find_mr("mr2"),
        find_mr("mr3"),
        find_mr("mr4"),
    );
    assert!(
        (mr1.bbox.y1 - mr2.bbox.y1).abs() < 0.5,
        "row 1 bottom mismatch: {} vs {}",
        mr1.bbox.y1,
        mr2.bbox.y1
    );
    assert!(
        (mr3.bbox.y1 - mr4.bbox.y1).abs() < 0.5,
        "row 2 bottom mismatch: {} vs {}",
        mr3.bbox.y1,
        mr4.bbox.y1
    );
    assert!(
        mr1.bbox.height() < mr3.bbox.height() - 80.0,
        "row 1 must stay compact independently of row 2: {} vs {}",
        mr1.bbox.height(),
        mr3.bbox.height()
    );

    // 3c. Nested brief grid inside stretched parent preserves equal inner heights.
    let nested_brief = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "Nested Brief")[
  #cols[#card[#grid(columns: 2)[#card(id: "na")[A]][#card(id: "nb")[B \ B \ B]]]][#card[C]]
]
"##;
    assert_clean(nested_brief, "stage161 nested brief grid");
    let comp_nb = compile_source(nested_brief, None).expect("compile nested_brief");
    assert!(
        comp_nb.warnings.is_empty(),
        "nested_brief warnings: {:?}",
        comp_nb.warnings
    );
    let ext_nb = extract_document(&comp_nb.document, Some(&comp_nb.main_source));
    let na = ext_nb.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "na")
        .expect("missing na");
    let nb = ext_nb.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "nb")
        .expect("missing nb");
    assert!(
        (na.bbox.y1 - nb.bbox.y1).abs() < 0.5,
        "nested brief inner bottom mismatch: {} vs {}",
        na.bbox.y1,
        nb.bbox.y1
    );

    // 4. #cover-slide with aside + 3 long highlights & hero #metric WCAG AA across all 4 themes.
    for theme in THEMES {
        let cover_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "{theme}", footer: "Cover Chips")[
  #cover-slide(
    kicker: "Seed Pitch",
    title: "Deterministic documents",
    subtitle: "Closed-world checks before export.",
    highlights: (
      (value: "1 workflow", label: "Write, check, approve, export"),
      (value: "6 teams", label: "Active pilots · illustrative"),
      (value: "18 months", label: "Planned runway"),
    ),
    aside: [Start with recurring reports and decks. Expand across every document a team ships.],
  )
  #slide(title: "Hero Contrast")[
    #cols(gutter: 18pt)[
      #metric("67%", label: "Pilot conversion rate", delta: "+12%", variant: "hero")
    ][
      #metric("$96k", label: "Annual recurring revenue", context-note: "Run-rate basis", variant: "hero")
    ]
  ]
]
"##
        );
        assert_clean(&cover_doc, &format!("stage161 cover+hero {theme}"));
        let comp_cov = compile_source(&cover_doc, None).expect("compile cover_doc");
        assert!(
            comp_cov.warnings.is_empty(),
            "cover_doc {theme} warnings: {:?}",
            comp_cov.warnings
        );
        let ext_cov = extract_document(&comp_cov.document, Some(&comp_cov.main_source));
        assert_eq!(
            ext_cov.pages.len(),
            2,
            "cover+hero {theme} expected 2 pages"
        );
    }

    // 5. #slide optical balance preserves OVERFLOW detection and stack([TOP], 1fr, [BOTTOM]).
    let overflow_slide = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Too Tall")[
    #block(width: 100%, height: 420pt)[Exceeds slide height.]
  ]
]
"##;
    let mut session = DocSession::new();
    let res_ov = session.eval(EvalRequest {
        code: String::from(overflow_slide),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(
        res_ov.exit_code,
        ExitCode::StrictLintFailure,
        "{}",
        res_ov.json
    );
    assert!(
        res_ov.json.to_string().contains("OVERFLOW"),
        "expected OVERFLOW error, got: {}",
        res_ov.json
    );

    let flex_slide = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Flex")[
  #slide(title: "Flex Stack")[
    #stack(gap: 8pt, [TOPITEM], 1fr, [BOTTOMITEM])
  ]
]
"##;
    assert_clean(flex_slide, "stage161 slide flex stack");
    let comp_fx = compile_source(flex_slide, None).expect("compile flex_slide");
    let ext_fx = extract_document(&comp_fx.document, Some(&comp_fx.main_source));
    let bottom = ext_fx.pages[0]
        .texts
        .iter()
        .find(|t| t.text.contains("BOTTOMITEM"))
        .expect("missing BOTTOMITEM");
    assert!(
        bottom.bbox.y0 > 350.0,
        "expected BOTTOMITEM pushed near slide bottom (> 350pt), got y0={:.1}",
        bottom.bbox.y0
    );
}

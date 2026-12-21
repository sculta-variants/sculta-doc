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

//! Stage 1 Week 2 integration tests for the Typst Frame-tree walker and all
//! 6 zero-ML deterministic lint checks (`OVERFLOW`, `COLLISION`, `CONTRAST`,
//! `TYPOGRAPHY`, `ALIGNMENT`, `ASSET_INTEGRITY`).

use std::process::Command;

use sculta_core::mcp::ExitCode;
use sculta_core::meta::{ScultaMeta, sidecar_path_for};
use sculta_core::proof::{RgbaImage, encode_png};
use sculta_doc::session::{DocSession, EvalRequest, InspectRequest};

fn write_test_png(path: &std::path::Path, width: u32, height: u32, rgba: [u8; 4]) {
    let img = RgbaImage::new_solid(width, height, rgba).expect("valid PNG image");
    let bytes = encode_png(&img).expect("PNG encoding");
    std::fs::write(path, bytes).expect("write test PNG");
}

#[test]
fn clean_light_and_dark_decks_pass_with_silent_envelope_and_rich_inspect() {
    let tmp = std::env::temp_dir().join("sculta_doc_week2_clean");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    write_test_png(&tmp.join("chart.png"), 320, 200, [37, 99, 235, 255]);

    for theme in ["slate-light", "slate-dark"] {
        let deck = format!(
            r##"
#import "@sculta/doc:0.1.0": *

#doc-setup(format: "deck-16x9", theme: "{theme}", min_font: 11pt)[
  #slide(title: "Theme & Asset Clean Check", kicker: "Stage 1")[
    #cols(gutter: 18pt, widths: (52%, 48%))[
      #card(id: "summary_card", title: "Architecture")[
        Deterministic Frame-tree checks verify geometry, WCAG contrast, typography, and assets.
        #v(8pt)
        #table-clean(
          id: "metrics_table",
          headers: ("Metric", "Target"),
          rows: (("Eval p50", "< 30ms"), ("Schema", "< 950 tok")),
        )
      ]
    ][
      #stack(gap: 12pt)[
        #metric("99.5%", label: "Deterministic accuracy", id: "kpi_acc")
        #figure-ref("chart.png", width: 180pt, caption: "Clean 144 DPI figure", id: "fig_chart")
      ]
    ]
  ]
]
"##
        );

        let pdf_path = tmp.join(format!("{theme}.pdf"));
        let mut session = DocSession::new();
        let res = session.eval(EvalRequest {
            code: deck,
            root_dir: Some(tmp.clone()),
            out: vec![pdf_path.display().to_string()],
            ..EvalRequest::default()
        });
        assert_eq!(
            res.exit_code,
            ExitCode::Success,
            "theme {theme} failed: {}",
            res.json
        );
        assert_eq!(res.json["ok"], true);
        assert_eq!(res.json["summary"]["errors"], 0);
        assert_eq!(res.json["summary"]["warnings"], 0);
        assert!(res.json.get("errors").is_none());
        assert!(res.json.get("warnings").is_none());

        let inspected = session.inspect(InspectRequest::default()).unwrap();
        assert_eq!(inspected["theme"], theme);
        assert_eq!(inspected["pages"], 1);
        assert!(!inspected["fonts"].as_array().unwrap().is_empty());
        let containers = inspected["page_details"][0]["containers"]
            .as_array()
            .unwrap();
        assert!(containers.iter().any(|c| c["id"] == "summary_card"));
        assert!(containers.iter().any(|c| c["id"] == "kpi_acc"));
        assert!(containers.iter().any(|c| c["id"] == "fig_chart"));
        assert!(
            containers
                .iter()
                .find(|c| c["id"] == "summary_card")
                .unwrap()["utilization_pct"]
                .as_f64()
                .unwrap()
                > 0.0
        );

        let meta = ScultaMeta::read_from_path(&sidecar_path_for(&pdf_path)).unwrap();
        assert!(meta.semantic_anchors.contains_key("summary_card"));
        assert!(meta.semantic_anchors.contains_key("kpi_acc"));
        assert!(meta.palette_tokens.contains_key("background"));
        assert!(meta.palette_tokens.contains_key("primary_ink"));
    }

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn all_four_themes_and_v1_5_visual_primitives_pass_cleanly() {
    for theme in [
        "slate-light",
        "slate-dark",
        "editorial-light",
        "midnight-dark",
    ] {
        let deck = format!(
            r##"
#import "@sculta/doc:0.1.0": *

#doc-setup(format: "deck-16x9", theme: "{theme}", footer: "Sculta-Doc v1.5", version: "1.5.0")[
  #cover-slide(
    kicker: "Stage 1.5",
    title: "Visual Craft & Reliability",
    subtitle: "Format-aware typography, balanced footers, and semantic primitives.",
    meta: "Independent Oracle Verified",
    id: "cover",
  )
  #slide(kicker: "Metrics", title: "Performance Snapshot", id: "metrics_slide")[
    #cols(gutter: 16pt, widths: (42%, 58%))[
      #stack(gap: 10pt)[
        #metric("214.5x", label: "Warm speedup vs Chrome", delta: "+329%", tone: "success", id: "m_speed")
        #card(title: "Theme Tokens", variant: "flat", accent: "accent", id: "flat_card")[
          Includes #badge("PASS", tone: "success"), #badge("WARN", tone: "warn"), and #badge("ERR", tone: "danger").
        ]
      ]
    ][
      #bar-chart(
        id: "latency_bars",
        title: "Compile + Proof Latency",
        items: (
          (label: "Sculta-Doc", value: 4.2, display: "4.2 ms", tone: "success"),
          (label: "python-pptx", value: 112.8, display: "112.8 ms", tone: "warn"),
          (label: "Chrome PDF+PNG", value: 898.8, display: "898.8 ms", tone: "danger"),
        ),
      )
    ]
  ]
  #slide(kicker: "Roadmap", title: "Execution & Table", id: "road_slide")[
    #timeline(
      id: "tl_main",
      items: (
        (date: "Week 1", title: "Core", detail: "4-tool MCP", tone: "accent"),
        (date: "Week 2", title: "Lint", detail: "Frame checks", tone: "accent_2"),
        (date: "Week 3", title: "Lock", detail: "OFL + sidecars", tone: "success"),
      ),
    )
    #v(10pt)
    #table-clean(
      id: "tbl_min",
      headers: ("Check", "Threshold", "Status"),
      rows: (("Oracle Pass", ">= 95%", "PASS"), ("Schema", "<= 950 tok", "PASS")),
      align: (left, right, right),
    )
  ]
]
"##
        );
        let mut session = DocSession::new();
        let res = session.eval(EvalRequest {
            code: deck,
            strict: true,
            ..EvalRequest::default()
        });
        assert_eq!(
            res.exit_code,
            ExitCode::Success,
            "theme {theme} failed: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["errors"], 0,
            "theme {theme} errors: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["warnings"], 0,
            "theme {theme} warnings: {}",
            res.json
        );
    }
}

#[test]
fn recipes_topic_cli_spec_and_escaped_dollar_warning_work() {
    let mut session = DocSession::new();
    let recipes = session
        .inspect(InspectRequest {
            topic: Some(String::from("recipes")),
            ..InspectRequest::default()
        })
        .unwrap();
    assert_eq!(recipes["topic"], "recipes");
    assert!(recipes["skeletons"]["deck-16x9"].is_string());

    let bin = env!("CARGO_BIN_EXE_sculta-doc");
    let spec_out = Command::new(bin)
        .args(["spec", "--topic", "recipes"])
        .output()
        .expect("run sculta-doc spec");
    assert_eq!(spec_out.status.code(), Some(0));
    let spec_json: serde_json::Value = serde_json::from_slice(&spec_out.stdout).unwrap();
    assert_eq!(spec_json["topic"], "recipes");

    let bad_dollar = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Funding")[
    #metric("\\$2.4M", label: "Seed ask", id: "ask_card")
  ]
]
"##;
    let res = session.eval(EvalRequest {
        code: String::from(bad_dollar),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::Success, "{}", res.json);
    assert!(
        res.json["warnings"].as_array().unwrap().iter().any(|w| {
            w["code"] == "TYPOGRAPHY"
                && w["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("backslash-escaped dollar")
        }),
        "expected literal \\$ TYPOGRAPHY warning, got: {}",
        res.json
    );
}

#[test]
fn figure_ref_contains_caption_descenders_at_large_text_sizes() {
    let tmp = std::env::temp_dir().join("sculta_doc_week2_figure_caption");
    std::fs::create_dir_all(&tmp).unwrap();
    write_test_png(&tmp.join("chart.png"), 512, 288, [37, 99, 235, 255]);

    for size in [22, 26] {
        let code = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter")[
  #set text({size}pt)
  #figure-ref("chart.png", width: 180pt, caption: "A proof with cropped glyphs.", id: "proof")
]
"##
        );
        let mut session = DocSession::new();
        let res = session.eval(EvalRequest {
            code,
            root_dir: Some(tmp.clone()),
            ..EvalRequest::default()
        });
        assert_eq!(res.exit_code, ExitCode::Success, "{size}pt: {}", res.json);
        let inspected = session.inspect(InspectRequest::default()).unwrap();
        let page = &inspected["page_details"][0];
        let figure = &page["containers"][0];
        let asset = &page["assets"][0];
        assert_eq!(figure["id"], "proof");
        assert_eq!(asset["container_id"], "proof");
        assert!(
            figure["bbox"][3].as_f64().unwrap()
                > asset["bbox"][3].as_f64().unwrap() + f64::from(size)
        );
    }

    std::fs::remove_dir_all(&tmp).unwrap();
}

#[test]
fn figure_ref_checks_sidecar_dpi_only_for_rasters() {
    let tmp = std::env::temp_dir().join("sculta_doc_week2_sidecar_dpi");
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(
        tmp.join("chart.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180"/></svg>"#,
    )
    .unwrap();
    write_test_png(&tmp.join("low.png"), 160, 90, [37, 99, 235, 255]);
    write_test_png(&tmp.join("high.png"), 480, 270, [37, 99, 235, 255]);

    for (path, format, warning_source) in [
        ("chart.svg", "svg", None),
        ("low.png", "png", Some("Raster image")),
        ("high.png", "png", Some("Sidecar intrinsic_px")),
    ] {
        let meta = serde_json::json!({
            "schema_version": "1.0",
            "producer": {
                "tool": "test",
                "version": "0.1.0",
                "source_sha256": sculta_core::meta::sha256_hex(path.as_bytes()),
            },
            "artifact_path": path,
            "format": format,
            "units": "pt",
            "bounds": {"width": 320, "height": 180, "intrinsic_px": [160, 90]},
        });
        std::fs::write(sidecar_path_for(&tmp.join(path)), meta.to_string()).unwrap();

        let code = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter")[
  #figure-ref("{path}", width: 180pt, id: "chart")
]
"##
        );
        let res = DocSession::new().eval(EvalRequest {
            code,
            root_dir: Some(tmp.clone()),
            ..EvalRequest::default()
        });
        assert_eq!(res.exit_code, ExitCode::Success, "{path}: {}", res.json);
        if let Some(source) = warning_source {
            let warnings = res.json["warnings"].as_array().unwrap();
            assert_eq!(warnings.len(), 1, "{path}: {}", res.json);
            let warning = &warnings[0];
            assert_eq!(warning["code"], "ASSET_INTEGRITY");
            assert_eq!(warning["target"], "chart");
            assert_eq!(warning["measured"], 64.0);
            assert!(warning["message"].as_str().unwrap().starts_with(source));
        } else {
            assert_eq!(res.json["summary"]["warnings"], 0, "{path}: {}", res.json);
        }
    }

    std::fs::remove_dir_all(&tmp).unwrap();
}

#[test]
fn container_and_page_overflow_trigger_rollback_and_attribution() {
    let mut session = DocSession::new();
    let clean = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Baseline")[#card(id: "baseline")[Healthy slide.]]
]
"##;
    assert_eq!(
        session
            .eval(EvalRequest {
                code: String::from(clean),
                ..EvalRequest::default()
            })
            .exit_code,
        ExitCode::Success
    );

    let container_overflow = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Overflow Test")[
    #card(id: "tiny_card", height: 28pt)[
      Line one inside tiny card \
      Line two spills past bottom \
      Line three overflows cleanly \
      Line four exceeds container \
      Line five guarantees overflow
    ]
  ]
]
"##;
    let res = session.eval(EvalRequest {
        code: String::from(container_overflow),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::StrictLintFailure);
    assert_eq!(res.json["strict_failed"], true);
    let errors = res.json["errors"].as_array().unwrap();
    assert!(
        errors
            .iter()
            .any(|e| e["code"] == "OVERFLOW" && e["target"] == "tiny_card"),
        "expected OVERFLOW on tiny_card, got: {}",
        res.json
    );
    // Strict CoW rollback preserved the prior valid document.
    assert_eq!(session.current_source(), clean);

    let trim_overflow = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Trim Overflow")[
    #place(dx: 880pt, dy: 200pt)[This text shoots straight past the right page edge.]
  ]
]
"##;
    let res2 = session.eval(EvalRequest {
        code: String::from(trim_overflow),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(res2.exit_code, ExitCode::StrictLintFailure);
    assert!(
        res2.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "OVERFLOW")
    );
}

#[test]
fn detects_text_text_and_text_image_collisions() {
    let tmp = std::env::temp_dir().join("sculta_doc_week2_collision");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    write_test_png(&tmp.join("box.png"), 200, 120, [255, 255, 255, 255]);

    let text_overlap = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Text Collision")[
    #place(dx: 100pt, dy: 120pt)[First overlapping text block]
    #place(dx: 110pt, dy: 122pt)[Second overlapping text block]
  ]
]
"##;
    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: String::from(text_overlap),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::StrictLintFailure);
    assert!(
        res.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "COLLISION"),
        "expected text-text COLLISION, got: {}",
        res.json
    );

    let text_over_image = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Image Collision")[
    #place(dx: 100pt, dy: 120pt)[#image("box.png", width: 200pt)]
    #place(dx: 120pt, dy: 150pt)[Text placed directly on top of image]
  ]
]
"##;
    let res2 = session.eval(EvalRequest {
        code: String::from(text_over_image),
        root_dir: Some(tmp.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(res2.exit_code, ExitCode::StrictLintFailure);
    assert!(
        res2.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "COLLISION"),
        "expected text-image COLLISION, got: {}",
        res2.json
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn detects_wcag_contrast_violations_on_light_and_dark_surfaces() {
    let mut session = DocSession::new();

    let low_light = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Low Contrast Light")[
    #card(id: "pale_card")[
      #text(fill: rgb("#d1d5db"))[Barely visible light gray text on white card]
    ]
  ]
]
"##;
    let res = session.eval(EvalRequest {
        code: String::from(low_light),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::StrictLintFailure);
    let contrast_err = res.json["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == "CONTRAST")
        .expect("expected CONTRAST error on pale_card");
    assert_eq!(contrast_err["target"], "pale_card");
    assert!(contrast_err["measured"].as_f64().unwrap() < 4.5);

    let low_dark = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-dark")[
  #slide(title: "Low Contrast Dark")[
    #card(id: "dim_card")[
      #text(fill: rgb("#334155"))[Dark slate text invisible on slate-dark surface]
    ]
  ]
]
"##;
    let res_dark = session.eval(EvalRequest {
        code: String::from(low_dark),
        ..EvalRequest::default()
    });
    assert_eq!(res_dark.exit_code, ExitCode::StrictLintFailure);
    assert!(
        res_dark.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "CONTRAST" && e["target"] == "dim_card")
    );
}

#[test]
fn detects_typography_alignment_and_asset_integrity_issues() {
    let mut session = DocSession::new();

    // 1. Sub-floor 8pt deck text -> warning; 5pt anti-gaming text -> error.
    let small_warn = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Small Font Warning")[
    #card(id: "small_card")[#text(size: 8pt)[Small deck caption below 11pt floor.]]
  ]
]
"##;
    let warn_res = session.eval(EvalRequest {
        code: String::from(small_warn),
        ..EvalRequest::default()
    });
    assert_eq!(warn_res.exit_code, ExitCode::Success);
    assert!(
        warn_res.json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "TYPOGRAPHY" && w["target"] == "small_card")
    );

    let tiny_err = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Micro Text Error")[
    #card(id: "micro_card")[#text(size: 5pt)[Unreadable micro text under 6pt.]]
  ]
]
"##;
    let err_res = session.eval(EvalRequest {
        code: String::from(tiny_err),
        ..EvalRequest::default()
    });
    assert_eq!(err_res.exit_code, ExitCode::StrictLintFailure);
    assert!(
        err_res.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "TYPOGRAPHY" && e["target"] == "micro_card")
    );

    // 2. Orphan trailing page -> TYPOGRAPHY warning.
    let orphan = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Main Slide")[#card[Detailed first slide content.]]
  #pagebreak()
  Trailing orphan line.
]
"##;
    let orphan_res = session.eval(EvalRequest {
        code: String::from(orphan),
        ..EvalRequest::default()
    });
    assert_eq!(orphan_res.exit_code, ExitCode::Success);
    assert!(
        orphan_res.json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "TYPOGRAPHY" && w["target"] == "page_2"),
        "expected orphan page TYPOGRAPHY warning, got: {}",
        orphan_res.json
    );

    // 3. 3pt horizontal alignment jitter between stacked cards -> ALIGNMENT warning.
    let jitter = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Alignment Drift")[
    #card(id: "card_top")[Aligned at left margin.]
    #v(12pt)
    #pad(left: 3pt)[#card(id: "card_jitter")[Shifted right by 3pt.]]
  ]
]
"##;
    let jitter_res = session.eval(EvalRequest {
        code: String::from(jitter),
        ..EvalRequest::default()
    });
    assert_eq!(jitter_res.exit_code, ExitCode::Success);
    let align_warn = jitter_res.json["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == "ALIGNMENT")
        .expect("expected ALIGNMENT warning");
    assert!((align_warn["measured"].as_f64().unwrap() - 3.0).abs() <= 0.2);

    // 4. Stretched aspect ratio + low effective DPI -> ASSET_INTEGRITY errors.
    let tmp = std::env::temp_dir().join("sculta_doc_week2_assets");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    write_test_png(&tmp.join("tiny_square.png"), 32, 32, [16, 185, 129, 255]);

    let bad_asset = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Asset Distortion & Low DPI")[
    #image("tiny_square.png", width: 200pt, height: 60pt, fit: "stretch")
  ]
]
"##;
    let asset_res = session.eval(EvalRequest {
        code: String::from(bad_asset),
        root_dir: Some(tmp.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(asset_res.exit_code, ExitCode::StrictLintFailure);
    let asset_errs: Vec<_> = asset_res.json["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["code"] == "ASSET_INTEGRITY")
        .collect();
    assert_eq!(
        asset_errs.len(),
        2,
        "expected both aspect distortion and <48 DPI ASSET_INTEGRITY errors: {}",
        asset_res.json
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn cli_exits_3_on_strict_lint_failure_and_0_with_no_strict() {
    let bin = env!("CARGO_BIN_EXE_sculta-doc");
    let tmp = std::env::temp_dir().join("sculta_doc_week2_cli_strict");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let overflow_typ = tmp.join("overflow.typ");
    std::fs::write(
        &overflow_typ,
        r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "CLI Strict Test")[
    #card(id: "cli_tiny", height: 24pt)[Line 1 \ Line 2 \ Line 3 \ Line 4]
  ]
]
"##,
    )
    .unwrap();

    let strict_out = Command::new(bin)
        .args(["eval", overflow_typ.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(strict_out.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&strict_out.stderr);
    assert!(stderr.contains("OVERFLOW"));
    assert!(stderr.contains("cli_tiny"));

    let nostrict_out = Command::new(bin)
        .args(["eval", "--no-strict", overflow_typ.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(nostrict_out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&nostrict_out.stdout);
    assert!(stdout.contains("OVERFLOW"));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn metric_long_value_and_delta_in_narrow_cols_and_cover_highlights_pass_cleanly() {
    let mut session = DocSession::new();
    let doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Seed Pitch")[
  #cover-slide(
    kicker: "Series A",
    title: "Deterministic Synthesis",
    subtitle: "Closed-world tooling verified by external oracles.",
    meta: "Sculta Team",
    highlights: ("200x faster", "20/20 oracle", "595 MCP tok"),
  )
  #slide(title: "Unit Economics")[
    #cols(gutter: 14pt)[
      #metric("95.8%", label: "Live oracle pass rate", delta: "+33.3 pts vs Chrome", tone: "success", id: "m1")
    ][
      #metric("$420K", label: "Annual recurring revenue", delta: "94% net retention", tone: "accent", id: "m2")
    ][
      #metric("4.8 ms", label: "Warm MCP render p50", delta: "200x vs Chrome", tone: "teal", id: "m3")
    ]
  ]
]
"##;
    let res = session.eval(EvalRequest {
        code: String::from(doc),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::Success, "{}", res.json);
    assert_eq!(res.json["summary"]["errors"], 0, "{}", res.json);
    assert_eq!(res.json["summary"]["warnings"], 0, "{}", res.json);

    // Verify cover-slide highlights (single-string normalized) + letter running footer pass cleanly on dark theme too.
    let dark_letter = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-dark", footer: "RFC-001 Protocol")[
  #cover-slide(
    kicker: "RFC",
    title: "Protocol Spec",
    subtitle: "Deterministic CoW delivery.",
    meta: "Core Team",
    highlights: ("Single highlight"),
  )
  #pagebreak()
  = Overview
  Inline `eval` and `inspect` tokens stay clean without loose padding.
  #pagebreak()
  = Rollback Semantics
  Strict exit codes `1` and `3` restore the prior CoW snapshot.
]
"##;
    let res_letter = session.eval(EvalRequest {
        code: String::from(dark_letter),
        ..EvalRequest::default()
    });
    assert_eq!(
        res_letter.exit_code,
        ExitCode::Success,
        "{}",
        res_letter.json
    );
    assert_eq!(
        res_letter.json["summary"]["errors"], 0,
        "{}",
        res_letter.json
    );
    assert_eq!(
        res_letter.json["summary"]["warnings"], 0,
        "{}",
        res_letter.json
    );
}

#[test]
fn slide_spill_reports_pt_overshoot_and_lists_multiple_escaped_dollars() {
    let mut session = DocSession::new();
    let spill = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Overflowing Deck Slide")[
    #card(height: 410pt)[Oversized body forcing spill onto page 2.]
  ]
]
"##;
    let res = session.eval(EvalRequest {
        code: String::from(spill),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::StrictLintFailure, "{}", res.json);
    let err = res.json["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == "OVERFLOW" && e["message"].as_str().unwrap().contains("spills"))
        .expect("expected slide spill OVERFLOW");
    let hint = err["hint"].as_str().unwrap();
    assert!(
        hint.contains("pt"),
        "expected pt overshoot hint, got: {hint}"
    );

    let dollars = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Quoted Dollar Signs")[
    #table-clean(
      headers: ("Plan", "Monthly", "Annual"),
      rows: (("Seed", "\$41k", "\$720,000"),),
    )
  ]
]
"##;
    let d_res = session.eval(EvalRequest {
        code: String::from(dollars),
        ..EvalRequest::default()
    });
    assert_eq!(d_res.exit_code, ExitCode::Success, "{}", d_res.json);
    let warn = d_res.json["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == "TYPOGRAPHY" && w["message"].as_str().unwrap().contains("backslash"))
        .expect("expected literal backslash warning");
    let msg = warn["message"].as_str().unwrap();
    assert!(msg.contains("41k") && msg.contains("720,000"), "got: {msg}");
}

#[test]
fn recipes_skeletons_all_compile_cleanly() {
    let recipes = sculta_doc::session::topic_reference("recipes");
    let skeletons = recipes["skeletons"].as_object().unwrap();
    let mut session = DocSession::new();
    for key in ["deck-16x9", "letter", "poster-a1"] {
        let code = skeletons[key].as_str().unwrap();
        let res = session.eval(EvalRequest {
            code: String::from(code),
            ..EvalRequest::default()
        });
        assert_eq!(
            res.exit_code,
            ExitCode::Success,
            "skeleton {key} failed: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["errors"], 0,
            "skeleton {key} errors: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["warnings"], 0,
            "skeleton {key} warnings: {}",
            res.json
        );
    }
}

#[test]
fn letter_a4_slides_cover_overflow_orphan_and_raw_edge_cases() {
    let mut session = DocSession::new();

    // Blocker 1a: one-page Letter #slide with footer.
    let letter_slide = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", footer: "Brief")[
  #slide(title: "Single Letter Slide")[Body text.]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(letter_slide),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // Blocker 1b: two-page A4 #slide document without footer.
    let a4_slides = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "a4")[
  #slide(title: "A4 Slide One")[First page body.]
  #slide(title: "A4 Slide Two")[Second page body.]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(a4_slides),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // Blocker 1c: flowing Letter doc with footer filling full 670pt usable body height.
    let letter_full_body = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", footer: "Brief")[
  #block(width: 100%, height: 670pt)[#place(bottom + left)[Bottom line gpyq]]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(letter_full_body),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // Multi-page Letter doc with min_font: 9pt keeps running footer inside safe margin.
    let letter_9pt_multipage = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", min_font: 9pt)[
  = Page One
  #card(title: "Overview")[First page body content keeping clear of the running footer.]
  #pagebreak()
  = Page Two
  #card(title: "Details")[Second page body content line one.]
  #card(title: "Notes")[Second page body content line two.]
  #card(title: "Summary")[Second page body content line three.]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(letter_9pt_multipage),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // Blocker 2: Letter doc with footer + single trailing orphan line still warns.
    let letter_orphan = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", footer: "RFC-001")[
  = Section One
  #card[Detailed first page content.]
  #pagebreak()
  Trailing orphan line.
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(letter_orphan),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert!(
        r.json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "TYPOGRAPHY"
                && w["target"] == "page_2"
                && w["message"].as_str().unwrap_or("").contains("nearly empty")),
        "expected nearly empty warning on page_2, got: {}",
        r.json
    );

    // 220pt subtitle on 2-column deck-16x9 #cover-slide fits cleanly with footer reserved.
    let cover_fits = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", footer: "Deck")[
  #cover-slide(
    kicker: "Deck",
    title: "Tall Cover",
    subtitle: block(height: 220pt)[Tall subtitle block fitting cleanly],
    highlights: ("A", "B"),
    meta: "Team",
  )
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(cover_fits),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 360pt subtitle on 2-column deck-16x9 #cover-slide overflows onto page 2 and fails OVERFLOW.
    let cover_overflow = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", footer: "Deck")[
  #cover-slide(
    kicker: "Deck",
    title: "Tall Cover",
    subtitle: block(height: 360pt)[Oversized subtitle block],
    highlights: ("A", "B"),
    meta: "Team",
  )
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(cover_overflow),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::StrictLintFailure, "{}", r.json);
    assert!(
        r.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "OVERFLOW"),
        "expected OVERFLOW error on tall cover-slide, got: {}",
        r.json
    );

    // Also-fix #1: Letter #slide spill overshoot excludes running footer.
    let letter_spill = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", footer: "Report")[
  #slide(title: "Spilling Letter Slide")[
    #card(height: 560pt)[Main body]
    #v(12pt)
    #card(height: 80pt)[Spilled card]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(letter_spill),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::StrictLintFailure, "{}", r.json);
    let spill_err = r.json["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == "OVERFLOW" && e["message"].as_str().unwrap_or("").contains("spills"))
        .expect("expected slide spill OVERFLOW");
    let hint = spill_err["hint"].as_str().unwrap();
    let pt_val: u32 = hint
        .split('~')
        .nth(1)
        .and_then(|s| s.split("pt").next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("failed to parse ~Npt from hint: {hint}"));
    assert!(
        (10..=250).contains(&pt_val),
        "expected overshoot 10..=250pt (excluding running footer), got {pt_val}pt in: {hint}"
    );

    // Also-fix #3: inline raw preserves HEAD 1.15em scale above deck/letter floors.
    let deck_raw = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Inline Raw Deck")[
    #text(size: 12pt)[Call `eval` cleanly.]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(deck_raw),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    let letter_raw = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter")[
  #text(size: 9.5pt)[Call `eval` cleanly.]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(letter_raw),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
}

#[test]
fn stage_1_5_2_deck_footer_reserved_without_stroke_collision() {
    let mut session = DocSession::new();

    // 355pt body fits cleanly above the reserved footer band.
    let fits = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", footer: "Reserved Footer")[
  #slide(kicker: "Deck", title: "Full Height Body")[
    #block(width: 100%, height: 355pt)[#place(bottom + left)[Bottom body text]]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(fits),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 385pt+ flowing body spills onto page 2 with OVERFLOW (~pt hint) and zero COLLISION against footer rule.
    let spills = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", footer: "Reserved Footer")[
  #slide(kicker: "Deck", title: "Overflowing Body")[
    #card(height: 320pt)[Main body]
    #v(12pt)
    #card(height: 80pt)[Spilling body text]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(spills),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::StrictLintFailure, "{}", r.json);
    let errors = r.json["errors"].as_array().unwrap();
    assert!(
        errors.iter().any(|e| {
            e["code"] == "OVERFLOW" && e["hint"].as_str().unwrap_or("").contains("pt")
        }),
        "expected OVERFLOW with ~pt hint, got: {}",
        r.json
    );
    assert!(
        !errors.iter().any(|e| e["code"] == "COLLISION"),
        "expected zero COLLISION errors against footer rule, got: {}",
        r.json
    );
}

#[test]
fn stage_1_5_2_visual_craft_primitives_pass_all_four_themes() {
    for theme in [
        "slate-light",
        "slate-dark",
        "editorial-light",
        "midnight-dark",
    ] {
        let deck = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "{theme}", footer: "Stage 1.5.2")[
  #cover-slide(
    kicker: "Seed Deck",
    tag: "v1.5.2",
    title: "Executive Design System",
    subtitle: "Full-canvas cover with structured highlights and reserved footers.",
    meta: "Sculta Team",
    highlights: (
      (value: "207x", label: "Faster warm render vs Chrome"),
      (value: "20/20", label: "Independent oracle pass"),
      (value: "0 ML", label: "Deterministic Frame lint"),
    ),
  )
  #cover-slide(
    kicker: "Aside Cover",
    title: "Custom Right Column",
    subtitle: "Supports custom aside content alongside compact chips.",
    highlights: ("Fast", "Strict"),
    aside: card(variant: "hero", accent: "accent", title: "Key Metric")[
      #metric("4.5 ms", label: "Warm eval p50", delta: "207x faster", variant: "hero")
    ],
  )
  #slide(kicker: "Comparison", title: "Highlighted Column & Hero Anchor")[
    #cols(gutter: 18pt, widths: (42fr, 58fr))[
      #stack(gap: 10pt)[
        #metric("$3.5M", label: "Seed ask", delta: "24 mo runway", variant: "hero")
        #callout(variant: "hero", title: "Why Now")[Zero-ML closed-world checks stop layout bugs before export.]
      ]
    ][
      #stack(gap: 10pt)[
        #table-clean(
          headers: ("Capability", "Sculta-Doc", "Chrome"),
          rows: (
            ("Latency", "4.5 ms", "926 ms"),
            ("Oracle", "20/20", "20/20"),
            ("Lint", "7 rules", "None"),
          ),
          align: (left, right, right),
          highlight-col: 1,
        )
        #timeline(items: (
          (date: "Q1", title: "Core", detail: "4-tool MCP", tone: "accent"),
          (date: "Q2", title: "Lint", detail: "Frame checks", tone: "accent_2"),
          (date: "Q3", title: "Craft", detail: "Hero primitives", tone: "success"),
          (date: "Q4", title: "Scale", detail: "Stage 2 suite", tone: "accent"),
        ))
      ]
    ]
  ]
]
"##
        );
        let mut session = DocSession::new();
        let res = session.eval(EvalRequest {
            code: deck,
            strict: true,
            ..EvalRequest::default()
        });
        assert_eq!(
            res.exit_code,
            ExitCode::Success,
            "theme {theme} failed: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["errors"], 0,
            "theme {theme} errors: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["warnings"], 0,
            "theme {theme} warnings: {}",
            res.json
        );

        let inspected = session.inspect(InspectRequest::default()).unwrap();
        let p1_ws = inspected["page_details"][0]["whitespace_ratio"]
            .as_f64()
            .unwrap();
        assert!(
            p1_ws >= 0.35,
            "theme {theme} cover whitespace_ratio {p1_ws} < 0.35"
        );
        let p3_ws = inspected["page_details"][2]["whitespace_ratio"]
            .as_f64()
            .unwrap();
        assert!(
            p3_ws >= 0.55,
            "theme {theme} slide 3 whitespace_ratio {p3_ws} < 0.55 (accented card fill leaked into occupancy)"
        );
    }

    // #doc-header on letter passes cleanly across light and editorial themes.
    for theme in ["slate-light", "editorial-light"] {
        let brief = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}", footer: "Technical RFC")[
  #doc-header(
    kicker: "RFC-001",
    title: "Closed-World Layout Protocol",
    subtitle: "Four tools, copy-on-write state, and deterministic exit codes.",
    meta: "Draft · 2026",
    tag: "v1.5.2",
  )
  == Overview
  Body prose flows cleanly below the editorial header.
  #table-clean(
    headers: ("Code", "Meaning", "Action"),
    rows: (("0", "Success", "Publish"), ("3", "Lint error", "Rollback")),
    highlight-col: 1,
  )
]
"##
        );
        let mut session = DocSession::new();
        let res = session.eval(EvalRequest {
            code: brief,
            strict: true,
            ..EvalRequest::default()
        });
        assert_eq!(
            res.exit_code,
            ExitCode::Success,
            "brief {theme} failed: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["errors"], 0,
            "brief {theme} errors: {}",
            res.json
        );
        assert_eq!(
            res.json["summary"]["warnings"], 0,
            "brief {theme} warnings: {}",
            res.json
        );
    }
}

#[test]
fn compile_errors_include_line_and_column_numbers() {
    let bad = "#import \"@sculta/doc:0.1.0\": *\n\
#doc-setup(format: \"deck-16x9\")[\n\
  #slide(title: \"Bad\")[\n\
    #table-clean(headers: (\"A\" \"B\"))\n\
  ]\n\
]\n";
    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: String::from(bad),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::EvalError, "{}", res.json);
    let errs = res.json["errors"].as_array().unwrap();
    assert!(
        errs.iter().any(|e| {
            let s = e.as_str().unwrap_or("");
            s.contains("line 4:") && s.contains("expected comma")
        }),
        "expected `line 4:` and `expected comma`, got: {}",
        res.json
    );
}

#[test]
fn recipes_payload_fits_under_3400_bytes() {
    let recipes = sculta_doc::session::topic_reference("recipes");
    let raw = serde_json::to_string(&recipes).unwrap();
    assert!(
        raw.len() <= 3400,
        "recipes JSON too large: {} bytes (max 3400)",
        raw.len()
    );
}

#[test]
fn stage_1_5_2_review_regressions_all_fixed() {
    let mut session = DocSession::new();

    // 1. poster-a1 #slide preserves footer; portrait #cover-slide renders aside; numeric/content highlights work.
    let poster_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "poster-a1")[
  #slide(title: "Title", footer: "MYFOOTER")[Body text on poster.]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(poster_doc),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let tmp = std::env::temp_dir().join("sculta_doc_v152_review_regs");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let poster_pdf = tmp.join("poster.pdf");
    let r_exp = session.eval(EvalRequest {
        code: String::from(poster_doc),
        out: vec![poster_pdf.display().to_string()],
        ..EvalRequest::default()
    });
    assert_eq!(r_exp.exit_code, ExitCode::Success, "{}", r_exp.json);
    let txt = Command::new("pdftotext")
        .arg(&poster_pdf)
        .arg("-")
        .output()
        .expect("pdftotext");
    assert!(
        String::from_utf8_lossy(&txt.stdout).contains("MYFOOTER"),
        "expected MYFOOTER in poster PDF text"
    );

    let portrait_aside = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter")[
  #cover-slide(title: "Portrait Aside", aside: card(title: "Note")[PORTRAIT_ASIDE_TOKEN])
]
"##;
    let aside_pdf = tmp.join("aside.pdf");
    let r = session.eval(EvalRequest {
        code: String::from(portrait_aside),
        out: vec![aside_pdf.display().to_string()],
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    let txt = Command::new("pdftotext")
        .arg(&aside_pdf)
        .arg("-")
        .output()
        .expect("pdftotext");
    assert!(
        String::from_utf8_lossy(&txt.stdout).contains("PORTRAIT_ASIDE_TOKEN"),
        "expected aside token in portrait cover PDF text"
    );
    let _ = std::fs::remove_dir_all(&tmp);

    for hl in [
        "highlights: 42",
        "highlights: ((value: [*x*], label: \"L\"),)",
    ] {
        let doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #cover-slide(title: "Highlights", {hl})
]
"##
        );
        let r = session.eval(EvalRequest {
            code: doc,
            ..EvalRequest::default()
        });
        assert_eq!(r.exit_code, ExitCode::Success, "{hl}: {}", r.json);
        assert_eq!(r.json["summary"]["errors"], 0, "{hl}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{hl}: {}", r.json);
    }

    // 2. Accented / descender title collisions across poster-a1, deck-16x9, deck-4x3, letter.
    let title_cases = [
        r##"#import "@sculta/doc:0.1.0": *
#doc-setup(format: "poster-a1")[#slide(title: "gpyq", subtitle: "all lines")[x]]"##,
        r##"#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[#slide(kicker: "Plan", title: "Énergie")[x]]"##,
        r##"#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-4x3")[#slide(kicker: "Plan", title: "Énergie")[x]]"##,
        r##"#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[#slide(title: "Typography", subtitle: "Über alles")[x]]"##,
        r##"#import "@sculta/doc:0.1.0": *
#doc-setup(format: "poster-a1")[#doc-header(title: "gpyq")]"##,
        r##"#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter")[#cover-slide(title: "Évaluation complète des systèmes typographiques avancés")]"##,
    ];
    for (idx, code) in title_cases.iter().enumerate() {
        let r = session.eval(EvalRequest {
            code: String::from(*code),
            ..EvalRequest::default()
        });
        assert_eq!(r.exit_code, ExitCode::Success, "case {idx}: {}", r.json);
        assert_eq!(r.json["summary"]["errors"], 0, "case {idx}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "case {idx}: {}", r.json);
    }

    // 3. Explicit short closing slide does not trigger orphan trailing-page warning.
    let closing = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", footer: "Deck")[
  #slide(title: "One")[Body content.]
  #slide(title: "Thank you")[Questions?]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(closing),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 4. Long 2-line footer and cover meta grow upward without overflowing safe margin.
    let long_footer = format!(
        "{} {} {} {}",
        "A".repeat(45),
        "B".repeat(45),
        "C".repeat(45),
        "D".repeat(45)
    );
    let long_doc = format!(
        r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #cover-slide(title: "Cover", meta: "{long_footer}")
  #slide(title: "Slide", footer: "{long_footer}")[Body.]
]
"##
    );
    let r = session.eval(EvalRequest {
        code: long_doc,
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 5. table-clean backwards compatibility: flat rows, missing-comma row, table.hline, headerless highlight.
    let table_cases = [
        r##"#table-clean(headers: ("A", "B"), rows: ("1", "2", "3", "4"))"##,
        r##"#table-clean(headers: ("A", "B"), rows: (("x", "y")))"##,
        r##"#table-clean(headers: ("A", "B"), rows: (("1", "2"), table.hline(), ("3", "4")), highlight-col: 1)"##,
        r##"#table-clean(columns: 2, rows: (("A", "B"), ("C", "D")), highlight-col: 1)"##,
    ];
    for theme in ["slate-light", "slate-dark"] {
        for (idx, tbl) in table_cases.iter().enumerate() {
            let doc = format!(
                r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "{theme}")[
  #slide(title: "Tables")[{tbl}]
]
"##
            );
            let r = session.eval(EvalRequest {
                code: doc,
                ..EvalRequest::default()
            });
            assert_eq!(
                r.exit_code,
                ExitCode::Success,
                "{theme} table {idx}: {}",
                r.json
            );
            assert_eq!(
                r.json["summary"]["errors"], 0,
                "{theme} table {idx}: {}",
                r.json
            );
            assert_eq!(
                r.json["summary"]["warnings"], 0,
                "{theme} table {idx}: {}",
                r.json
            );
        }
    }

    // 6. Hero containers with headings, bullets, nested tables, and metric(tone: "hero").
    for theme in ["slate-light", "editorial-light", "slate-dark"] {
        let hero_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}")[
  #card(variant: "hero")[
    = H1
    == H2
    === H3
    - Bullet item
    #table-clean(headers: ("A", "B"), rows: (("1", "2"),))
  ]
  #v(8pt)
  #callout(variant: "hero")[- Callout bullet]
  #v(8pt)
  #metric("10", label: "Metric", tone: "hero")
]
"##
        );
        let r = session.eval(EvalRequest {
            code: hero_doc,
            ..EvalRequest::default()
        });
        assert_eq!(r.exit_code, ExitCode::Success, "{theme}: {}", r.json);
        assert_eq!(r.json["summary"]["errors"], 0, "{theme}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{theme}: {}", r.json);
    }

    // 7. Stdlib context errors omit bare `lib.typ:` and guide users to `@sculta/doc:0.1.0`.
    let bad_metric = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Bad Metric")[#metric(4.5)]
]
"##;
    let r = session.eval(EvalRequest {
        code: String::from(bad_metric),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::EvalError, "{}", r.json);
    let err_msg = r.json["errors"][0].as_str().unwrap_or("");
    assert!(
        !err_msg.starts_with("lib.typ:"),
        "expected no bare lib.typ prefix, got: {err_msg}"
    );
    assert!(
        err_msg.contains("@sculta/doc:0.1.0"),
        "expected @sculta/doc:0.1.0 guidance, got: {err_msg}"
    );

    // 8. Stage 1.5.2 Re-verify 2 B1: accented/descender cover-slide, section-page, and slide spacing.
    let accent_bodies = [
        r##"#cover-slide(kicker: "Intro", title: "Équipe", subtitle: "Über alles")"##,
        r##"#cover-slide(tag: "v1", title: "Équipe", subtitle: "gpyq")"##,
        r##"#cover-slide(title: "Équipe", highlights: ("A",))"##,
        r##"#section-page(kicker: "Part 1", title: "Équipe", subtitle: "Über alles")"##,
        r##"#slide(kicker: "Plan", title: "Égpyq", subtitle: "Über alles")[x]"##,
    ];
    for fmt in ["deck-16x9", "poster-a1"] {
        for (idx, body) in accent_bodies.iter().enumerate() {
            let doc = format!(
                r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "{fmt}")[
  {body}
]
"##
            );
            let r = session.eval(EvalRequest {
                code: doc,
                ..EvalRequest::default()
            });
            assert_eq!(
                r.exit_code,
                ExitCode::Success,
                "{fmt} accent case {idx}: {}",
                r.json
            );
            assert_eq!(
                r.json["summary"]["errors"], 0,
                "{fmt} accent case {idx}: {}",
                r.json
            );
            assert_eq!(
                r.json["summary"]["warnings"], 0,
                "{fmt} accent case {idx}: {}",
                r.json
            );
        }
    }

    // 9. Stage 1.5.2 Re-verify 2 B2: hero-nested doc-header, vertical timeline, and nested stack restoration.
    for theme in [
        "slate-light",
        "editorial-light",
        "slate-dark",
        "midnight-dark",
    ] {
        let nested_hero = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}")[
  #card(variant: "hero")[
    #doc-header(kicker: "RFC", title: "Hero Header", subtitle: "Sub", tag: "v1")
    #timeline(items: ((date: "2026", title: "Outer Hero Step", detail: "d"),))
    #v(8pt)
    #card(variant: "panel")[
      #doc-header(kicker: "Inner", title: "Light Panel", subtitle: "Sub", tag: "v2")
      #timeline(items: ((date: "2027", title: "Panel Step", detail: "d"),))
    ]
    #v(8pt)
    #doc-header(kicker: "After", title: "Restored Hero", subtitle: "Sub", tag: "v3")
    #timeline(items: ((date: "2028", title: "Restored Hero Step", detail: "d"),))
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: nested_hero,
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "nested hero {theme}: {}",
            r.json
        );
        assert_eq!(
            r.json["summary"]["errors"], 0,
            "nested hero {theme}: {}",
            r.json
        );
        assert_eq!(
            r.json["summary"]["warnings"], 0,
            "nested hero {theme}: {}",
            r.json
        );
    }

    // 10. Stage 1.5.2 Re-verify 3 B3: #doc-header clears preceding paragraph/list descenders
    // while collapsing leading `above: 1.2em` at the top of a page.
    let doc_header_after_cases = [
        (
            "paragraph",
            "jumps.",
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  Preceding paragraph gpyq jumps.
  #doc-header(kicker: "RFC", title: "Header after text")
]
"##,
        ),
        (
            "list",
            "item",
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  - Bullet gpyq item
  #doc-header(kicker: "RFC", title: "Header after list")
]
"##,
        ),
    ];
    for (label, prev_needle, code) in doc_header_after_cases {
        let r = session.eval(EvalRequest {
            code: String::from(code),
            ..EvalRequest::default()
        });
        assert_eq!(r.exit_code, ExitCode::Success, "{label}: {}", r.json);
        assert_eq!(r.json["summary"]["errors"], 0, "{label}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{label}: {}", r.json);

        let compiled =
            sculta_doc::world::compile_source(code, None).expect("compile doc-header case");
        let extracted =
            sculta_doc::frame::extract_document(&compiled.document, Some(&compiled.main_source));
        let page = &extracted.pages[0];
        let prev_text = page
            .texts
            .iter()
            .find(|t| t.text.contains(prev_needle))
            .unwrap_or_else(|| panic!("{label}: missing text containing '{prev_needle}'"));
        let bar = page
            .shapes
            .iter()
            .filter(|s| {
                s.fill_rgba.is_some()
                    && (s.bbox.y1 - s.bbox.y0) <= 2.5
                    && (s.bbox.x1 - s.bbox.x0) > 200.0
            })
            .min_by(|a, b| a.bbox.y0.total_cmp(&b.bbox.y0))
            .unwrap_or_else(|| panic!("{label}: missing doc-header 2pt top bar"));
        assert!(
            bar.bbox.y0 >= prev_text.bbox.y1 + 4.0,
            "{label}: doc-header top bar y0 ({}) overlaps/crowds preceding text y1 ({})",
            bar.bbox.y0,
            prev_text.bbox.y1
        );
    }

    let top_header = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #doc-header(kicker: "RFC", title: "Top Header")
]
"##;
    let compiled =
        sculta_doc::world::compile_source(top_header, None).expect("compile top doc-header");
    let extracted =
        sculta_doc::frame::extract_document(&compiled.document, Some(&compiled.main_source));
    let top_bar = extracted.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            s.fill_rgba.is_some()
                && (s.bbox.y1 - s.bbox.y0) <= 2.5
                && (s.bbox.x1 - s.bbox.x0) > 200.0
        })
        .min_by(|a, b| a.bbox.y0.total_cmp(&b.bbox.y0))
        .expect("missing top doc-header 2pt bar");
    assert!(
        top_bar.bbox.y0 <= 49.0,
        "expected leading above: 1.2em to collapse at page top (<= 49pt), got y0={}",
        top_bar.bbox.y0
    );

    // 11. Stage 1.5.2 Re-verify 4: badge vertical padding clears the 96 dpi oracle's
    // 3px halo across sub-pixel offsets for both hero and non-hero badges.
    for theme in [
        "slate-light",
        "editorial-light",
        "slate-dark",
        "midnight-dark",
    ] {
        let sweep_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}")[
  #card(variant: "hero")[
    #std.grid(
      columns: (1fr, 1fr, 1fr),
      column-gutter: 10pt,
      row-gutter: 4pt,
      ..range(24).map(i => [
        #v(0.23pt * i)
        #badge("Q" + str(i), tone: "hero")
      ]),
    )
  ]
  #v(8pt)
  #std.grid(
    columns: (1fr, 1fr, 1fr),
    column-gutter: 10pt,
    row-gutter: 4pt,
    ..range(24).map(i => [
      #v(0.23pt * i)
      #badge("A" + str(i), tone: "accent")
    ]),
  )
]
"##
        );
        let r = session.eval(EvalRequest {
            code: sweep_doc,
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "badge sweep {theme}: {}",
            r.json
        );
        assert_eq!(
            r.json["summary"]["errors"], 0,
            "badge sweep {theme}: {}",
            r.json
        );
        assert_eq!(
            r.json["summary"]["warnings"], 0,
            "badge sweep {theme}: {}",
            r.json
        );
    }

    let single_hero_badge = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #card(variant: "hero")[
    #badge("Q0", tone: "hero")
  ]
]
"##;
    let compiled = sculta_doc::world::compile_source(single_hero_badge, None)
        .expect("compile single hero badge");
    let extracted =
        sculta_doc::frame::extract_document(&compiled.document, Some(&compiled.main_source));
    let page = &extracted.pages[0];
    let q0_text = page
        .texts
        .iter()
        .find(|t| t.text.contains("Q0"))
        .expect("missing Q0 text leaf");
    let text_h = q0_text.bbox.y1 - q0_text.bbox.y0;
    let pill = page
        .shapes
        .iter()
        .filter(|s| {
            s.bbox.x0 <= q0_text.bbox.x0
                && s.bbox.x1 >= q0_text.bbox.x1
                && s.bbox.y0 <= q0_text.bbox.y0
                && s.bbox.y1 >= q0_text.bbox.y1
                && (s.bbox.y1 - s.bbox.y0) < 30.0
                && (s.bbox.x1 - s.bbox.x0) < 80.0
        })
        .min_by(|a, b| (a.bbox.y1 - a.bbox.y0).total_cmp(&(b.bbox.y1 - b.bbox.y0)))
        .expect("missing Q0 pill shape enclosing text");
    let pill_h = pill.bbox.y1 - pill.bbox.y0;
    assert!(
        pill_h >= text_h + 6.5,
        "expected Q0 hero badge pill height ({pill_h:.2}pt) >= text height ({text_h:.2}pt) + 6.5pt (y: 4.5pt padding)"
    );
}

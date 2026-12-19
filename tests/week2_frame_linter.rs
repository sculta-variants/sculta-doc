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

#[test]
fn stage153_em_bbox_svg_floor_and_visual_craft_regressions() {
    let dir = std::env::temp_dir().join("sculta_doc_stage153_regressions");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create stage153 temp dir");
    let mut session = DocSession::new();

    // 1. Tight par(leading) triggers em_bbox COLLISION error; default 0.75em passes clean.
    let tight_leading = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #set par(leading: 0.20em)
  #box(width: 180pt)[
    First line with `eval` and `inspect` tokens wrapped cleanly onto another line with `rollback` and `tx` tokens for testing.
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: tight_leading.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected tight par(leading) COLLISION: {}",
        r.json
    );
    assert!(
        r.json["errors"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|d| d["code"] == "COLLISION")),
        "expected COLLISION error for tight leading: {}",
        r.json
    );

    let tight_stack = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #stack(gap: 0.5pt)[Alpha beta gamma delta][Epsilon zeta eta theta]
]
"##;
    let r = session.eval(EvalRequest {
        code: tight_stack.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected tight stack COLLISION: {}",
        r.json
    );
    assert!(
        r.json["errors"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|d| d["code"] == "COLLISION")),
        "expected COLLISION error for tight stack: {}",
        r.json
    );

    // 2. Inline #raw baseline fix (highlight) passes cleanly inside normal text & stack(gap: 6pt) on all 4 themes.
    for theme in [
        "slate-light",
        "editorial-light",
        "slate-dark",
        "midnight-dark",
    ] {
        let raw_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}")[
  #card(title: "Inline raw check")[
    #stack(gap: 6pt)[
      *Anchors:* #raw("sculta_bar"), #raw("chrome_bar")
    ][
      *Palette:* #raw("#ffffff / #0f172a / #1d4ed8") (WCAG AA)
    ][
      *Calls:* `eval`, `inspect`, `tx`, `export` — see `.sculta-meta.json`.
    ]
  ]
  #v(8pt)
  #card(variant: "hero", title: "Hero inline raw")[
    Inline #raw("status: final") stays legible inside hero cards.
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: raw_doc,
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "inline raw {theme}: {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "{theme}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{theme}: {}", r.json);
    }

    // 3. Embedded SVG FONT_SIZE_FLOOR catches downscaled SVG text & ignores <title>/<defs> text.
    let svg_path = dir.join("small_chart.svg");
    std::fs::write(
        &svg_path,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="270" viewBox="0 0 480 270">
  <title style="font-size:4px">TinyIgnored</title>
  <defs><g font-size="3"><text>DefIgnored</text></g></defs>
  <rect width="480" height="270" fill="#ffffff"/>
  <text x="24" y="40" font-size="15" fill="#0f172a">Sculta-Doc</text>
  <text x="24" y="80" font-size="15" fill="#0f172a">900 ms</text>
</svg>"##,
    )
    .expect("write small_chart.svg");

    let svg_narrow = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #figure-ref("small_chart.svg", width: 190pt, caption: "Scaled latency chart")
]
"##;
    let r = session.eval(EvalRequest {
        code: svg_narrow.to_owned(),
        root_dir: Some(dir.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected SVG TYPOGRAPHY error: {}",
        r.json
    );
    let svg_err = r.json["errors"]
        .as_array()
        .and_then(|arr| arr.iter().find(|d| d["code"] == "TYPOGRAPHY"))
        .expect("missing TYPOGRAPHY error for downscaled SVG");
    assert!(
        svg_err["hint"]
            .as_str()
            .is_some_and(|h| h.contains("Increase figure width to >=")),
        "expected minimum-width hint on SVG error: {svg_err}"
    );

    let svg_wide = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #figure-ref("small_chart.svg", width: 240pt, caption: "Readable latency chart")
]
"##;
    let r = session.eval(EvalRequest {
        code: svg_wide.to_owned(),
        root_dir: Some(dir.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::Success,
        "expected wide SVG clean pass: {}",
        r.json
    );
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // Confirm #figure-ref caption omits redundant "Figure 1:" prefix.
    let compiled_fig =
        sculta_doc::world::compile_source(svg_wide, Some(&dir)).expect("compile svg_wide");
    let extracted_fig = sculta_doc::frame::extract_document(
        &compiled_fig.document,
        Some(&compiled_fig.main_source),
    );
    let all_fig_text: String = extracted_fig.pages[0]
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        all_fig_text.contains("Readable latency chart") && !all_fig_text.contains("Figure 1"),
        "expected clean figure caption without 'Figure 1', got: {all_fig_text:?}"
    );

    // Also verify SVG transform="scale(0.5)" reduces effective font size cleanly.
    let scaled_svg_path = dir.join("group_scaled.svg");
    std::fs::write(
        &scaled_svg_path,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="270" viewBox="0 0 480 270">
  <rect width="480" height="270" fill="#ffffff"/>
  <g transform="scale(0.5)">
    <text x="24" y="40" style="font-size:18px" fill="#0f172a">ScaledLabel</text>
  </g>
</svg>"##,
    )
    .expect("write group_scaled.svg");
    let svg_group_scaled = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #figure-ref("group_scaled.svg", width: 240pt, caption: "Group scaled SVG")
]
"##;
    let r = session.eval(EvalRequest {
        code: svg_group_scaled.to_owned(),
        root_dir: Some(dir.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected group scale(0.5) SVG error: {}",
        r.json
    );

    // 4. Equal-height cards in #comparison, #timeline, and #grid; zero convergence warnings;
    // nested cards and multi-element cells remain valid.
    let equal_h_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Equal Height")[
  #slide(kicker: "Test", title: "Equal height cards")[
    #comparison(left-title: "Short", right-title: "Tall")[
      One short line.
    ][
      - Bullet one explains a longer constraint.
      - Bullet two adds a second detail that wraps.
      - Bullet three extends the right card further.
    ]
    #v(10pt)
    #grid(columns: 3, gutter: 12pt)[
      #card(title: "Card A", accent: "accent", id: "ga")[Short.]
    ][
      #card(title: "Card B", accent: "success", id: "gb")[Line one.\ Line two.\ Line three.]
    ][
      #card(title: "Card C", accent: "warn", id: "gc")[Two\ lines.]
    ]
    #v(10pt)
    #timeline(items: (
      (date: "Q1", title: "Short", detail: "One.", tone: "accent"),
      (date: "Q2", title: "Longer milestone", detail: "Detailed phase description across two lines.", tone: "success"),
      (date: "Q3", title: "GA", detail: "Ship.", tone: "neutral"),
    ))
  ]
  #slide(kicker: "Edge", title: "Multi-item & nested cells")[
    #grid(columns: 2, gutter: 12pt)[
      #metric("12", label: "Short cell")
      #v(8pt)
      #callout(tone: "info")[Stacked item stays natural.]
    ][
      #card(title: "Outer card")[
        #card(title: "Inner card", variant: "flat")[Nested card does not inherit stretch.]
      ]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: equal_h_doc.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::Success,
        "equal-height slide failed: {}",
        r.json
    );
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    let compiled_eq =
        sculta_doc::world::compile_source(equal_h_doc, Some(&dir)).expect("compile equal_h_doc");
    assert!(
        compiled_eq.warnings.is_empty(),
        "expected zero Typst warnings (no non-convergence), got: {:?}",
        compiled_eq.warnings
    );
    let extracted_eq =
        sculta_doc::frame::extract_document(&compiled_eq.document, Some(&compiled_eq.main_source));
    let p1 = &extracted_eq.pages[0];
    let ga = p1
        .containers
        .iter()
        .find(|c| c.id == "ga")
        .expect("missing ga");
    let gb = p1
        .containers
        .iter()
        .find(|c| c.id == "gb")
        .expect("missing gb");
    let gc = p1
        .containers
        .iter()
        .find(|c| c.id == "gc")
        .expect("missing gc");
    assert!(
        (ga.bbox.y1 - gb.bbox.y1).abs() < 0.5 && (gb.bbox.y1 - gc.bbox.y1).abs() < 0.5,
        "expected #grid cards aligned bottom: ga={} gb={} gc={}",
        ga.bbox.y1,
        gb.bbox.y1,
        gc.bbox.y1
    );

    // 5. Percentage #bar-chart auto-scales to 100% (so 55% fills ~55% of track, not 100%).
    let pct_chart_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Use of funds")[
    #bar-chart(
      title: "Allocation",
      items: (
        (label: "Engineering", value: 55, display: "55% · $1.93M", tone: "accent"),
        (label: "GTM", value: 25, display: "25% · $0.87M", tone: "success"),
        (label: "Ops", value: 20, display: "20% · $0.70M", tone: "neutral"),
      ),
    )
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: pct_chart_doc.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let compiled_pct =
        sculta_doc::world::compile_source(pct_chart_doc, None).expect("compile pct_chart_doc");
    let extracted_pct = sculta_doc::frame::extract_document(
        &compiled_pct.document,
        Some(&compiled_pct.main_source),
    );
    let tracks: Vec<_> = extracted_pct.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            let h = s.bbox.y1 - s.bbox.y0;
            let w = s.bbox.x1 - s.bbox.x0;
            (h - 15.0).abs() < 0.5 && w > 20.0 && s.fill_rgba.is_some()
        })
        .collect();
    assert!(
        tracks.len() >= 6,
        "expected track + bar shapes at height 15pt, found {}",
        tracks.len()
    );
    let max_track_w = tracks
        .iter()
        .map(|s| s.bbox.x1 - s.bbox.x0)
        .fold(0.0_f64, f64::max);
    let second_max_w = tracks
        .iter()
        .map(|s| s.bbox.x1 - s.bbox.x0)
        .filter(|&w| w < max_track_w - 5.0)
        .fold(0.0_f64, f64::max);
    let ratio = second_max_w / max_track_w;
    assert!(
        (ratio - 0.55).abs() < 0.03,
        "expected 55% bar ratio (~0.55), got {ratio:.3} ({second_max_w:.1} / {max_track_w:.1})"
    );

    // 6. Letter #grid(columns: 3) of #metric cards must not lock in Pass-1 deck-16x9 height (83.1pt).
    let letter_metrics_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "RFC")[
  #grid(columns: 3, gutter: 12pt)[
    #metric("0.6 ms", label: "Rollback p50", tone: "accent", id: "lm1")
  ][
    #metric("0 bytes", label: "Copied at begin", tone: "success", id: "lm2")
  ][
    #metric("8 gens", label: "Retention window", tone: "accent", id: "lm3")
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: letter_metrics_doc.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::Success,
        "letter metrics grid failed: {}",
        r.json
    );
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let compiled_lm = sculta_doc::world::compile_source(letter_metrics_doc, None)
        .expect("compile letter_metrics");
    assert!(
        compiled_lm.warnings.is_empty(),
        "expected zero Typst warnings on letter metrics grid, got: {:?}",
        compiled_lm.warnings
    );
    let extracted_lm =
        sculta_doc::frame::extract_document(&compiled_lm.document, Some(&compiled_lm.main_source));
    let lp1 = &extracted_lm.pages[0];
    let lm1 = lp1.containers.iter().find(|c| c.id == "lm1").expect("lm1");
    let lm2 = lp1.containers.iter().find(|c| c.id == "lm2").expect("lm2");
    let lm3 = lp1.containers.iter().find(|c| c.id == "lm3").expect("lm3");
    for c in [lm1, lm2, lm3] {
        let h = c.bbox.y1 - c.bbox.y0;
        assert!(
            h < 70.0,
            "expected letter metric {} height < 70pt (no Pass-1 deck height leak), got {h:.2}pt",
            c.id
        );
    }
    assert!(
        (lm1.bbox.y1 - lm2.bbox.y1).abs() < 0.5 && (lm2.bbox.y1 - lm3.bbox.y1).abs() < 0.5,
        "expected letter metrics aligned bottom: lm1={} lm2={} lm3={}",
        lm1.bbox.y1,
        lm2.bbox.y1,
        lm3.bbox.y1
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stage153_refine_pass1_audit_regressions() {
    let dir = std::env::temp_dir().join("sculta_doc_stage153_refine1");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create refine1 temp dir");
    let mut session = DocSession::new();

    // 1. Critic P1: 4 stacked #metrics beside #card on deck-16x9 stay 1 page & unstretched.
    let critic_p1 = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "G4")[
  #slide(kicker: "KPIs", title: "Stacked metrics beside card")[
    #grid(columns: 2)[
      #stack(gap: 8pt)[
        #metric("1", label: "One", id: "cm1")
        #metric("2", label: "Two", id: "cm2")
        #metric("3", label: "Three", id: "cm3")
        #metric("4", label: "Four", id: "cm4")
      ]
    ][
      #card(title: "Why now", id: "cc1")[
        - Point one explains the shift
        - Point two covers reliability
        - Point three describes velocity
        - Point four notes auditability
      ]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: critic_p1.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "critic P1: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(critic_p1, None).expect("compile critic P1");
    assert!(comp.warnings.is_empty(), "warnings: {:?}", comp.warnings);
    assert_eq!(comp.document.pages().len(), 1, "expected 1 page for g4");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let cm1 = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "cm1")
        .unwrap();
    let cc1 = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "cc1")
        .unwrap();
    assert!(
        cm1.bbox.height() < 90.0 && cm1.bbox.height() + 20.0 < cc1.bbox.height(),
        "expected stacked metric cm1 ({:.1}pt) unstretched vs card cc1 ({:.1}pt)",
        cm1.bbox.height(),
        cc1.bbox.height()
    );

    // 2. Challenger P2: #align(top)[#metric #metric] beside #card stays 1 page & unstretched.
    let chall_p2_wrap = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Repro A")[
  #slide(kicker: "KPIs", title: "Wrapped metrics beside tall card")[
    #grid(columns: 2)[
      #align(top)[
        #metric("$41K", label: "MRR", delta: "+18%", id: "wm1")
        #metric("38", label: "Design partners", id: "wm2")
      ]
    ][
      #card(title: "Why now", id: "wc1")[
        - Agents now write most decks
        - Linting needs a closed world
        - Buyers ask for audit trails
        - Chrome cannot roll back
        - Oracle parity is measurable
        - Seed closes this quarter
        - Pilot pipeline is full
        - Two design partners expanding
        - Zero overflow defects shipped
      ]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: chall_p2_wrap.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::Success,
        "challenger P2 wrap: {}",
        r.json
    );
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(chall_p2_wrap, None).expect("compile wrap");
    assert!(comp.warnings.is_empty(), "warnings: {:?}", comp.warnings);
    assert_eq!(comp.document.pages().len(), 1, "expected 1 page for wrap");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let wm2 = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "wm2")
        .unwrap();
    let wc1 = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "wc1")
        .unwrap();
    assert!(
        wm2.bbox.height() < 90.0 && wm2.bbox.height() + 40.0 < wc1.bbox.height(),
        "expected wrapped metric wm2 ({:.1}pt) unstretched vs card wc1 ({:.1}pt)",
        wm2.bbox.height(),
        wc1.bbox.height()
    );

    // 3. Critic P2 + Challenger P1: letter #v(400pt) #grid straddle and 24-card letter grid.
    let grid_straddle = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "editorial-light", footer: "Sweep")[
  #doc-header(kicker: "RFC", title: "Sweep brief", subtitle: "Scope.")
  #v(400pt)
  Paragraph before the grid.
  #grid(columns: 3)[#metric("12", label: "Pilots")][#metric("$1.9M", label: "Annual recurring revenue across all design partners", delta: "+12%")][#metric("38", label: "Partners")]
  #grid(columns: 2)[#card(title: "Left card")[#lorem(45)]][#card(title: "Right card", accent: "warn")[Short body.]]
  == After
  #lorem(40)
]
"##;
    let r = session.eval(EvalRequest {
        code: grid_straddle.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "grid straddle: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    let grid_24 = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "editorial-light", footer: "Grid24")[
  #grid(
    columns: 2,
    ..range(24).map(i => card(title: "Card " + str(i + 1))[#lorem(calc.rem(i, 6) * 8 + 10)]),
  )
]
"##;
    let r = session.eval(EvalRequest {
        code: grid_24.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "grid 24: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 4. Challenger P1: letter #v(420pt) #comparison straddle.
    let cmp_straddle = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "Cmp")[
  #doc-header(kicker: "RFC", title: "Comparison brief", subtitle: "Scope.")
  #v(420pt)
  Paragraph before.
  #comparison(left-title: "Before", right-title: "After")[#lorem(90)][- Short point one
  - Short point two]
  == After
  #lorem(40)
]
"##;
    let r = session.eval(EvalRequest {
        code: cmp_straddle.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "cmp straddle: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 5. Challenger P1: non-panel key/value grid inside std.grid(auto, 1fr) + 3-badge grid.
    let non_panel_grid = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Repro B")[
  #slide(kicker: "Spec", title: "Key/value grid and inline chip grid")[
    #grid(columns: 2, gutter: 8pt, row-gutter: 6pt)[*Owner:*][Platform team][*Status:*][In review][*Exit code:*][`3` on strict lint failure]
    #v(8pt)
    #grid(columns: 3, gutter: 6pt)[#badge("eval")][#badge("inspect", tone: "success")][#badge("export", tone: "warn")]
    #v(8pt)
    #std.grid(columns: (auto, 1fr), column-gutter: 14pt,
      grid(columns: 2, gutter: 8pt)[*p50*][4.5 ms][*p95*][8.4 ms],
      [Explanation paragraph that sits to the right of the small key/value grid and should have most of the slide width available to it.],
    )
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: non_panel_grid.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "non-panel grid: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(non_panel_grid, None).expect("compile non-panel");
    assert!(comp.warnings.is_empty(), "warnings: {:?}", comp.warnings);
    assert_eq!(
        comp.document.pages().len(),
        1,
        "expected 1 page for non-panel grid"
    );
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let export_badge = ext.pages[0]
        .texts
        .iter()
        .find(|t| t.text.contains("export"))
        .expect("missing export badge");
    assert!(
        export_badge.bbox.x0 < 300.0,
        "expected auto-width badge grid keeping 'export' compact (< 300pt), got x0={:.1}",
        export_badge.bbox.x0
    );

    // 6. Challenger P2: #bar-chart percent heuristic avoids clamping >100% and non-leading %.
    let bar_growth = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "YoY growth")[
    #bar-chart(title: "Growth", unit: "%", items: (
      (label: "A", value: 250),
      (label: "B", value: 120),
      (label: "C", value: 100),
    ))
  ]
]
"##;
    let comp = sculta_doc::world::compile_source(bar_growth, None).expect("compile bar_growth");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let mut widths: Vec<f64> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 15.0).abs() < 0.5 && s.bbox.width() > 20.0 && s.fill_rgba.is_some()
        })
        .map(|s| s.bbox.width())
        .collect();
    widths.sort_by(f64::total_cmp);
    widths.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    assert!(
        widths.len() >= 3,
        "expected 3 distinct bar widths for 250/120/100%, got {widths:?}"
    );
    let max_w = *widths.last().unwrap();
    assert!(
        (widths[0] / max_w - 0.40).abs() < 0.04,
        "expected 100/250 = 0.40, got {:.3} ({widths:?})",
        widths[0] / max_w
    );

    let bar_delta = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Latency")[
    #bar-chart(title: "Latency", items: (
      (label: "p50", value: 4.2, display: "4.2 ms (-12%)"),
      (label: "p95", value: 1.3, display: "1.3 ms (+5%)"),
    ))
  ]
]
"##;
    let comp = sculta_doc::world::compile_source(bar_delta, None).expect("compile bar_delta");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let mut dwidths: Vec<f64> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 15.0).abs() < 0.5 && s.bbox.width() > 20.0 && s.fill_rgba.is_some()
        })
        .map(|s| s.bbox.width())
        .collect();
    dwidths.sort_by(f64::total_cmp);
    dwidths.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    assert!(
        dwidths.len() >= 2,
        "expected 2 distinct bar widths for 4.2/1.3, got {dwidths:?}"
    );
    let dmax = *dwidths.last().unwrap();
    assert!(
        (dwidths[0] / dmax - (1.3 / 4.2)).abs() < 0.04,
        "expected 1.3/4.2 = {:.3}, got {:.3} ({dwidths:?})",
        1.3 / 4.2,
        dwidths[0] / dmax
    );

    // 7. Critic P2: text placed on a thick 14pt rounded border band triggers CONTRAST.
    let ring_band = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #place(top + left, dx: 20pt, dy: 20pt)[
    #rect(width: 400pt, height: 200pt, radius: 10pt, stroke: 14pt + rgb("#1e293b"))
  ]
  #place(top + left, dx: 80pt, dy: 16pt)[
    #text(size: 9pt, fill: rgb("#334155"))[BANDLABEL]
  ]
  #place(top + left, dx: 80pt, dy: 100pt)[
    #text(size: 9pt, fill: rgb("#0f172a"))[INTERIOR_OK]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: ring_band.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected CONTRAST on thick rounded border band: {}",
        r.json
    );
    let errs = r.json["errors"].as_array().unwrap();
    assert!(
        errs.iter().any(|e| e["code"] == "CONTRAST"
            && e["message"].as_str().unwrap_or("").contains("BANDLABEL")),
        "expected CONTRAST error on BANDLABEL: {}",
        r.json
    );
    assert!(
        !errs.iter().any(|e| e["code"] == "CONTRAST"
            && e["message"].as_str().unwrap_or("").contains("INTERIOR_OK")),
        "did not expect CONTRAST error on INTERIOR_OK: {}",
        r.json
    );

    // 8. Critic P2: SVG root default font-size is 12 (not 16), CSS `font:` shorthand is parsed,
    // and <clipPath>/<mask> text is ignored.
    let svg_root_default = dir.join("root_default.svg");
    std::fs::write(
        &svg_root_default,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="120" viewBox="0 0 480 120">
  <rect width="480" height="120" fill="#ffffff"/>
  <text x="24" y="60" fill="#0f172a">DefaultRoot</text>
</svg>"##,
    )
    .unwrap();
    let svg_shorthand = dir.join("font_shorthand.svg");
    std::fs::write(
        &svg_shorthand,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="120" viewBox="0 0 480 120">
  <rect width="480" height="120" fill="#ffffff"/>
  <text x="24" y="60" style="font: italic bold 12px/1.4 sans-serif" fill="#0f172a">ShortHand</text>
</svg>"##,
    )
    .unwrap();
    let svg_clip_mask = dir.join("clip_mask.svg");
    std::fs::write(
        &svg_clip_mask,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="120" viewBox="0 0 480 120">
  <clipPath id="c"><text font-size="4">ClipIgnored</text></clipPath>
  <mask id="m"><text font-size="4">MaskIgnored</text></mask>
  <rect width="480" height="120" fill="#ffffff"/>
  <text x="24" y="60" font-size="16" fill="#0f172a">VisibleLabel</text>
</svg>"##,
    )
    .unwrap();
    for name in ["root_default.svg", "font_shorthand.svg"] {
        let doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #figure-ref("{name}", width: 240pt, caption: "Probe")
]
"##
        );
        let r = session.eval(EvalRequest {
            code: doc,
            root_dir: Some(dir.clone()),
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::StrictLintFailure,
            "{name} should fail TYPOGRAPHY: {}",
            r.json
        );
        assert!(
            r.json["errors"]
                .as_array()
                .is_some_and(|arr| arr.iter().any(|d| d["code"] == "TYPOGRAPHY")),
            "{name} missing TYPOGRAPHY: {}",
            r.json
        );
    }
    let clip_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #figure-ref("clip_mask.svg", width: 240pt, caption: "Clip mask probe")
]
"##;
    let r = session.eval(EvalRequest {
        code: clip_doc.to_owned(),
        root_dir: Some(dir.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "clip/mask SVG: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stage153_refine_pass2_audit_regressions() {
    let dir = std::env::temp_dir().join("sculta_doc_stage153_refine2");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create refine2 temp dir");
    let mut session = DocSession::new();

    // 1. Critic v2 P2-A: non-content #stack spacings (10pt, 1fr) stay spacing, not literal text.
    let stack_spacing = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Spacing")[
  #slide(title: "Stack spacing")[
    #stack(gap: 6pt, 10pt, [AFTERLEN])
    #stack(gap: 8pt, [TOPITEM], 1fr, [BOTTOMITEM])
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: stack_spacing.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "stack spacing: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(stack_spacing, None).expect("compile stack");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let all_text: String = ext.pages[0]
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !all_text.contains("10pt") && !all_text.contains("1fr"),
        "expected no literal '10pt'/'1fr' in rendered stack text, got: {all_text:?}"
    );
    let bottom = ext.pages[0]
        .texts
        .iter()
        .find(|t| t.text.contains("BOTTOMITEM"))
        .expect("missing BOTTOMITEM");
    assert!(
        bottom.bbox.y0 > 350.0,
        "expected BOTTOMITEM pushed near slide bottom (> 350pt) by 1fr, got y0={:.1}",
        bottom.bbox.y0
    );

    // 2. Critic v2 P2-B: std.grid.cell(colspan: 2) preserved in #grid (default and equal-height: false).
    for eh in ["auto", "false"] {
        let colspan_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Colspan")[
    #grid(
      columns: 2,
      equal-height: {eh},
      std.grid.cell(colspan: 2)[#card(title: "Wide", id: "wide")[Spans both columns.]],
      card(title: "A", id: "ca")[Short A.],
      card(title: "B", id: "cb")[Short B.],
    )
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: colspan_doc.clone(),
            ..EvalRequest::default()
        });
        assert_eq!(r.exit_code, ExitCode::Success, "colspan {eh}: {}", r.json);
        assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
        let comp = sculta_doc::world::compile_source(&colspan_doc, None).expect("compile colspan");
        let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
        let wide = ext.pages[0]
            .containers
            .iter()
            .find(|c| c.id == "wide")
            .expect("missing wide");
        let ca = ext.pages[0]
            .containers
            .iter()
            .find(|c| c.id == "ca")
            .expect("missing ca");
        assert!(
            wide.bbox.width() > 600.0,
            "colspan {eh}: expected wide > 600pt, got {:.1}",
            wide.bbox.width()
        );
        assert!(
            ca.bbox.y0 > wide.bbox.y1,
            "colspan {eh}: expected ca below wide ({:.1} > {:.1})",
            ca.bbox.y0,
            wide.bbox.y1
        );
        assert!(
            ca.bbox.height() < 90.0,
            "colspan {eh}: expected ca unstretched (< 90pt), got {:.1}",
            ca.bbox.height()
        );
    }

    // 3. Challenger v2 N1: tall #comparison on letter stays 2 pages (no page-1 jump) and matches equal-height: false.
    let tall_cmp = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "Cmp")[
  #doc-header(kicker: "RFC", title: "Comparison brief", subtitle: "Scope.")
  #lorem(40)

  #comparison(left-title: "Before", right-title: "After")[#lorem(250)][- Short point one
  - Short point two]

  == After
  #lorem(40)
]
"##;
    let r = session.eval(EvalRequest {
        code: tall_cmp.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "tall cmp: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    assert_eq!(
        r.json["metrics"]["pages"], 2,
        "expected tall comparison to break naturally across 2 pages, got {}",
        r.json["metrics"]["pages"]
    );
    for off in (300..=510).step_by(30) {
        let mk = |eh: &str| {
            format!(
                r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light", footer: "Cmp")[
  #doc-header(kicker: "RFC", title: "Comparison brief", subtitle: "Scope.")
  #v({off}pt)
  Paragraph before.
  #comparison(left-title: "Before", right-title: "After", equal-height: {eh})[#lorem(90)][- Short point one
  - Short point two]
  == After
  #lorem(40)
]
"##
            )
        };
        let ra = session.eval(EvalRequest {
            code: mk("auto"),
            ..EvalRequest::default()
        });
        let rf = session.eval(EvalRequest {
            code: mk("false"),
            ..EvalRequest::default()
        });
        assert_eq!(
            ra.exit_code,
            ExitCode::Success,
            "cmp sweep off={off}: {}",
            ra.json
        );
        assert_eq!(ra.json["summary"]["errors"], 0, "off={off}: {}", ra.json);
        assert_eq!(ra.json["summary"]["warnings"], 0, "off={off}: {}", ra.json);
        assert_eq!(
            ra.json["metrics"]["pages"], rf.json["metrics"]["pages"],
            "cmp sweep off={off} page count mismatch auto vs false"
        );
    }

    // 4. Challenger v2 N2: wrapper holding prose + single panel does not stretch.
    let prose_wrappers = [
        r##"#block[Intro paragraph that takes two lines of space before the panel appears.

#metric("38", label: "Design partners", id: "pm")]"##,
        r##"#align(top)[Intro paragraph that takes two lines of space before the panel appears.

#card(title: "Inline", id: "pm")[Body.]]"##,
        r##"#set text(size: 13pt)
Intro paragraph that takes two lines of space before the panel appears.

#metric("38", label: "Design partners", id: "pm")"##,
    ];
    for (idx, cell) in prose_wrappers.iter().enumerate() {
        let doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Prose and panel beside tall card")[
    #grid(columns: 2)[{cell}][
      #card(title: "Why now", id: "tall")[
        - Agents now write most decks
        - Linting needs a closed world
        - Buyers ask for audit trails
        - Chrome cannot roll back
        - Oracle parity is measurable
        - Seed closes this quarter
        - Pilot pipeline is full
        - Two design partners expanding
        - Zero overflow defects shipped
      ]
    ]
    #v(118pt)
    Closing line.
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: doc.clone(),
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "prose wrapper {idx}: {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "idx={idx}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "idx={idx}: {}", r.json);
        let comp = sculta_doc::world::compile_source(&doc, None).expect("compile prose wrapper");
        assert_eq!(
            comp.document.pages().len(),
            1,
            "prose wrapper {idx} spilled to >1 page"
        );
        let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
        let pm = ext.pages[0]
            .containers
            .iter()
            .find(|c| c.id == "pm")
            .expect("missing pm");
        assert!(
            pm.bbox.height() < 90.0,
            "prose wrapper {idx}: expected pm unstretched (< 90pt), got {:.1}",
            pm.bbox.height()
        );
    }

    // 5. Challenger v2 N3: panel row with compact non-panel cell keeps compact auto track (Repro A & B).
    let n3_a = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Probe")[
    #grid(columns: 3)[#card(title: "A")[#lorem(95)]][#card(title: "B")[#lorem(95)]][#badge("ok")]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: n3_a.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "N3-A: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    assert_eq!(r.json["metrics"]["pages"], 1, "expected 1 page for N3-A");

    let n3_b = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Probe")[
    #grid(columns: 2)[#card(title: "Outer")[#grid(columns: 3)[#card(title: "A")[#lorem(14)]][#card(title: "B")[#lorem(14)]][#badge("ok")]]][#card(title: "Side")[Short.]]
    Text right after the grid.
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: n3_b.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "N3-B: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(n3_b, None).expect("compile N3-B");
    assert!(
        comp.warnings.is_empty(),
        "N3-B warnings: {:?}",
        comp.warnings
    );
    assert_eq!(comp.document.pages().len(), 1, "expected 1 page for N3-B");

    // 6. Challenger v2 N4: 3-level nested #grid converges with 0 warnings.
    let n4 = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Probe")[
    #grid(columns: 2)[#card(title: "Outer L")[#grid(columns: 2)[#card(title: "L")[#grid(columns: 2)[#metric("1", label: "a")][#metric("2", label: "bb bbb bbbb bbbbb", delta: "+1")]]][#card(title: "R")[Short body text.]]]][#card(title: "Outer R")[Short body text.]]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: n4.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "N4: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(n4, None).expect("compile N4");
    assert!(comp.warnings.is_empty(), "N4 warnings: {:?}", comp.warnings);

    // 7. Challenger v2 N5: small/mismatched % bar-charts scale to data max; valid 55/25/20 keeps 100 scale.
    let bar_cases = [
        (
            "small_unit_pct",
            r#"#bar-chart(title: "Churn", unit: "%", items: ((label: "Q1", value: 2.4), (label: "Q2", value: 1.2), (label: "Q3", value: 0.8)))"#,
            vec![1.0_f64, 0.5, 1.0 / 3.0],
            true,
        ),
        (
            "mismatched_frac",
            r#"#bar-chart(title: "Share", items: ((label: "A", value: 0.55, display: "55%"), (label: "B", value: 0.25, display: "25%"), (label: "C", value: 0.20, display: "20%")))"#,
            vec![1.0_f64, 0.25 / 0.55, 0.20 / 0.55],
            true,
        ),
        (
            "mismatched_pct",
            r#"#bar-chart(title: "Rate", items: ((label: "A", value: 36, display: "9%"), (label: "B", value: 24, display: "6%"), (label: "C", value: 16, display: "4%")))"#,
            vec![1.0_f64, 24.0 / 36.0, 16.0 / 36.0],
            true,
        ),
        (
            "valid_pct",
            r#"#bar-chart(title: "Alloc", items: ((label: "A", value: 55, display: "55%"), (label: "B", value: 25, display: "25%"), (label: "C", value: 20, display: "20%")))"#,
            vec![0.55_f64, 0.25, 0.20],
            false,
        ),
    ];
    for (name, chart, expected, rel_to_max_bar) in bar_cases {
        let doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Bar")[{chart}]
]
"##
        );
        let comp = sculta_doc::world::compile_source(&doc, None).expect("compile bar case");
        let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
        let mut widths: Vec<f64> = ext.pages[0]
            .shapes
            .iter()
            .filter(|s| {
                (s.bbox.height() - 15.0).abs() < 0.5
                    && s.bbox.width() > 5.0
                    && s.fill_rgba.is_some()
            })
            .map(|s| s.bbox.width())
            .collect();
        widths.sort_by(|a, b| b.total_cmp(a));
        widths.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        let (denom, bars): (f64, Vec<f64>) = if rel_to_max_bar {
            assert!(
                widths.len() >= expected.len(),
                "{name}: expected >= {} widths, got {widths:?}",
                expected.len()
            );
            (widths[0], widths[..expected.len()].to_vec())
        } else {
            assert!(
                widths.len() > expected.len(),
                "{name}: expected track + {} bars, got {widths:?}",
                expected.len()
            );
            (widths[0], widths[1..=expected.len()].to_vec())
        };
        for (got_w, exp_r) in bars.iter().zip(expected.iter()) {
            let got_r = got_w / denom;
            assert!(
                (got_r - exp_r).abs() < 0.04,
                "{name}: expected ratio {exp_r:.3}, got {got_r:.3} (widths={widths:?})"
            );
        }
    }

    // 8. Critic v2 P3: CSS style cascade (later `font:` overrides earlier `font-size:`) & thick ring (<0.50 fill fraction).
    let svg_cascade = dir.join("cascade.svg");
    std::fs::write(
        &svg_cascade,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="120" viewBox="0 0 480 120">
  <rect width="480" height="120" fill="#ffffff"/>
  <text x="24" y="60" style="font-size: 24px; font: 12px sans-serif" fill="#0f172a">CascadeText</text>
</svg>"##,
    )
    .unwrap();
    let cascade_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #figure-ref("cascade.svg", width: 240pt, caption: "Cascade probe")
]
"##;
    let r = session.eval(EvalRequest {
        code: cascade_doc.to_owned(),
        root_dir: Some(dir.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected CSS cascade TYPOGRAPHY error: {}",
        r.json
    );
    assert!(
        r.json["errors"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|d| d["code"] == "TYPOGRAPHY")),
        "missing TYPOGRAPHY on CSS cascade SVG: {}",
        r.json
    );

    let thick_small_ring = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "slate-light")[
  #place(top + left, dx: 20pt, dy: 20pt)[
    #rect(width: 300pt, height: 160pt, radius: 10pt, stroke: 16pt + rgb("#1e293b"))
  ]
  #place(top + left, dx: 80pt, dy: 16pt)[
    #text(size: 9pt, fill: rgb("#334155"))[BAND16]
  ]
  #place(top + left, dx: 80pt, dy: 90pt)[
    #text(size: 9pt, fill: rgb("#0f172a"))[INTERIOR16]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: thick_small_ring.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected CONTRAST on thick 16pt band: {}",
        r.json
    );
    let errs = r.json["errors"].as_array().unwrap();
    assert!(
        errs.iter()
            .any(|e| e["code"] == "CONTRAST"
                && e["message"].as_str().unwrap_or("").contains("BAND16")),
        "expected CONTRAST on BAND16: {}",
        r.json
    );
    assert!(
        !errs.iter().any(|e| e["code"] == "CONTRAST"
            && e["message"].as_str().unwrap_or("").contains("INTERIOR16")),
        "did not expect CONTRAST FP on INTERIOR16: {}",
        r.json
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stage153_refine_pass3_audit_regressions() {
    let mut session = DocSession::new();

    // 1. Challenger v3 N6: #grid of #metric panels inside brief #comparison converges with 0 warnings.
    for fmt in ["letter", "a4"] {
        let cases = [
            (
                "equal_2",
                r##"#grid(columns: 2)[#metric("12", label: "Pilots")][#metric("38", label: "Partners")]"##,
            ),
            (
                "unequal_2",
                r##"#grid(columns: 2)[#metric("12", label: "Pilots")][#metric("$1.9M", label: "Annual recurring revenue across partners", delta: "+12%")]"##,
            ),
            (
                "grid_3",
                r##"#grid(columns: 3)[#metric("1", label: "A")][#metric("2", label: "B", delta: "+2")][#metric("3", label: "C")]"##,
            ),
            (
                "grid_2x2",
                r##"#grid(columns: 2)[#metric("1", label: "A")][#metric("2", label: "B")][#metric("3", label: "C")][#metric("4", label: "D")]"##,
            ),
            (
                "in_card",
                r##"#card(title: "KPIs")[#grid(columns: 2)[#metric("12", label: "Pilots")][#metric("38", label: "Partners", delta: "+4")]]"##,
            ),
        ];
        for (name, left) in cases {
            let doc = format!(
                r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "{fmt}", theme: "slate-light", footer: "Probe")[
  #doc-header(kicker: "RFC", title: "Probe", subtitle: "Scope.")
  #comparison(left-title: "Before", right-title: "After")[{left}][- One
  - Two]
  After text.
]
"##
            );
            let r = session.eval(EvalRequest {
                code: doc.clone(),
                ..EvalRequest::default()
            });
            assert_eq!(
                r.exit_code,
                ExitCode::Success,
                "N6 {fmt} {name}: {}",
                r.json
            );
            assert_eq!(
                r.json["summary"]["errors"], 0,
                "N6 {fmt} {name} errors: {}",
                r.json
            );
            assert_eq!(
                r.json["summary"]["warnings"], 0,
                "N6 {fmt} {name} warnings: {}",
                r.json
            );
            let comp = sculta_doc::world::compile_source(&doc, None).expect("compile N6");
            assert!(
                comp.warnings.is_empty(),
                "N6 {fmt} {name} Typst warnings: {:?}",
                comp.warnings
            );
        }
    }

    // 2. Challenger v3 N4: 4-level badge-leaf nested #grid converges with 0 warnings via static has_panel_row,
    // and 4-level all-card nested #grid converges with manual equal-height: false on L3/L4.
    let n4_4lvl = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "4-level grid")[
    #grid(columns: 2)[#card(title: "L1")[#grid(columns: 2)[#card(title: "L2")[#grid(columns: 2)[#card(title: "L3")[#grid(columns: 2)[#badge("a")][#badge("b")]]][#card(title: "S3")[t]]]][#card(title: "S2")[t]]]][#card(title: "S1")[t]]
  ]
]
"##;
    let n4_4lvl_optout = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "poster-a1", theme: "slate-light")[
  #grid(columns: 2)[#card(title: "L1")[#grid(columns: 2)[#card(title: "L2")[#grid(columns: 2, equal-height: false)[#card(title: "L3")[#grid(columns: 2, equal-height: false)[#card(title: "L4a")[x]][#card(title: "L4b")[y\ z]]]][#card(title: "S3")[t]]]][#card(title: "S2")[t]]]][#card(title: "S1")[t]]
]
"##;
    for (label, doc) in [
        ("4-level-badge", n4_4lvl),
        ("4-level-optout", n4_4lvl_optout),
    ] {
        let r = session.eval(EvalRequest {
            code: doc.to_owned(),
            ..EvalRequest::default()
        });
        assert_eq!(r.exit_code, ExitCode::Success, "{label}: {}", r.json);
        assert_eq!(r.json["summary"]["errors"], 0, "{label}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{label}: {}", r.json);
        let comp = sculta_doc::world::compile_source(doc, None).expect("compile nested");
        assert!(
            comp.warnings.is_empty(),
            "{label} Typst warnings: {:?}",
            comp.warnings
        );
    }

    // 3. Challenger v3 N2 residual: user context-helper with prose + metric, and #table-clean containing #metric,
    // stay unstretched; plain #let mycard(b) = card(...)[#b] still equalizes with sibling #card.
    let n2_ctx = r##"
#import "@sculta/doc:0.1.0": *
#let kpi(v, l) = context { [Intro paragraph that explains the metric below and takes up a couple of lines of vertical space in this cell before the panel appears.]; parbreak(); metric(v, label: l, id: "ctxm") }
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Context helper beside tall card")[
    #grid(columns: 2)[
      #kpi("38", "Design partners")
    ][
      #card(title: "Why now")[
        - Agents now write most decks
        - Linting needs a closed world
        - Buyers ask for audit trails
        - Chrome cannot roll back
        - Oracle parity is measurable
        - Seed closes this quarter
        - Pilot pipeline is full
        - Two design partners expanding
        - Zero overflow defects shipped
      ]
    ]
    #v(118pt)
    Closing line.
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: n2_ctx.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "N2 ctx: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(n2_ctx, None).expect("compile N2 ctx");
    assert_eq!(comp.document.pages().len(), 1, "expected 1 page for N2 ctx");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let ctxm = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "ctxm")
        .expect("missing ctxm");
    assert!(
        ctxm.bbox.height() < 90.0,
        "expected ctxm unstretched (< 90pt), got {:.1}",
        ctxm.bbox.height()
    );

    let n2_tbl = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Table with metric beside tall card")[
    #grid(columns: 2)[
      #table-clean(headers: ("K", "V"), rows: (("a", metric("38", label: "Partners", id: "tblm")),))
    ][
      #card(title: "Tall")[
        - Line one
        - Line two
        - Line three
        - Line four
        - Line five
      ]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: n2_tbl.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "N2 tbl: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(n2_tbl, None).expect("compile N2 tbl");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let tblm = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "tblm")
        .expect("missing tblm");
    assert!(
        tblm.bbox.height() < 90.0,
        "expected tblm unstretched (< 90pt), got {:.1}",
        tblm.bbox.height()
    );

    let n2_alias = r##"
#import "@sculta/doc:0.1.0": *
#let mycard(b) = card(title: "My", id: "myc")[#b]
#doc-setup(format: "deck-16x9", theme: "slate-light", footer: "Probe")[
  #slide(kicker: "Spec", title: "Aliased card still equalizes")[
    #grid(columns: 2)[
      #mycard[Short.]
    ][
      #card(title: "Tall", id: "tc")[Line one.\ Line two.\ Line three.\ Line four.]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: n2_alias.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "N2 alias: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(n2_alias, None).expect("compile N2 alias");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let myc = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "myc")
        .expect("missing myc");
    let tc = ext.pages[0]
        .containers
        .iter()
        .find(|c| c.id == "tc")
        .expect("missing tc");
    assert!(
        (myc.bbox.y1 - tc.bbox.y1).abs() < 0.5,
        "expected aliased #mycard bottom aligned with #tc: {} vs {}",
        myc.bbox.y1,
        tc.bbox.y1
    );
}

#[test]
fn stage154_raw_contrast_floor_and_visual_polish() {
    let dir = std::env::temp_dir().join("sculta_doc_stage154_polish");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create stage154 temp dir");
    let mut session = DocSession::new();
    let themes = [
        "slate-light",
        "slate-dark",
        "editorial-light",
        "midnight-dark",
    ];

    // 1. Fenced code with // comments, false, numbers passes AA across all 4 themes (bare + hero).
    for theme in themes {
        let code_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}")[
  ```json
  // comment line stays readable
  {{"ok": false, "strict_failed": true, "count": 42}}
  ```
  #v(8pt)
  #card(variant: "hero", title: "Hero Fenced Code")[
    ```typst
    // hero comment line
    #let enabled = false
    ```
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: code_doc,
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "fenced raw {theme}: {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "{theme}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{theme}: {}", r.json);
    }

    // 2. Inline #raw floor clamp across deck-16x9 (11pt), letter (9pt), poster-a1 (14pt),
    // plus wrapped inline #raw inside hero card/callout across all 4 themes.
    for (fmt, body_sz, floor_pt) in [
        ("deck-16x9", "11pt", 11.0_f64),
        ("letter", "9pt", 8.5_f64),
        ("poster-a1", "14pt", 14.0_f64),
    ] {
        let doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "{fmt}", theme: "slate-light", body_font: {body_sz})[
  Inline `ok` and `ALIGNMENT` stay above floor.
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
            "raw floor {fmt}: {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "{fmt}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{fmt}: {}", r.json);
        let min_pt = r.json["metrics"]["min_font_pt"].as_f64().unwrap();
        assert!(
            min_pt + 0.05 >= floor_pt,
            "{fmt}: expected min_font_pt >= {floor_pt}, got {min_pt}"
        );
    }
    for theme in themes {
        let hero_raw = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "{theme}")[
  #slide(title: "Hero Raw")[
    #card(variant: "hero", title: "Hero Card")[
      Call #raw("eval"), #raw("inspect"), #raw("tx"), and #raw("export") with #raw(".sculta-meta.json") sidecars cleanly wrapped across lines in narrow containers.
    ]
    #v(10pt)
    #callout(variant: "hero", title: "Hero Callout")[
      Strict mode rolls back #raw("strict: true") when exit code is #raw("3") or #raw("1").
    ]
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: hero_raw,
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "hero raw {theme}: {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "{theme}: {}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{theme}: {}", r.json);
    }

    // 3. #table-clean(highlight-col: 1) across all 4 themes (minimal & boxed, with & without headers).
    for theme in themes {
        for variant in ["minimal", "boxed"] {
            for with_hdr in [true, false] {
                let hdr = if with_hdr {
                    r#"headers: ("Metric", "Sculta", "Chrome"),"#
                } else {
                    "columns: 3,"
                };
                let doc = format!(
                    r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "letter", theme: "{theme}")[
  #table-clean({hdr} rows: (("p50", "4.8 ms", "926 ms"), ("Pass", "20/20", "20/20")), variant: "{variant}", highlight-col: 1)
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
                    "table {theme} {variant} hdr={with_hdr}: {}",
                    r.json
                );
                assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
                assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
            }
        }
    }

    // 4. Unified #bar-chart grid aligns tracks identically regardless of display width.
    let bar_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Aligned Bars")[
    #bar-chart(
      title: "Allocation",
      items: (
        (label: "Engineering", value: 55, display: "55% · $1.93M", tone: "accent"),
        (label: "GTM", value: 25, display: "25%", tone: "success"),
        (label: "Ops", value: 20, display: "20% · Ops", tone: "neutral"),
      ),
    )
  ]
]
"##;
    let comp = sculta_doc::world::compile_source(bar_doc, None).expect("compile aligned bar");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let mut widths: Vec<f64> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 15.0).abs() < 0.5 && s.bbox.width() > 20.0 && s.fill_rgba.is_some()
        })
        .map(|s| s.bbox.width())
        .collect();
    widths.sort_by(|a, b| b.total_cmp(a));
    assert!(widths.len() >= 6, "expected 3 tracks + 3 bars: {widths:?}");
    let track_w = widths[0];
    assert!(
        (widths[1] - track_w).abs() < 0.2 && (widths[2] - track_w).abs() < 0.2,
        "expected all 3 background tracks identical width: {widths:?}"
    );
    for (got, exp) in widths[3..6].iter().zip([0.55_f64, 0.25, 0.20]) {
        assert!(
            (got / track_w - exp).abs() < 0.03,
            "expected bar ratio {exp:.2}, got {:.3} (track={track_w:.1}, bar={got:.1})",
            got / track_w
        );
    }

    // 5. #figure-ref caption size stays at floor on decks (11pt) and tracks body_font on briefs/posters.
    let svg_path = dir.join("cap_probe.svg");
    std::fs::write(
        &svg_path,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="120" viewBox="0 0 400 120">
  <rect width="400" height="120" fill="#ffffff"/>
  <text x="20" y="65" font-size="16" fill="#0f172a">ReadableSVG</text>
</svg>"##,
    )
    .unwrap();
    for (fmt, body_arg, exp_cap_pt) in [
        ("deck-16x9", "", 11.0_f64),
        ("letter", "", 9.0_f64),
        ("letter", ", body_font: 9pt", 8.5_f64),
        ("poster-a1", "", 17.5_f64),
    ] {
        let doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "{fmt}", theme: "slate-light"{body_arg})[
  #figure-ref("cap_probe.svg", width: 320pt, caption: "CAP_TOKEN caption check")
]
"##
        );
        let r = session.eval(EvalRequest {
            code: doc.clone(),
            root_dir: Some(dir.clone()),
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "cap {fmt}{body_arg}: {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
        let comp = sculta_doc::world::compile_source(&doc, Some(&dir)).expect("compile cap");
        let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
        let cap_leaf = ext.pages[0]
            .texts
            .iter()
            .find(|t| t.text.contains("CAP_TOKEN"))
            .expect("missing CAP_TOKEN");
        assert!(
            (cap_leaf.font_size_pt - exp_cap_pt).abs() < 0.2,
            "{fmt}{body_arg}: expected caption {exp_cap_pt}pt, got {:.2}pt",
            cap_leaf.font_size_pt
        );
    }

    // 5b. Packed 2-slide deck keeps exact 2-page count (regression for Challenger B1).
    let packed_deck = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", body_font: 12pt)[
  #slide(title: "Packed Slide")[
    #cols(widths: (48fr, 52fr))[
      #stack(gap: 8pt)[
        #figure-ref("cap_probe.svg", width: 100%, height: 195pt, caption: "Figure 1 — Two-line caption check for packed slide budget.")
        #callout(tone: "info", title: "Sidecar Verification")[Schema 1.0 · 960×540 px · SHA verified]
      ]
    ][
      #card(title: "Right")[Body.]
    ]
  ]
  #slide(title: "Second Slide")[Follow-up content.]
]
"##;
    let r = session.eval(EvalRequest {
        code: packed_deck.to_owned(),
        root_dir: Some(dir.clone()),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "packed deck: {}", r.json);
    assert_eq!(r.json["metrics"]["pages"], 2, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 5c. Narrow #bar-chart wraps long display strings instead of collapsing every row's bar track.
    let narrow_bar = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Narrow Wrapped Bars")[
    #cols(widths: (40fr, 60fr))[
      #bar-chart(
        title: "Spend",
        items: (
          (label: "Compute", value: 80, display: "80% of total infrastructure spend across Q1 through Q4", tone: "accent"),
          (label: "Storage", value: 15, display: "15%", tone: "success"),
          (label: "Other", value: 5, display: "5%", tone: "neutral"),
        ),
      )
    ][
      #card(title: "Notes")[Long display wraps cleanly.]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: narrow_bar.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "narrow bar: {}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
    let comp = sculta_doc::world::compile_source(narrow_bar, None).expect("compile narrow bar");
    let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
    let mut narrow_tracks: Vec<f64> = ext.pages[0]
        .shapes
        .iter()
        .filter(|s| {
            (s.bbox.height() - 15.0).abs() < 0.5 && s.bbox.width() > 20.0 && s.fill_rgba.is_some()
        })
        .map(|s| s.bbox.width())
        .collect();
    narrow_tracks.sort_by(|a, b| b.total_cmp(a));
    assert!(
        narrow_tracks.len() >= 3,
        "expected 3 tracks in narrow bar chart: {narrow_tracks:?}"
    );
    let narrow_w = narrow_tracks[0];
    assert!(
        narrow_w >= 80.0
            && (narrow_tracks[1] - narrow_w).abs() < 0.2
            && (narrow_tracks[2] - narrow_w).abs() < 0.2,
        "expected aligned tracks >= 80pt, got {narrow_tracks:?}"
    );

    // 5c-nbsp. Non-breaking spaces (U+00A0 / U+202F) stay unbroken and never overprint bar tracks.
    for (v1, v2, v3) in [(30, 20, 10), (90, 40, 12)] {
        let nbsp_doc = format!(
            r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Regional latency")[
    #grid(columns: 4, equal-height: false)[
      #bar-chart(title: "Latency", max-val: 100, items: (
        (label: "Alpha", value: {v1}, display: "1\u{{00a0}}234\u{{00a0}}567\u{{00a0}}ms"),
        (label: "Beta", value: {v2}, display: "987\u{{202f}}654\u{{202f}}ms"),
        (label: "Gamma", value: {v3}, display: "12\u{{00a0}}345\u{{00a0}}ms"),
      ))
    ][#card(title: "B")[Body.]][#card(title: "C")[Body.]][#card(title: "D")[Body.]]
  ]
]
"##
        );
        let r = session.eval(EvalRequest {
            code: nbsp_doc.clone(),
            ..EvalRequest::default()
        });
        assert_eq!(
            r.exit_code,
            ExitCode::Success,
            "nbsp bar ({v1},{v2},{v3}): {}",
            r.json
        );
        assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
        assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);
        if v1 == 30 {
            let comp = sculta_doc::world::compile_source(&nbsp_doc, None).expect("compile nbsp");
            let ext = sculta_doc::frame::extract_document(&comp.document, Some(&comp.main_source));
            let max_track_x1 = ext.pages[0]
                .shapes
                .iter()
                .filter(|s| {
                    (s.bbox.height() - 15.0).abs() < 0.5
                        && s.bbox.width() > 20.0
                        && s.fill_rgba.is_some()
                })
                .map(|s| s.bbox.x1)
                .fold(0.0_f64, f64::max);
            let val_leaf = ext.pages[0]
                .texts
                .iter()
                .find(|t| t.text.contains("234"))
                .expect("missing NBSP value leaf");
            assert!(
                val_leaf.bbox.x0 >= max_track_x1 - 0.5,
                "NBSP value overprints track: val.x0={:.2}, max_track_x1={max_track_x1:.2}",
                val_leaf.bbox.x0
            );
        }
    }

    // 5d. Split #cols slide spill triggers OVERFLOW (regression for Challenger N1);
    // raw #cols after a fitting slide stays clean.
    let cols_spill = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Silent slide spill repro")[
    #cols(widths: (48fr, 52fr))[
      #stack(gap: 8pt)[
        #block(width: 100%, height: 300pt, fill: rgb("#e2e8f0"), radius: 4pt)
        #callout(tone: "info", title: "Title")[Callout body line that ends up orphaned on an extra physical page.]
      ]
    ][
      #card(title: "Right")[Right body.]
    ]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: cols_spill.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected cols spill OVERFLOW: {}",
        r.json
    );
    assert!(
        r.json["errors"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|e| {
                e["code"] == "OVERFLOW" && e["target"] == "slide #1" && e["location"]["page"] == 2
            })),
        "expected OVERFLOW targeting slide #1 on page 2, got: {}",
        r.json
    );

    let raw_cols_after = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(id: "s1")[#block(height: 330pt)[Fits.]]
  #cols(widths: (50fr, 50fr))[#card(title: "Left")[#block(height: 240pt)[Raw page 2 left.]]][#card(title: "Right")[#block(height: 240pt)[Raw page 2 right.]]]
]
"##;
    let r = session.eval(EvalRequest {
        code: raw_cols_after.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(r.exit_code, ExitCode::Success, "raw cols after: {}", r.json);
    assert_eq!(r.json["metrics"]["pages"], 2, "{}", r.json);
    assert_eq!(r.json["summary"]["errors"], 0, "{}", r.json);
    assert_eq!(r.json["summary"]["warnings"], 0, "{}", r.json);

    // 6. Horizontal container OVERFLOW emits horizontal repair guidance.
    let horiz = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Horizontal Overflow")[
    #box(width: 90pt)[#card(title: "N", id: "narrow")[SUPERLONGUNBROKENTOKEN]]
  ]
]
"##;
    let r = session.eval(EvalRequest {
        code: horiz.to_owned(),
        ..EvalRequest::default()
    });
    assert_eq!(
        r.exit_code,
        ExitCode::StrictLintFailure,
        "expected horiz OVERFLOW: {}",
        r.json
    );
    let hint = r.json["errors"]
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .find(|e| e["code"] == "OVERFLOW" && e["target"] == "narrow")
        })
        .and_then(|e| e["hint"].as_str())
        .unwrap_or("");
    assert!(
        hint.contains("overflows horizontally") && hint.contains("widen column"),
        "expected horizontal overflow hint, got: {hint:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

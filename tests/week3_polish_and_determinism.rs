//! Stage 1 Week 3 integration tests covering bundled OFL fonts, MCP `--root`
//! local `.typ`/asset containment, Option A `.sculta-meta.json` sidecars inside
//! `#figure-ref`, upgraded contrast sampling on complex backgrounds, and Option 1
//! version-locked `datetime` byte-identical determinism.

use std::collections::BTreeMap;
use std::process::Command;

use sculta_core::mcp::{ExitCode, McpBackend, handle_jsonrpc_value, validate_tool_suite};
use sculta_core::meta::{
    BoundsMeta, ProducerMeta, SCHEMA_VERSION, ScultaMeta, SemanticAnchor, VersionLockFile,
    lock_path_for, sha256_hex, sidecar_path_for,
};
use sculta_core::proof::{RgbaImage, compose_contact_sheet, decode_png, encode_png};
use sculta_doc::SCHEMA_TOKEN_BUDGET;
use sculta_doc::mcp::ScultaDocMcp;
use sculta_doc::render::{render_page_rgba, write_export};
use sculta_doc::session::{DocSession, EvalRequest, InspectRequest};
use sculta_doc::world::{compile_source, embedded_font_families};
use serde_json::json;

fn write_solid_png(path: &std::path::Path, width: u32, height: u32, rgba: [u8; 4]) {
    let img = RgbaImage::new_solid(width, height, rgba).expect("solid PNG dimensions");
    let bytes = encode_png(&img).expect("encode solid PNG");
    std::fs::write(path, bytes).expect("write PNG file");
}

fn write_split_png(
    path: &std::path::Path,
    width: u32,
    height: u32,
    top_fraction: f64,
    top_rgba: [u8; 4],
    bottom_rgba: [u8; 4],
) {
    let split_y = ((f64::from(height)) * top_fraction).round() as u32;
    let mut pixels = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height {
        let color = if y < split_y { top_rgba } else { bottom_rgba };
        for _ in 0..width {
            pixels.extend_from_slice(&color);
        }
    }
    let img = RgbaImage::from_premultiplied_rgba(width, height, &pixels).expect("valid RGBA image");
    let bytes = encode_png(&img).expect("encode split PNG");
    std::fs::write(path, bytes).expect("write split PNG file");
}

#[test]
fn bundled_ofl_open_fonts_power_default_stdlib_styles() {
    let families = embedded_font_families();
    assert!(families.iter().any(|f| f == "IBM Plex Sans"));
    assert!(families.iter().any(|f| f == "IBM Plex Serif"));
    assert!(families.iter().any(|f| f == "JetBrains Mono"));

    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: String::from(
            r##"
#import "@sculta/doc:0.1.0": *

#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Bundled Open Fonts")[
    #card(id: "font_card")[
      Default prose uses IBM Plex Sans while `sculta-doc finalize` renders in JetBrains Mono.
    ]
  ]
]
"##,
        ),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::Success, "{}", res.json);

    let info = session.inspect(InspectRequest::default()).expect("inspect");
    let used_fonts: Vec<String> = info["fonts"]
        .as_array()
        .expect("fonts array")
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    assert!(
        used_fonts.iter().any(|f| f == "IBM Plex Sans"),
        "expected IBM Plex Sans in used fonts: {used_fonts:?}"
    );
    assert!(
        used_fonts.iter().any(|f| f == "JetBrains Mono"),
        "expected JetBrains Mono in used fonts: {used_fonts:?}"
    );
}

#[test]
fn mcp_root_jail_allows_local_imports_and_blocks_escapes_and_network() {
    let base = std::env::temp_dir().join("sculta_doc_week3_root_jail");
    let _ = std::fs::remove_dir_all(&base);
    let workspace = base.join("workspace");
    let outside = base.join("outside");
    std::fs::create_dir_all(&workspace).expect("create workspace");
    std::fs::create_dir_all(&outside).expect("create outside");

    std::fs::write(
        workspace.join("helpers.typ"),
        r##"
#import "@sculta/doc:0.1.0": card
#let team-card(title, body) = card(id: "local_imported_card", title: title)[#body]
"##,
    )
    .expect("write helpers.typ");
    write_solid_png(&workspace.join("chart.png"), 320, 200, [29, 78, 216, 255]);

    std::fs::write(outside.join("secret.typ"), "#let leaked = \"nope\"")
        .expect("write outside typ");
    write_solid_png(&outside.join("secret.png"), 100, 100, [0, 0, 0, 255]);

    let mut mcp = ScultaDocMcp::with_root(Some(workspace.clone()));

    let good_deck = r##"
#import "@sculta/doc:0.1.0": *
#import "helpers.typ": team-card

#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Local Module Import")[
    #cols(gutter: 18pt, widths: (50%, 50%))[
      #team-card("Local Include")[Resolved cleanly inside --root workspace.]
    ][
      #figure-ref("chart.png", width: 220pt, caption: "Local PNG inside --root", id: "fig_local")
    ]
  ]
]
"##;

    let ok_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": good_deck } }
        }),
    )
    .expect("jsonrpc eval");
    assert_eq!(ok_resp["result"]["isError"], false, "{ok_resp}");

    let insp_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "inspect", "arguments": {} }
        }),
    )
    .expect("jsonrpc inspect");
    let insp_json: serde_json::Value = serde_json::from_str(
        insp_resp["result"]["content"][0]["text"]
            .as_str()
            .expect("inspect text"),
    )
    .expect("parse inspect JSON");
    assert!(insp_json["accessed_assets"]["helpers.typ"].is_string());
    assert!(insp_json["accessed_assets"]["chart.png"].is_string());

    // Traversal import outside --root must fail closed.
    let escape_import = r##"
#import "../outside/secret.typ": leaked
= #leaked
"##;
    let esc_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": escape_import } }
        }),
    )
    .expect("jsonrpc escape import");
    assert_eq!(esc_resp["result"]["isError"], true, "{esc_resp}");

    // Traversal image outside --root must fail closed.
    let escape_img = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[#slide(title: "Escape")[#figure-ref("../outside/secret.png")]]
"##;
    let esc_img_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": escape_img } }
        }),
    )
    .expect("jsonrpc escape img");
    assert_eq!(esc_img_resp["result"]["isError"], true, "{esc_img_resp}");

    // External @preview/* packages must fail closed with zero network fetch.
    let net_pkg = r##"
#import "@preview/cetz:0.2.0": canvas
= Forbidden Network Package
"##;
    let net_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": net_pkg } }
        }),
    )
    .expect("jsonrpc network block");
    assert_eq!(net_resp["result"]["isError"], true, "{net_resp}");
    assert!(
        net_resp["result"]["content"][0]["text"]
            .as_str()
            .expect("error text")
            .contains("closed-world")
    );

    // CLI bare filename (`sculta-doc eval deck.typ`) invoked inside workspace dir must resolve helpers.typ.
    let bin = env!("CARGO_BIN_EXE_sculta-doc");
    std::fs::write(workspace.join("deck.typ"), good_deck).expect("write bare deck.typ");
    let bare_status = Command::new(bin)
        .current_dir(&workspace)
        .args(["eval", "deck.typ"])
        .status()
        .expect("run cli bare filename");
    assert_eq!(bare_status.code(), Some(0));

    // Invalid --root passed to `mcp` returns standardized exit code 2.
    let bad_mcp = Command::new(bin)
        .args([
            "mcp",
            "--root",
            base.join("nonexistent_root").to_str().expect("utf8 path"),
        ])
        .status()
        .expect("run cli invalid mcp root");
    assert_eq!(bad_mcp.code(), Some(2));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn option_a_figure_ref_reads_and_validates_cross_tool_sidecars() {
    let tmp = std::env::temp_dir().join("sculta_doc_week3_sidecars");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create sidecar tmp dir");

    let svg_path = tmp.join("arch.svg");
    std::fs::write(
        &svg_path,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180" viewBox="0 0 320 180">
  <rect width="320" height="180" fill="#ffffff"/>
  <rect x="24" y="36" width="120" height="60" rx="8" fill="#eff6ff" stroke="#1d4ed8" stroke-width="2"/>
  <rect x="176" y="36" width="120" height="60" rx="8" fill="#eff6ff" stroke="#1d4ed8" stroke-width="2"/>
</svg>"##,
    )
    .expect("write arch.svg");

    let valid_meta = ScultaMeta {
        schema_version: String::from(SCHEMA_VERSION),
        producer: ProducerMeta {
            tool: String::from("sculta-2d"),
            version: String::from("0.1.0"),
            source_sha256: sha256_hex(b"arch_2d"),
        },
        artifact_path: String::from("arch.svg"),
        format: String::from("svg"),
        units: String::from("pt"),
        bounds: Some(BoundsMeta {
            width: 320.0,
            height: 180.0,
            intrinsic_px: None,
        }),
        semantic_anchors: BTreeMap::from([(
            String::from("ingress_gateway"),
            SemanticAnchor {
                bbox: [24.0, 36.0, 144.0, 96.0],
                center: Some([84.0, 66.0]),
                ports: BTreeMap::new(),
            },
        )]),
        palette_tokens: BTreeMap::from([
            (String::from("background"), String::from("#ffffff")),
            (String::from("primary_ink"), String::from("#0f172a")),
        ]),
        safe_zones: Vec::new(),
        timing_cues: Vec::new(),
        keepouts_3d: Vec::new(),
        document_version: None,
    };
    ScultaMeta::write_for_artifact(&svg_path, &valid_meta).expect("write arch sidecar");

    // 1. Clean light-theme deck reads sidecar silently and surfaces provenance in inspect().
    let clean_light = r##"
#import "@sculta/doc:0.1.0": *

#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Cross-Tool Option A Sidecar")[
    #figure-ref("arch.svg", width: 320pt, caption: "Architecture imported from Sculta-2D", id: "arch_fig")
  ]
]
"##;
    let mut session = DocSession::with_root(Some(tmp.clone()));
    let res = session.eval(EvalRequest {
        code: String::from(clean_light),
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::Success, "{}", res.json);
    assert_eq!(res.json["summary"]["errors"], 0);
    assert_eq!(res.json["summary"]["warnings"], 0);

    let inspected = session.inspect(InspectRequest::default()).expect("inspect");
    let sidecar_info = &inspected["page_details"][0]["assets"][0]["sidecar"];
    assert_eq!(sidecar_info["valid"], true);
    assert_eq!(sidecar_info["producer"]["tool"], "sculta-2d");
    assert_eq!(sidecar_info["anchors"][0], "ingress_gateway");

    // 2. Same white-background asset on `slate-dark` emits theme-clash warning.
    let dark_clash = clean_light.replace("slate-light", "slate-dark");
    let dark_res = session.eval(EvalRequest {
        code: dark_clash,
        ..EvalRequest::default()
    });
    assert_eq!(dark_res.exit_code, ExitCode::Success);
    let warnings = dark_res.json["warnings"].as_array().expect("warnings");
    assert!(
        warnings
            .iter()
            .any(|w| w["code"] == "ASSET_INTEGRITY" && w["target"] == "arch_fig"),
        "expected ASSET_INTEGRITY theme clash warning: {}",
        dark_res.json
    );

    // 3. Stretched SVG violating sidecar aspect bounds triggers ASSET_INTEGRITY error.
    let stretched = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Stretched Sidecar Asset")[
    #block(width: 100%, inset: (y: 4pt))[
      #metadata((sculta_container: true, role: "figure-ref", sculta_id: "bad_fit", asset_path: "arch.svg"))
      #image("arch.svg", width: 320pt, height: 60pt, fit: "stretch")
    ]
  ]
]
"##;
    let stretch_res = session.eval(EvalRequest {
        code: String::from(stretched),
        ..EvalRequest::default()
    });
    assert_eq!(stretch_res.exit_code, ExitCode::StrictLintFailure);
    assert!(
        stretch_res.json["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .any(|e| e["code"] == "ASSET_INTEGRITY" && e["target"] == "bad_fit")
    );

    // 4. Malformed sidecar triggers ASSET_INTEGRITY error and rolls back CoW state.
    let bad_svg = tmp.join("broken.svg");
    std::fs::copy(&svg_path, &bad_svg).expect("copy svg");
    std::fs::write(
        sidecar_path_for(&bad_svg),
        r#"{ "schema_version": "9.9", "broken": true }"#,
    )
    .expect("write malformed sidecar");
    let bad_doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Broken Sidecar")[
    #figure-ref("broken.svg", width: 300pt, id: "broken_fig")
  ]
]
"##;
    let bad_res = session.eval(EvalRequest {
        code: String::from(bad_doc),
        ..EvalRequest::default()
    });
    assert_eq!(bad_res.exit_code, ExitCode::StrictLintFailure);
    assert!(
        bad_res.json["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .any(|e| e["code"] == "ASSET_INTEGRITY" && e["target"] == "broken_fig")
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn contrast_checker_catches_gradients_mixed_png_svg_and_partial_overhang() {
    let tmp = std::env::temp_dir().join("sculta_doc_week3_contrast");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create contrast tmp dir");

    // 1. Linear gradient with white text reaching the bright white end -> CONTRAST error;
    //    dark-only gradient behind white text -> passes cleanly.
    let mut session = DocSession::with_root(Some(tmp.clone()));
    let bad_gradient = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Gradient Contrast Failure")[
    #box(width: 420pt, height: 60pt, inset: 12pt, fill: gradient.linear(rgb("#0f172a"), rgb("#ffffff")))[
      #text(fill: rgb("#ffffff"), size: 13pt)[White headline spanning straight into white end of gradient]
    ]
  ]
]
"##;
    let grad_fail = session.eval(EvalRequest {
        code: String::from(bad_gradient),
        ..EvalRequest::default()
    });
    assert_eq!(grad_fail.exit_code, ExitCode::StrictLintFailure);
    assert!(
        grad_fail.json["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .any(|e| e["code"] == "CONTRAST"),
        "expected CONTRAST on gradient, got: {}",
        grad_fail.json
    );

    let good_gradient = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Gradient Contrast Pass")[
    #box(width: 420pt, height: 60pt, inset: 12pt, fill: gradient.linear(rgb("#0f172a"), rgb("#1e293b")))[
      #text(fill: rgb("#ffffff"), size: 13pt)[White headline strictly over high-contrast dark slate band]
    ]
  ]
]
"##;
    let grad_ok = session.eval(EvalRequest {
        code: String::from(good_gradient),
        ..EvalRequest::default()
    });
    assert_eq!(grad_ok.exit_code, ExitCode::Success, "{}", grad_ok.json);

    // 2. 70% black + 30% white split PNG (mean RGB would falsely pass at ~8.4:1; p10 catches white band).
    write_split_png(
        &tmp.join("split_bg.png"),
        300,
        120,
        0.70,
        [0, 0, 0, 255],
        [255, 255, 255, 255],
    );
    let split_overlay = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Mixed PNG Contrast")[
    #place(dx: 80pt, dy: 140pt)[
      #box(width: 300pt, height: 120pt)[
        #image("split_bg.png", width: 300pt, height: 120pt)
        #place(top + left, dx: 20pt, dy: 70pt)[
          #text(fill: rgb("#ffffff"), size: 14pt)[Invisible lower white text over bright 30pct band]
        ]
      ]
    ]
  ]
]
"##;
    let split_fail = session.eval(EvalRequest {
        code: String::from(split_overlay),
        ..EvalRequest::default()
    });
    assert_eq!(split_fail.exit_code, ExitCode::StrictLintFailure);
    assert!(
        split_fail.json["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .any(|e| e["code"] == "CONTRAST"),
        "expected CONTRAST on 70/30 PNG via p10, got: {}",
        split_fail.json
    );

    // 3. White text over a bright white SVG image triggers CONTRAST.
    std::fs::write(
        tmp.join("bright.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="80" viewBox="0 0 240 80"><rect width="240" height="80" fill="#ffffff"/></svg>"##,
    )
    .expect("write bright.svg");
    let svg_overlay = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-dark")[
  #slide(title: "Bright SVG Contrast")[
    #box(width: 240pt, height: 80pt)[
      #image("bright.svg", width: 240pt, height: 80pt)
      #place(top + left, dx: 16pt, dy: 24pt)[
        #text(fill: rgb("#f8fafc"), size: 13pt)[Light text unreadable on white SVG]
      ]
    ]
  ]
]
"##;
    let svg_fail = session.eval(EvalRequest {
        code: String::from(svg_overlay),
        ..EvalRequest::default()
    });
    assert_eq!(svg_fail.exit_code, ExitCode::StrictLintFailure);
    assert!(
        svg_fail.json["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .any(|e| e["code"] == "CONTRAST"),
        "expected CONTRAST over bright SVG, got: {}",
        svg_fail.json
    );

    // 4. White text partially overhanging outside a narrow dark pill onto white page.
    let overhang = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Partial Box Overhang")[
    #place(dx: 80pt, dy: 150pt)[#rect(width: 90pt, height: 36pt, fill: rgb("#0f172a"))]
    #place(dx: 90pt, dy: 160pt)[#text(fill: rgb("#ffffff"), size: 13pt)[Text starts inside dark box and sticks onto white page]]
  ]
]
"##;
    let overhang_fail = session.eval(EvalRequest {
        code: String::from(overhang),
        ..EvalRequest::default()
    });
    assert_eq!(overhang_fail.exit_code, ExitCode::StrictLintFailure);
    assert!(
        overhang_fail.json["errors"]
            .as_array()
            .expect("errors")
            .iter()
            .any(|e| e["code"] == "CONTRAST"),
        "expected CONTRAST on partial dark-box overhang, got: {}",
        overhang_fail.json
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn version_locked_datetime_enforces_immutability_and_byte_identical_outputs() {
    let tmp = std::env::temp_dir().join("sculta_doc_week3_version_lock");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create lock tmp dir");

    std::fs::write(tmp.join("shared.typ"), "#let release_note = \"GA\"").expect("write shared.typ");

    // 1. Draft mode renders different dates cleanly when `--date` / `date` changes.
    let draft_src = r##"
#import "@sculta/doc:0.1.0": *
#import "shared.typ": release_note

#doc-setup(format: "deck-16x9", theme: "slate-light", version: "0.9.0", status: "draft")[
  #slide(title: "Mutable Draft Date")[
    #card(id: "draft_card")[
      Built on #datetime.today().display("[year]-[month]-[day]") (#release_note).
    ]
  ]
]
"##;
    let mut draft_session = DocSession::with_root(Some(tmp.clone()));
    let svg_d1 = tmp.join("draft_1.svg");
    let svg_d2 = tmp.join("draft_2.svg");
    assert_eq!(
        draft_session
            .eval(EvalRequest {
                code: String::from(draft_src),
                date: Some(String::from("2026-12-17")),
                out: vec![svg_d1.display().to_string()],
                ..EvalRequest::default()
            })
            .exit_code,
        ExitCode::Success
    );
    assert_eq!(
        draft_session
            .eval(EvalRequest {
                code: String::from(draft_src),
                date: Some(String::from("2026-12-18")),
                out: vec![svg_d2.display().to_string()],
                ..EvalRequest::default()
            })
            .exit_code,
        ExitCode::Success
    );
    assert_ne!(
        std::fs::read(&svg_d1).expect("read svg_d1"),
        std::fs::read(&svg_d2).expect("read svg_d2"),
        "draft dates should reflect changed day"
    );

    // 2. Final status without pinned date fails with REPRODUCIBILITY.
    let missing_date_final = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", version: "1.0.0", status: "final")[
  #slide(title: "Missing Date")[#card[Needs pinned date.]]
]
"##;
    let mut mcp = ScultaDocMcp::with_root(Some(tmp.clone()));
    let miss_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": missing_date_final } }
        }),
    )
    .expect("jsonrpc final missing date");
    assert_eq!(miss_resp["result"]["isError"], true);
    assert!(
        miss_resp["result"]["content"][0]["text"]
            .as_str()
            .expect("error payload")
            .contains("REPRODUCIBILITY")
    );

    // 3. Finalize 1.0.0 cleanly via MCP tx(action="finalize"), then verify byte-identical rebuilds.
    let final_src = r##"
#import "@sculta/doc:0.1.0": *
#import "shared.typ": release_note

#doc-setup(format: "deck-16x9", theme: "slate-light", version: "1.0.0", status: "final", date: "2026-12-17")[
  #slide(title: "Finalized Release")[
    #card(id: "final_card")[
      Version 1.0.0 (#release_note) locked on #datetime.today().display("[year]-[month]-[day]").
    ]
  ]
]
"##;
    let pdf_a = tmp.join("a.pdf");
    let svg_a = tmp.join("a.svg");
    let png_a = tmp.join("a.png");

    let eval_a = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": final_src } }
        }),
    )
    .expect("jsonrpc eval final");
    assert_eq!(eval_a["result"]["isError"], false, "{eval_a}");

    let fin_resp = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "tx", "arguments": { "action": "finalize" } }
        }),
    )
    .expect("jsonrpc finalize");
    assert_eq!(fin_resp["result"]["isError"], false, "{fin_resp}");
    let lock_path = tmp.join("sculta-doc.lock.json");
    assert!(lock_path.exists());
    let lock_loaded = VersionLockFile::read_from_path(&lock_path).expect("read sculta-doc lock");
    assert_eq!(lock_loaded.versions["1.0.0"].date, "2026-12-17");

    let exp_a = handle_jsonrpc_value(
        &mut mcp,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "export",
                "arguments": { "paths": [pdf_a.display().to_string(), svg_a.display().to_string(), png_a.display().to_string()] }
            }
        }),
    )
    .expect("jsonrpc export a");
    assert_eq!(exp_a["result"]["isError"], false, "{exp_a}");

    let meta_a = ScultaMeta::read_from_path(&sidecar_path_for(&pdf_a)).expect("read meta a");
    let dv = meta_a.document_version.expect("document_version present");
    assert_eq!(dv.version, "1.0.0");
    assert_eq!(dv.status, "final");
    assert_eq!(dv.date, "2026-12-17");
    assert!(dv.finalized);

    // Fresh MCP server with a totally different `date` eval argument must emit byte-identical outputs!
    let mut mcp_later = ScultaDocMcp::with_root(Some(tmp.clone()));
    let pdf_b = tmp.join("b.pdf");
    let svg_b = tmp.join("b.svg");
    let png_b = tmp.join("b.png");
    let eval_b = handle_jsonrpc_value(
        &mut mcp_later,
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "eval",
                "arguments": {
                    "code": final_src,
                    "date": "2029-08-15",
                    "out": [pdf_b.display().to_string(), svg_b.display().to_string(), png_b.display().to_string()]
                }
            }
        }),
    )
    .expect("jsonrpc eval later");
    assert_eq!(eval_b["result"]["isError"], false, "{eval_b}");

    assert_eq!(
        std::fs::read(&pdf_a).expect("pdf a"),
        std::fs::read(&pdf_b).expect("pdf b"),
        "finalized PDF must be 100% byte-identical across rebuilds"
    );
    assert_eq!(
        std::fs::read(&svg_a).expect("svg a"),
        std::fs::read(&svg_b).expect("svg b"),
        "finalized SVG must be 100% byte-identical across rebuilds"
    );
    assert_eq!(
        std::fs::read(&png_a).expect("png a"),
        std::fs::read(&png_b).expect("png b"),
        "finalized PNG must be 100% byte-identical across rebuilds"
    );

    // 4. Editing source OR referenced shared.typ without bumping version must be rejected with REPRODUCIBILITY.
    let edited_same_ver = final_src.replace("Locked on", "Modified on").replace(
        "Version 1.0.0 (#release_note) locked",
        "Version 1.0.0 (#release_note) edited",
    );
    let drift_resp = handle_jsonrpc_value(
        &mut mcp_later,
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": edited_same_ver } }
        }),
    )
    .expect("jsonrpc drift");
    assert_eq!(drift_resp["result"]["isError"], true);
    assert!(
        drift_resp["result"]["content"][0]["text"]
            .as_str()
            .expect("drift text")
            .contains("REPRODUCIBILITY")
    );

    // Switching back to status="draft" without bumping version is also rejected.
    let demote_same_ver = final_src.replace(r#"status: "final""#, r#"status: "draft""#);
    let demote_resp = handle_jsonrpc_value(
        &mut mcp_later,
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": demote_same_ver } }
        }),
    )
    .expect("jsonrpc demote");
    assert_eq!(demote_resp["result"]["isError"], true);

    // Mutating included shared.typ breaks finalized asset hash too.
    std::fs::write(tmp.join("shared.typ"), "#let release_note = \"HOTFIX\"")
        .expect("mutate shared.typ");
    let asset_drift = handle_jsonrpc_value(
        &mut mcp_later,
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": final_src } }
        }),
    )
    .expect("jsonrpc asset drift");
    assert_eq!(asset_drift["result"]["isError"], true);
    assert!(
        asset_drift["result"]["content"][0]["text"]
            .as_str()
            .expect("asset drift text")
            .contains("REPRODUCIBILITY")
    );

    // Bumping version to 1.0.1 draft unlocks edits cleanly.
    let bumped = final_src
        .replace(r#"version: "1.0.0""#, r#"version: "1.0.1""#)
        .replace(r#"status: "final""#, r#"status: "draft""#);
    let bump_resp = handle_jsonrpc_value(
        &mut mcp_later,
        json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "tools/call",
            "params": { "name": "eval", "arguments": { "code": bumped } }
        }),
    )
    .expect("jsonrpc bump");
    assert_eq!(bump_resp["result"]["isError"], false, "{bump_resp}");

    // 5. CLI `sculta-doc finalize` creates <file>.sculta-lock.json and guards future evals.
    let bin = env!("CARGO_BIN_EXE_sculta-doc");
    let cli_typ = tmp.join("cli_release.typ");
    std::fs::write(&cli_typ, final_src).expect("write cli_release.typ");
    let fin_status = Command::new(bin)
        .args(["finalize", cli_typ.to_str().expect("cli path")])
        .status()
        .expect("run cli finalize");
    assert_eq!(fin_status.code(), Some(0));
    assert!(lock_path_for(&cli_typ).exists());

    std::fs::write(
        &cli_typ,
        final_src.replace("Finalized Release", "Sneaky Edit"),
    )
    .expect("mutate cli_release.typ");
    let sneaky_status = Command::new(bin)
        .args(["eval", cli_typ.to_str().expect("cli path")])
        .status()
        .expect("run cli sneaky eval");
    assert_eq!(sneaky_status.code(), Some(3));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn six_slide_contact_sheet_grid_and_mcp_schema_token_audit() {
    let server = ScultaDocMcp::new();
    let tokens = validate_tool_suite(&server.tools(), SCHEMA_TOKEN_BUDGET).expect("token budget");
    assert!(tokens <= SCHEMA_TOKEN_BUDGET);

    let versioning_doc = DocSession::new()
        .inspect(InspectRequest {
            topic: Some(String::from("versioning")),
            ..InspectRequest::default()
        })
        .expect("inspect topic versioning");
    assert_eq!(versioning_doc["topic"], "versioning");

    let mut slides = String::from(
        "#import \"@sculta/doc:0.1.0\": *\n#doc-setup(format: \"deck-16x9\", theme: \"slate-light\")[\n",
    );
    for idx in 1..=6 {
        slides.push_str(&format!(
            r##"  #slide(title: "Slide {idx}", kicker: "Section {idx}")[
    #cols(gutter: 18pt, widths: (60%, 40%))[
      #card(id: "c_{idx}", title: "Key Finding {idx}")[
        Structured multi-line content block {idx} verifying deterministic Frame layout and 3x2 contact sheet rendering across six slides.
      ]
    ][
      #metric("{idx}0%", label: "Slide {idx} coverage", id: "m_{idx}")
    ]
  ]
"##
        ));
    }
    slides.push_str("]\n");

    let tmp = std::env::temp_dir().join("sculta_doc_week3_grid");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create grid tmp");
    let grid_png = tmp.join("six_up_grid.png");

    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: slides,
        out: vec![grid_png.display().to_string()],
        pages: Some(String::from("grid")),
        size: 1200,
        ..EvalRequest::default()
    });
    assert_eq!(res.exit_code, ExitCode::Success, "{}", res.json);
    assert_eq!(res.json["summary"]["errors"], 0, "{}", res.json);
    assert_eq!(res.json["summary"]["warnings"], 0, "{}", res.json);
    assert_eq!(res.inline_pngs.len(), 1);

    let img = decode_png(&res.inline_pngs[0]).expect("decode contact sheet png");
    // 3 columns x 2 rows of 16:9 slides -> clearly landscape and well-populated.
    assert!(img.width > img.height, "{}x{}", img.width, img.height);
    assert!(img.width >= 900);
    let meta = ScultaMeta::read_from_path(&sidecar_path_for(&grid_png)).expect("read grid meta");
    assert_eq!(
        meta.semantic_anchors["page_4"].bbox,
        [16.0, 257.0, 416.0, 482.0]
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn portrait_contact_sheet_sidecar_matches_rendered_page_and_container_pixels() {
    let source = r##"
#set page(width: 612pt, height: 792pt, margin: 50pt)
#block(width: 250pt, height: 130pt, fill: rgb("#cd3122"))[
  #metadata((sculta_container: true, sculta_id: "red", role: "card"))
]
#set page(width: 450pt, height: 900pt, margin: 80pt)
#v(100pt)
#block(width: 125pt, height: 90pt, fill: rgb("#2265be"))[
  #metadata((sculta_container: true, sculta_id: "blue", role: "card"))
]
"##;
    let doc = compile_source(source, None)
        .expect("compile two portrait pages")
        .document;
    assert_eq!(doc.pages().len(), 2);
    let dir = std::env::temp_dir().join(format!("sculta_doc_portrait_grid_{}", std::process::id()));
    let path = dir.join("portrait-grid.png");
    let export = write_export(&doc, None, source, &path, Some("grid"), 1200, true)
        .expect("export portrait grid");
    let image = decode_png(&export.inline_png.expect("inline grid")).expect("decode grid");
    let meta = ScultaMeta::read_from_path(&sidecar_path_for(&path)).expect("read grid sidecar");

    let pages = [
        render_page_rgba(&doc, 0, 600).expect("render first page"),
        render_page_rgba(&doc, 1, 600).expect("render second page"),
    ];
    let original = compose_contact_sheet(&pages, 2, 16, [241, 245, 249, 255])
        .expect("compose shared contact sheet");
    assert!(
        image == original,
        "grid composition differs from the shared compositor"
    );
    assert_eq!([image.width, image.height], [976, 632]);
    assert_eq!(meta.schema_version, SCHEMA_VERSION);
    assert_eq!(meta.units, "px");
    assert_eq!(
        meta.bounds.expect("sheet bounds"),
        BoundsMeta {
            width: 976.0,
            height: 632.0,
            intrinsic_px: Some([976, 632]),
        }
    );
    let anchors = meta.semantic_anchors;
    assert_eq!(anchors["page_1"].bbox, [16.0, 16.0, 480.0, 616.0]);
    assert_eq!(anchors["page_2"].bbox, [578.0, 16.0, 878.0, 616.0]);
    assert_eq!(anchors["page_2"].center, Some([728.0, 316.0]));

    // The tagged blocks are solid colors, so their pixel extents can be found in the PNG.
    for (id, color) in [("red", [205, 49, 34, 255]), ("blue", [34, 101, 190, 255])] {
        let mut extent = [image.width, image.height, 0, 0];
        for (index, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
            if *pixel == color {
                let x = index as u32 % image.width;
                let y = index as u32 / image.width;
                extent = [
                    extent[0].min(x),
                    extent[1].min(y),
                    extent[2].max(x + 1),
                    extent[3].max(y + 1),
                ];
            }
        }
        assert!(
            extent[0] < extent[2] && extent[1] < extent[3],
            "{id} block missing from PNG"
        );
        let anchor = &anchors[id];
        for (actual, expected) in anchor.bbox.into_iter().zip(extent) {
            assert!(
                (actual - f64::from(expected)).abs() <= 1.0,
                "{id}: {actual} vs. {expected}"
            );
        }
        let center = [
            f64::from(extent[0] + extent[2]) / 2.0,
            f64::from(extent[1] + extent[3]) / 2.0,
        ];
        for (actual, expected) in anchor
            .center
            .expect("anchor center")
            .into_iter()
            .zip(center)
        {
            assert!(
                (actual - expected).abs() <= 1.0,
                "{id}: {actual} vs. {expected}"
            );
        }
    }

    let single_path = dir.join("single.png");
    write_export(&doc, None, source, &single_path, Some("1"), 600, true)
        .expect("export single page");
    let single_meta =
        ScultaMeta::read_from_path(&sidecar_path_for(&single_path)).expect("read single meta");
    assert_eq!(single_meta.units, "pt");
    assert_eq!(
        single_meta.semantic_anchors["page_1"].bbox,
        [0.0, 0.0, 612.0, 792.0]
    );
    assert_eq!(
        single_meta.bounds.expect("single bounds").intrinsic_px,
        Some([464, 600])
    );

    let repeat_path = dir.join("repeated-page.png");
    write_export(&doc, None, source, &repeat_path, Some("2,2"), 1200, true)
        .expect("export repeated page");
    let repeat_meta = ScultaMeta::read_from_path(&sidecar_path_for(&repeat_path))
        .expect("read repeated-page sidecar");
    assert_eq!(repeat_meta.units, "px");
    assert_eq!(repeat_meta.semantic_anchors.len(), 2);
    assert_eq!(
        repeat_meta.semantic_anchors["page_2"].bbox,
        [16.0, 16.0, 316.0, 616.0]
    );
    let [x, y] = repeat_meta.semantic_anchors["blue"]
        .center
        .expect("repeat center");
    let [grid_x, grid_y] = anchors["blue"].center.expect("grid center");
    assert!((grid_x - x - 562.0).abs() < 1e-9);
    assert_eq!(grid_y, y);

    let _ = std::fs::remove_dir_all(&dir);
}

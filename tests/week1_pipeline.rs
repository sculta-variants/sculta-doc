//! End-to-end Stage 1 Week 1 pipeline integration tests.

use std::process::Command;

use sculta_core::mcp::{ExitCode, McpBackend, handle_jsonrpc_value};
use sculta_core::meta::{SCHEMA_VERSION, ScultaMeta, sha256_hex, sidecar_path_for};
use sculta_core::tx::TxAction;
use sculta_doc::SCHEMA_TOKEN_BUDGET;
use sculta_doc::mcp::ScultaDocMcp;
use sculta_doc::session::{DocSession, EvalRequest, InspectRequest};
use serde_json::json;

const SAMPLE_DECK: &str = r##"
#import "@sculta/doc:0.1.0": *

#doc-setup(format: "deck-16x9", theme: "slate-light", min_font: 11pt)[
  #slide(title: "Gate 1 Latency & Token Reduction", kicker: "Benchmarks")[
    #cols(gutter: 18pt, widths: (55%, 45%))[
      #card(title: "Architecture Summary")[
        Pure-Rust Typst compilation with semantic container tags and zero-ML verification.
      ]
    ][
      #stack(gap: 12pt)[
        #metric("58x", label: "Faster compile + visual proof vs Chrome")
        #metric("3.1x", label: "Fewer completion tokens to pass")
        #callout(tone: "info")[All bounds verified directly on Typst Frame trees.]
      ]
    ]
  ]

  #slide(title: "Comparison Matrix")[
    #comparison(left-title: "Legacy Chrome", right-title: "Sculta-Doc")[
      Spawns headless browser per edit and relies on vision-token retries.
    ][
      Sub-30ms Typst compile, CoW rollback, and deterministic sidecars.
    ]
  ]
]
"##;

#[test]
fn compiles_stdlib_deck_and_exports_all_formats_with_sidecars() {
    let tmp = std::env::temp_dir().join("sculta_doc_week1_exports");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let pdf_path = tmp.join("deck.pdf");
    let svg_tpl = tmp.join("slide_{n}.svg");
    let png_path = tmp.join("slide1.png");
    let grid_path = tmp.join("grid.png");

    let mut session = DocSession::new();
    let res = session.eval(EvalRequest {
        code: String::from(SAMPLE_DECK),
        out: vec![
            pdf_path.display().to_string(),
            svg_tpl.display().to_string(),
            png_path.display().to_string(),
        ],
        pages: Some(String::from("1")),
        size: 640,
        ..EvalRequest::default()
    });
    assert_eq!(
        res.exit_code,
        ExitCode::Success,
        "eval failed: {}",
        res.json
    );

    let grid_res = session.eval(EvalRequest {
        code: String::from(SAMPLE_DECK),
        out: vec![grid_path.display().to_string()],
        pages: Some(String::from("grid")),
        size: 800,
        ..EvalRequest::default()
    });
    assert_eq!(grid_res.exit_code, ExitCode::Success);
    assert_eq!(grid_res.inline_pngs.len(), 1);
    assert_eq!(&grid_res.inline_pngs[0][..8], b"\x89PNG\r\n\x1a\n");

    let pdf_bytes = std::fs::read(&pdf_path).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    let svg_1 = std::fs::read_to_string(tmp.join("slide_1.svg")).unwrap();
    assert!(svg_1.contains("<svg"));

    let png_bytes = std::fs::read(&png_path).unwrap();
    assert_eq!(&png_bytes[..8], b"\x89PNG\r\n\x1a\n");

    let meta = ScultaMeta::read_from_path(&sidecar_path_for(&pdf_path)).unwrap();
    assert_eq!(meta.schema_version, SCHEMA_VERSION);
    assert_eq!(meta.producer.tool, "sculta-doc");
    assert_eq!(
        meta.producer.source_sha256,
        sha256_hex(SAMPLE_DECK.as_bytes())
    );
    assert!(meta.semantic_anchors.contains_key("page_1"));
    assert!(meta.semantic_anchors.contains_key("page_2"));
    assert!(meta.semantic_anchors.len() >= 8);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn cow_strict_rollback_preserves_last_valid_document() {
    let mut session = DocSession::new();
    let ok_res = session.eval(EvalRequest {
        code: String::from(SAMPLE_DECK),
        ..EvalRequest::default()
    });
    assert_eq!(ok_res.exit_code, ExitCode::Success);
    assert_eq!(session.revision(), 1);

    let bad_res = session.eval(EvalRequest {
        code: String::from("#let broken = ("),
        strict: true,
        ..EvalRequest::default()
    });
    assert_eq!(bad_res.exit_code, ExitCode::EvalError);
    assert_eq!(session.revision(), 1);
    assert_eq!(session.current_source(), SAMPLE_DECK);

    let info = session.inspect(InspectRequest::default()).unwrap();
    assert_eq!(info["pages"], 2);

    session
        .tx(TxAction::Checkpoint, Some(String::from("good")))
        .unwrap();
    let updated = session.eval(EvalRequest {
        code: String::from("= Single Page"),
        ..EvalRequest::default()
    });
    assert_eq!(updated.exit_code, ExitCode::Success);
    assert_eq!(
        session.inspect(InspectRequest::default()).unwrap()["pages"],
        1
    );

    session
        .tx(TxAction::Rollback, Some(String::from("good")))
        .unwrap();
    assert_eq!(
        session.inspect(InspectRequest::default()).unwrap()["pages"],
        2
    );
}

#[test]
fn mcp_jsonrpc_lifecycle_and_token_budget() {
    let mut server = ScultaDocMcp::new();
    assert_eq!(server.tools().len(), 4);

    let init = handle_jsonrpc_value(
        &mut server,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }),
    )
    .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "sculta-doc");

    let list = handle_jsonrpc_value(
        &mut server,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .unwrap();
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 4);
    assert!(sculta_core::mcp::estimate_schema_tokens(&server.tools()) <= SCHEMA_TOKEN_BUDGET);

    let tmp_png = std::env::temp_dir().join("sculta_doc_mcp_proof.png");
    let _ = std::fs::remove_file(&tmp_png);

    let eval_resp = handle_jsonrpc_value(
        &mut server,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "eval",
                "arguments": {
                    "code": SAMPLE_DECK,
                    "out": [tmp_png.display().to_string()],
                    "pages": "grid",
                    "size": 600
                }
            }
        }),
    )
    .unwrap();
    assert_eq!(eval_resp["result"]["isError"], false);
    let content = eval_resp["result"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 2);
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");

    let topic_resp = handle_jsonrpc_value(
        &mut server,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "inspect",
                "arguments": { "topic": "primitives" }
            }
        }),
    )
    .unwrap();
    assert_eq!(topic_resp["result"]["isError"], false);
    assert!(
        topic_resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("doc-setup")
    );

    let _ = std::fs::remove_file(&tmp_png);
    let _ = std::fs::remove_file(sidecar_path_for(&tmp_png));
}

#[test]
fn cli_binary_enforces_standardized_exit_codes() {
    let bin = env!("CARGO_BIN_EXE_sculta-doc");
    let tmp = std::env::temp_dir().join("sculta_doc_cli_exit_codes");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let good_typ = tmp.join("good.typ");
    let bad_typ = tmp.join("bad.typ");
    let out_pdf = tmp.join("out.pdf");
    std::fs::write(&good_typ, SAMPLE_DECK).unwrap();
    std::fs::write(&bad_typ, "#let broken = (").unwrap();

    let ok_status = Command::new(bin)
        .args([
            "eval",
            good_typ.to_str().unwrap(),
            "--out",
            out_pdf.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(ok_status.code(), Some(0));
    assert!(out_pdf.exists());
    assert!(sidecar_path_for(&out_pdf).exists());

    let syntax_status = Command::new(bin)
        .args(["eval", bad_typ.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(syntax_status.code(), Some(1));

    let missing_status = Command::new(bin)
        .args(["eval", tmp.join("missing.typ").to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(missing_status.code(), Some(2));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn cli_eval_expected_pages_checks_the_whole_document_before_export() {
    let tmp =
        std::env::temp_dir().join(format!("sculta_doc_expected_pages_{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let source = tmp.join("deck.typ");
    std::fs::write(&source, SAMPLE_DECK).unwrap();
    let pdf = tmp.join("deck.pdf");
    let png = tmp.join("deck.png");
    let pdf_arg = pdf.to_str().unwrap();
    let png_arg = png.to_str().unwrap();
    let eval = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sculta-doc"))
            .arg("eval")
            .arg(&source)
            .args(args)
            .output()
            .unwrap()
    };

    let default = eval(&[]);
    assert_eq!(default.status.code(), Some(0), "{default:?}");

    let invalid = eval(&["--expected-pages", "0"]);
    assert_eq!(invalid.status.code(), Some(2), "{invalid:?}");
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--expected-pages"));

    let extra = eval(&[
        "--expected-pages",
        "1",
        "--pages",
        "1",
        "--out",
        pdf_arg,
        "--out",
        png_arg,
    ]);
    assert_eq!(extra.status.code(), Some(3), "{extra:?}");
    let report: serde_json::Value = serde_json::from_slice(&extra.stderr).unwrap();
    assert_eq!(report["ok"], false);
    assert_eq!(report["strict_failed"], true);
    assert_eq!(report["summary"]["errors"], 1);
    let error = &report["errors"][0];
    assert_eq!(error["code"], "PAGE_COUNT_MISMATCH");
    assert_eq!(error["location"]["page"], 2);
    assert_eq!(error["measured"], 2);
    assert_eq!(error["limit"], 1);
    for artifact in [&pdf, &png] {
        assert!(!artifact.exists());
        assert!(!sidecar_path_for(artifact).exists());
    }

    let short = eval(&["--expected-pages", "3", "--no-strict", "--no-lint"]);
    assert_eq!(short.status.code(), Some(3), "{short:?}");
    let report: serde_json::Value = serde_json::from_slice(&short.stderr).unwrap();
    let error = &report["errors"][0];
    assert_eq!(error["code"], "PAGE_COUNT_MISMATCH");
    assert!(error.get("location").is_none());
    assert_eq!(error["measured"], 2);
    assert_eq!(error["limit"], 3);

    let matching = eval(&["--expected-pages", "2", "--pages", "1", "--out", pdf_arg]);
    assert_eq!(matching.status.code(), Some(0), "{matching:?}");
    assert!(pdf.exists());
    assert!(sidecar_path_for(&pdf).exists());

    std::fs::remove_dir_all(&tmp).unwrap();
}

//! Stage 1 Week 4 integration tests for `sculta-doc bench` (`bench.rs` + CLI).

use std::process::Command;

use sculta_core::mcp::ExitCode;
use sculta_doc::bench::{BenchOptions, run_bench};

#[test]
fn bench_runner_passes_clean_suite_with_external_oracle_and_fails_on_defect() {
    let bin = env!("CARGO_BIN_EXE_sculta-doc");
    let tmp = std::env::temp_dir().join("sculta_doc_week4_bench_runner");
    let _ = std::fs::remove_dir_all(&tmp);
    let fixtures_dir = tmp.join("fixtures");
    let suites_dir = tmp.join("suites");
    std::fs::create_dir_all(&fixtures_dir).expect("create fixtures dir");
    std::fs::create_dir_all(&suites_dir).expect("create suites dir");

    let oracle_path = tmp.join("mock_oracle.py");
    std::fs::write(
        &oracle_path,
        r#"#!/usr/bin/env python3
import json, sys
from pathlib import Path
pdf = Path(sys.argv[1])
ok = pdf.is_file() and pdf.read_bytes().startswith(b"%PDF-")
print(json.dumps({"ok": ok, "pages": 1, "word_count": 12, "errors": [] if ok else [{"code": "INVALID"}]}))
raise SystemExit(0 if ok else 3)
"#,
    )
    .expect("write mock oracle");

    std::fs::write(
        fixtures_dir.join("ok_deck.typ"),
        r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light")[
  #slide(title: "Benchmark Clean Check")[
    #cols(gutter: 18pt, widths: (55fr, 45fr))[
      #card(title: "Summary")[Clean slide fixture for bench runner validation.]
    ][
      #metric("14 ms", label: "Warm eval latency")
    ]
  ]
]
"##,
    )
    .expect("write ok_deck.typ");

    let good_suite = suites_dir.join("good.json");
    std::fs::write(
        &good_suite,
        serde_json::to_string_pretty(&serde_json::json!({
            "suite": "week4_unit",
            "version": "1.0.0",
            "oracle": "mock_oracle.py",
            "tasks": [
                {
                    "id": "t1_fixture",
                    "category": "Executive",
                    "format": "deck-16x9",
                    "min_pages": 1,
                    "min_font_pt": 11.0,
                    "required_terms": ["Summary"],
                    "sculta_fixture": "fixtures/ok_deck.typ"
                },
                {
                    "id": "t2_fallback",
                    "category": "Briefs",
                    "format": "letter",
                    "min_pages": 1,
                    "min_font_pt": 9.0,
                    "required_terms": ["FallbackCheck"]
                }
            ]
        }))
        .expect("serialize good suite"),
    )
    .expect("write good suite");

    let report_path = tmp.join("report.json");
    let outcome = run_bench(&BenchOptions {
        suite_path: good_suite.clone(),
        out_path: Some(report_path.clone()),
        runs: 2,
        oracle_path: None,
        skip_oracle: false,
    });
    assert_eq!(outcome.exit_code, ExitCode::Success, "{}", outcome.json);
    assert_eq!(outcome.json["ok"], true);
    assert_eq!(outcome.json["tasks_total"], 2);
    assert_eq!(outcome.json["internal_passed"], 2);
    assert_eq!(outcome.json["oracle_passed"], 2);
    assert!(report_path.is_file());

    // CLI invocation also exits 0 and emits valid JSON report.
    let cli_out = Command::new(bin)
        .args([
            "bench",
            good_suite.to_str().expect("suite path"),
            "--runs",
            "2",
            "--skip-oracle",
        ])
        .output()
        .expect("run sculta-doc bench cli");
    assert_eq!(cli_out.status.code(), Some(0));
    let cli_json: serde_json::Value =
        serde_json::from_slice(&cli_out.stdout).expect("parse bench stdout");
    assert_eq!(cli_json["ok"], true);
    assert_eq!(cli_json["oracle_verified"], false);

    // Deliberate overflow defect causes ExitCode::StrictLintFailure (3).
    std::fs::write(
        fixtures_dir.join("bad_deck.typ"),
        r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Bad Overflow")[
    #card(id: "tiny", height: 20pt)[
      Line one spills \
      Line two spills \
      Line three overflows
    ]
  ]
]
"##,
    )
    .expect("write bad_deck.typ");
    let bad_suite = suites_dir.join("bad.json");
    std::fs::write(
        &bad_suite,
        serde_json::to_string_pretty(&serde_json::json!({
            "suite": "week4_bad",
            "oracle": "mock_oracle.py",
            "tasks": [{
                "id": "bad_overflow",
                "category": "Executive",
                "format": "deck-16x9",
                "min_pages": 1,
                "min_font_pt": 11.0,
                "required_terms": ["Bad"],
                "sculta_fixture": "fixtures/bad_deck.typ"
            }]
        }))
        .expect("serialize bad suite"),
    )
    .expect("write bad suite");

    let bad_outcome = run_bench(&BenchOptions {
        suite_path: bad_suite,
        out_path: None,
        runs: 1,
        oracle_path: Some(oracle_path),
        skip_oracle: false,
    });
    assert_eq!(bad_outcome.exit_code, ExitCode::StrictLintFailure);
    assert_eq!(bad_outcome.json["ok"], false);
    assert_eq!(bad_outcome.json["internal_passed"], 0);

    let _ = std::fs::remove_dir_all(&tmp);
}

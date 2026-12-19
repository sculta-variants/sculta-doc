//! Semantic page ownership and strict delivery through the CLI and MCP interfaces.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use sculta_core::mcp::handle_jsonrpc_value;
use sculta_core::meta::{sha256_hex, sidecar_path_for};
use sculta_doc::mcp::ScultaDocMcp;
use serde_json::{Value, json};

const DATE: &str = "2026-12-17";
const SPILLED_SLIDE: &str = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "deck-16x9")
#slide(id: "methods", title: "Methods")[
  The first part of the methods is on its declared slide.
  #pagebreak()
  This paragraph still belongs to the methods slide.
]
#slide(id: "results", title: "Results")[The results begin on a new slide.]
"##;

const FLOWED_SLIDE: &str = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "deck-16x9")
#slide(id: "methods", title: "Methods")[
  #block(height: 330pt)[First methods block.]
  #block(height: 240pt)[Second methods block.]
]
#slide(id: "results", title: "Results")[The results begin on a new slide.]
"##;

const MIXED_PAGES: &str = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "deck-16x9")
#slide(id: "methods", title: "Methods")[The methods fit on their slide.]
#pagebreak()
This standalone page sits outside the semantic slides.
#section-page(id: "results", title: "Results")
"##;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "sculta-strict-delivery-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create {}: {error}", path.display()),
            }
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(command: &str, source: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sculta-doc"))
        .arg(command)
        .arg(source)
        .args(["--date", DATE])
        .args(args)
        .output()
        .expect("run Sculta-Doc CLI")
}

fn rpc(server: &mut ScultaDocMcp, tool: &str, arguments: Value) -> (bool, Value) {
    let response = handle_jsonrpc_value(
        server,
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        }),
    )
    .expect("MCP response");
    let result = &response["result"];
    let failed = result["isError"].as_bool().expect("MCP error status");
    let text = result["content"][0]["text"].as_str().expect("MCP report");
    (
        failed,
        serde_json::from_str(text).expect("structured report"),
    )
}

fn assert_slide_spill(report: &Value, target: &str, page: u64) {
    assert_eq!(report["ok"], false, "{report}");
    assert!(
        report["errors"]
            .as_array()
            .expect("lint errors")
            .iter()
            .any(|error| {
                error["code"] == "OVERFLOW"
                    && error["target"] == target
                    && error["location"]["page"] == page
            }),
        "missing OVERFLOW diagnostic for `{target}` on page {page}: {report}"
    );
}

fn assert_methods_spill(report: &Value) {
    assert_slide_spill(report, "methods", 2);
}

fn assert_no_artifacts(path: &Path) {
    assert!(!path.exists(), "unexpected artifact: {}", path.display());
    assert!(!sidecar_path_for(path).exists(), "unexpected sidecar");
}

#[test]
fn cli_enforces_slide_ownership_even_when_total_matches() {
    let scratch = Scratch::new();
    let valid = scratch.path("mixed.typ");
    let invalid = scratch.path("spill.typ");
    fs::write(&valid, MIXED_PAGES).expect("write valid deck");
    fs::write(&invalid, SPILLED_SLIDE).expect("write spill deck");
    let output = scratch.path("delivery.pdf");
    let output_arg = output.to_str().expect("UTF-8 path");

    for source in [SPILLED_SLIDE, FLOWED_SLIDE] {
        fs::write(&invalid, source).expect("write spill deck");
        let error = cli(
            "eval",
            &invalid,
            &["--expected-pages", "3", "--out", output_arg],
        );
        assert_eq!(error.status.code(), Some(3), "{error:?}");
        assert_methods_spill(&serde_json::from_slice(&error.stderr).expect("lint JSON"));
        assert_no_artifacts(&output);
    }

    let error = cli("export", &invalid, &["--out", output_arg]);
    assert_eq!(error.status.code(), Some(3), "{error:?}");
    assert_methods_spill(&serde_json::from_slice(&error.stderr).expect("lint JSON"));
    assert_no_artifacts(&output);

    let accepted = cli(
        "eval",
        &valid,
        &["--expected-pages", "3", "--out", output_arg],
    );
    assert!(accepted.status.success(), "{accepted:?}");
    assert!(output.is_file() && sidecar_path_for(&output).is_file());
}

#[test]
fn cli_attributes_footnote_continuations_to_the_slide_that_declared_them() {
    let scratch = Scratch::new();
    let source = scratch.path("notes.typ");
    let setup = "#import \"@sculta/doc:0.1.0\": *\n#show: doc-setup.with(format: \"deck-16x9\")\n";
    let long_note = "Reference#footnote[#for i in range(70) [Note line #i #linebreak()]]";

    // The slide's body stays on its first page while Typst lays out the note across pages.
    fs::write(
        &source,
        format!("{setup}#slide(id: \"notes\")[{long_note}]"),
    )
    .expect("write note in slide scope");
    let scoped = cli("eval", &source, &["--json"]);
    assert_eq!(scoped.status.code(), Some(3), "{scoped:?}");
    let report: Value = serde_json::from_slice(&scoped.stderr).expect("lint JSON");
    assert!(
        report["errors"]
            .as_array()
            .expect("lint errors")
            .iter()
            .any(|error| {
                error["code"] == "OVERFLOW"
                    && error["target"] == "notes"
                    && error["location"]["page"] == 2
            }),
        "{report}"
    );

    fs::write(
        &source,
        format!("{setup}#slide[First slide.]\n#pagebreak()\n{long_note}"),
    )
    .expect("write identical note outside slide scope");
    let outside = cli("eval", &source, &["--json"]);
    assert!(outside.status.success(), "{outside:?}");
    let report: Value = serde_json::from_slice(&outside.stdout).expect("lint JSON");
    assert_eq!(report["metrics"]["pages"], 4);
}

#[test]
fn mcp_strict_rollback_and_draft_export_validation() {
    let scratch = Scratch::new();
    let mut server = ScultaDocMcp::new();
    let (failed, valid) = rpc(
        &mut server,
        "eval",
        json!({"code": MIXED_PAGES, "date": DATE}),
    );
    assert!(!failed, "{valid}");

    let proof = scratch.path("proof.pdf");
    let (failed, spill) = rpc(
        &mut server,
        "eval",
        json!({"code": SPILLED_SLIDE, "out": [proof], "date": DATE}),
    );
    assert!(failed, "{spill}");
    assert_methods_spill(&spill);
    assert_no_artifacts(&proof);

    let delivery = scratch.path("delivery.pdf");
    let (failed, report) = rpc(&mut server, "export", json!({"path": delivery}));
    assert!(!failed, "{report}");
    assert!(delivery.is_file());
    let sidecar: Value = serde_json::from_slice(
        &fs::read(sidecar_path_for(&delivery)).expect("sidecar of retained revision"),
    )
    .expect("sidecar JSON");
    assert_eq!(
        sidecar["producer"]["source_sha256"],
        sha256_hex(MIXED_PAGES.as_bytes())
    );

    let (failed, draft) = rpc(
        &mut server,
        "eval",
        json!({"code": SPILLED_SLIDE, "strict": false, "out": [proof], "date": DATE}),
    );
    assert!(!failed, "{draft}");
    assert_methods_spill(&draft);
    assert!(proof.is_file(), "explicit draft output remains available");

    let refused = scratch.path("refused.pdf");
    let (failed, report) = rpc(&mut server, "export", json!({"path": refused}));
    assert!(failed, "{report}");
    assert_methods_spill(&report);
    assert_no_artifacts(&refused);
}

#[test]
fn mcp_export_refreshes_and_validates_edited_dependencies() {
    let scratch = Scratch::new();
    let include = scratch.path("body.typ");
    fs::write(&include, "Original text fits on one page.").expect("write initial include");
    let mut server = ScultaDocMcp::with_root(Some(scratch.0.clone()));
    let (failed, report) = rpc(
        &mut server,
        "eval",
        json!({
            "code": "#set text(size: 16pt)\n#include \"body.typ\"", "date": DATE
        }),
    );
    assert!(!failed, "{report}");
    assert_eq!(report["metrics"]["pages"], 1);

    fs::write(
        &include,
        "Edited first page.\n#pagebreak()\nEdited second page.",
    )
    .expect("edit include");
    let delivery = scratch.path("edited.pdf");
    let (failed, report) = rpc(&mut server, "export", json!({"path": delivery}));
    assert!(!failed, "{report}");
    let sidecar: Value =
        serde_json::from_slice(&fs::read(sidecar_path_for(&delivery)).expect("exported sidecar"))
            .expect("sidecar JSON");
    assert!(sidecar["semantic_anchors"].get("page_2").is_some());

    fs::write(
        &include,
        "#text(size: 4pt)[An edited, unreadably small run.]",
    )
    .expect("edit include again");
    let refused = scratch.path("refused.pdf");
    let (failed, report) = rpc(&mut server, "export", json!({"path": refused}));
    assert!(failed, "{report}");
    assert!(
        report["errors"]
            .as_array()
            .expect("lint errors")
            .iter()
            .any(|error| error["code"] == "TYPOGRAPHY"),
        "{report}"
    );
    assert_no_artifacts(&refused);
}

fn assert_exported_pages(pdf_path: &Path, expected_pages: usize) {
    let sidecar_path = sidecar_path_for(pdf_path);
    assert!(pdf_path.is_file() && sidecar_path.is_file());
    let sidecar: Value =
        serde_json::from_slice(&fs::read(&sidecar_path).expect("exported sidecar"))
            .expect("sidecar JSON");
    for page in 1..=expected_pages {
        assert!(
            sidecar["semantic_anchors"]
                .get(format!("page_{page}"))
                .is_some(),
            "missing page_{page} anchor in {sidecar}"
        );
    }
    assert!(
        sidecar["semantic_anchors"]
            .get(format!("page_{}", expected_pages + 1))
            .is_none(),
        "unexpected extra page_{} anchor in {sidecar}",
        expected_pages + 1
    );
}

fn cli_eval_report(source_path: &Path, code: &str, extra_args: &[&str]) -> (Option<i32>, Value) {
    fs::write(source_path, code).expect("write Typst test source");
    let output = cli("eval", source_path, extra_args);
    let bytes = if output.status.success() {
        &output.stdout
    } else {
        &output.stderr
    };
    let report = serde_json::from_slice(bytes).expect("lint JSON report");
    (output.status.code(), report)
}

#[test]
fn trailing_weak_pagebreaks_collapse_without_spurious_blank_pages_in_cli_and_mcp() {
    let scratch = Scratch::new();
    let source = scratch.path("weak.typ");
    let setup = "#import \"@sculta/doc:0.1.0\": *\n#show: doc-setup.with(format: \"deck-16x9\")\n";

    let trailing_before_slide = format!(
        "{setup}#slide(id: \"s1\")[First slide. #pagebreak(weak: true)]\n#slide(id: \"s2\")[Second slide.]"
    );
    let cli_pdf = scratch.path("weak-two.pdf");
    let cli_pdf_arg = cli_pdf.to_str().expect("UTF-8 path");
    let (code, report) = cli_eval_report(
        &source,
        &trailing_before_slide,
        &["--expected-pages", "2", "--out", cli_pdf_arg],
    );
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["metrics"]["pages"], 2, "{report}");
    assert!(cli_pdf.is_file() && sidecar_path_for(&cli_pdf).is_file());

    let mut server = ScultaDocMcp::new();
    let (failed, mcp_eval) = rpc(
        &mut server,
        "eval",
        json!({"code": trailing_before_slide, "date": DATE}),
    );
    assert!(!failed, "{mcp_eval}");
    assert_eq!(mcp_eval["metrics"]["pages"], 2, "{mcp_eval}");

    let mcp_pdf = scratch.path("mcp-weak-two.pdf");
    let (failed, mcp_export) = rpc(&mut server, "export", json!({"path": mcp_pdf}));
    assert!(!failed, "{mcp_export}");
    assert_eq!(mcp_export["ok"], true, "{mcp_export}");
    assert_exported_pages(&mcp_pdf, 2);

    let trailing_at_eof = format!("{setup}#slide(id: \"s1\")[First slide. #pagebreak(weak: true)]");
    let eof_pdf = scratch.path("weak-eof.pdf");
    let eof_pdf_arg = eof_pdf.to_str().expect("UTF-8 path");
    let (code, report) = cli_eval_report(
        &source,
        &trailing_at_eof,
        &["--expected-pages", "1", "--out", eof_pdf_arg],
    );
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["metrics"]["pages"], 1, "{report}");
    assert!(eof_pdf.is_file() && sidecar_path_for(&eof_pdf).is_file());

    let (failed, eof_eval) = rpc(
        &mut server,
        "eval",
        json!({"code": trailing_at_eof, "date": DATE}),
    );
    assert!(!failed, "{eof_eval}");
    assert_eq!(eof_eval["metrics"]["pages"], 1, "{eof_eval}");
    let mcp_eof_pdf = scratch.path("mcp-weak-eof.pdf");
    let (failed, eof_export) = rpc(&mut server, "export", json!({"path": mcp_eof_pdf}));
    assert!(!failed, "{eof_export}");
    assert_eq!(eof_export["ok"], true, "{eof_export}");
    assert_exported_pages(&mcp_eof_pdf, 1);

    let trailing_before_raw =
        format!("{setup}#slide(id: \"s1\")[First slide. #pagebreak(weak: true)]\nRaw page.");
    let (code, report) = cli_eval_report(&source, &trailing_before_raw, &["--expected-pages", "2"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["metrics"]["pages"], 2, "{report}");

    let multi_trailing_weak = format!(
        "{setup}#slide(id: \"s1\")[First slide. #pagebreak(weak: true)\n#pagebreak(weak: true)]\n#slide(id: \"s2\")[Second slide.]"
    );
    let (code, report) = cli_eval_report(&source, &multi_trailing_weak, &["--expected-pages", "2"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["metrics"]["pages"], 2, "{report}");

    let mid_slide_weak = format!("{setup}#slide(id: \"s1\")[Part 1 #pagebreak(weak: true) Part 2]");
    let (code, report) = cli_eval_report(&source, &mid_slide_weak, &["--json"]);
    assert_eq!(code, Some(3), "{report}");
    assert_slide_spill(&report, "s1", 2);
    let (failed, mcp_mid) = rpc(
        &mut server,
        "eval",
        json!({"code": mid_slide_weak, "date": DATE}),
    );
    assert!(failed, "{mcp_mid}");
    assert_slide_spill(&mcp_mid, "s1", 2);

    let spilling_body_plus_weak = format!(
        "{setup}#slide(id: \"s1\")[#block(height: 330pt)[First.]\n#block(height: 240pt)[Second.] #pagebreak(weak: true)]\n#slide(id: \"s2\")[Next.]"
    );
    let (code, report) = cli_eval_report(&source, &spilling_body_plus_weak, &["--json"]);
    assert_eq!(code, Some(3), "{report}");
    assert_slide_spill(&report, "s1", 2);
}

#[test]
fn strong_pagebreaks_creating_blank_or_extra_pages_still_fail_strict_ownership() {
    let scratch = Scratch::new();
    let source = scratch.path("strong.typ");
    let setup = "#import \"@sculta/doc:0.1.0\": *\n#show: doc-setup.with(format: \"deck-16x9\")\n";
    let header_setup = "#import \"@sculta/doc:0.1.0\": *\n\
        #show: doc-setup.with(format: \"deck-16x9\", safe_margin: 12pt)\n\
        #set page(margin: 48pt, header: [Running header], footer: [Footer], numbering: \"1\")\n";

    let mut server = ScultaDocMcp::new();
    let trailing_strong_eof = format!("{setup}#slide(id: \"s1\")[First slide. #pagebreak()]");
    let (failed, mcp_report) = rpc(
        &mut server,
        "eval",
        json!({"code": trailing_strong_eof, "date": DATE}),
    );
    assert!(failed, "{mcp_report}");
    assert_slide_spill(&mcp_report, "s1", 2);

    let cases = [
        trailing_strong_eof,
        format!("{header_setup}#slide(id: \"s1\")[First slide. #pagebreak()]"),
        format!("{setup}#set page(columns: 2)\n#slide(id: \"s1\")[First slide. #pagebreak()]"),
        format!(
            "{setup}#slide(id: \"s1\")[First. #pagebreak()\n#pagebreak()]\n#slide(id: \"s2\")[Second.]"
        ),
        format!("{setup}#slide(id: \"s1\")[#pagebreak() Hello]"),
    ];

    for case in cases {
        let (code, report) = cli_eval_report(&source, &case, &["--json"]);
        assert_eq!(code, Some(3), "{report}");
        assert_slide_spill(&report, "s1", 2);
    }
}

#[test]
fn raw_content_following_slide_without_pagebreak_does_not_false_trigger_spill() {
    let scratch = Scratch::new();
    let source = scratch.path("raw_after.typ");
    let setup = "#import \"@sculta/doc:0.1.0\": *\n#show: doc-setup.with(format: \"deck-16x9\")\n";
    let header_setup = "#import \"@sculta/doc:0.1.0\": *\n\
        #show: doc-setup.with(format: \"deck-16x9\", safe_margin: 12pt)\n\
        #set page(margin: 48pt, header: [Header])\n";

    let raw_block = format!(
        "{setup}#slide(id: \"s1\")[#block(height: 330pt)[Slide fits.]]\n#block(height: 240pt)[Raw block flows to page 2.]"
    );
    let raw_block_header = format!(
        "{header_setup}#slide(id: \"s1\")[#block(height: 300pt)[Slide fits.]]\n#block(height: 240pt)[Raw block flows to page 2.]"
    );
    let raw_float = format!(
        "{setup}#slide(id: \"s1\")[#block(height: 330pt)[Slide fits.]]\n#place(top, float: true)[#block(height: 200pt)[Raw float]]"
    );

    for case in [&raw_block, &raw_block_header, &raw_float] {
        let (code, report) = cli_eval_report(&source, case, &["--expected-pages", "2"]);
        assert_eq!(code, Some(0), "{report}");
        assert_eq!(report["metrics"]["pages"], 2, "{report}");
    }

    let mut server = ScultaDocMcp::new();
    let (failed, mcp_eval) = rpc(
        &mut server,
        "eval",
        json!({"code": raw_block, "date": DATE}),
    );
    assert!(!failed, "{mcp_eval}");
    assert_eq!(mcp_eval["metrics"]["pages"], 2, "{mcp_eval}");
    let out_pdf = scratch.path("raw-after.pdf");
    let (failed, mcp_export) = rpc(&mut server, "export", json!({"path": out_pdf}));
    assert!(!failed, "{mcp_export}");
    assert_eq!(mcp_export["ok"], true, "{mcp_export}");
    assert_exported_pages(&out_pdf, 2);
}

#[test]
fn deferred_floats_are_tracked_to_declaring_slide_without_place_flush() {
    let scratch = Scratch::new();
    let source = scratch.path("floats.typ");
    let setup = "#import \"@sculta/doc:0.1.0\": *\n#show: doc-setup.with(format: \"deck-16x9\")\n";

    let deferred_cases = [
        format!(
            "{setup}#slide(id: \"s1\")[#block(height: 330pt)[Body.]\n#place(top, float: true)[#block(height: 200pt)[Float.]]]\n#slide(id: \"s2\")[Second.]"
        ),
        format!(
            "{setup}#slide(id: \"s1\")[#block(height: 330pt)[Body.]\n#place(top, float: true)[#block(height: 200pt)[Float.]]]\nRaw text."
        ),
        format!(
            "{setup}#slide(id: \"s1\")[#block(height: 330pt)[Body.]\n#place(top, float: true)[#block(height: 200pt)[Float.]] #pagebreak(weak: true)]\n#slide(id: \"s2\")[Second.]"
        ),
        format!(
            "{setup}#slide(id: \"s1\")[#block(height: 330pt)[Body.]\n#figure(placement: top)[#block(height: 200pt)[Fig float.]]]"
        ),
    ];

    for case in &deferred_cases {
        let (code, report) = cli_eval_report(&source, case, &["--json"]);
        assert_eq!(code, Some(3), "{report}");
        assert_slide_spill(&report, "s1", 2);
    }

    let mut server = ScultaDocMcp::new();
    let (failed, mcp_deferred) = rpc(
        &mut server,
        "eval",
        json!({"code": deferred_cases[0], "date": DATE}),
    );
    assert!(failed, "{mcp_deferred}");
    assert_slide_spill(&mcp_deferred, "s1", 2);

    let fitting_float_plus_weak = format!(
        "{setup}#slide(id: \"s1\")[Body.\n#place(top, float: true)[#block(height: 100pt)[Fits.]] #pagebreak(weak: true)]\n#slide(id: \"s2\")[Second.]"
    );
    let (code, report) = cli_eval_report(
        &source,
        &fitting_float_plus_weak,
        &["--expected-pages", "2"],
    );
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["metrics"]["pages"], 2, "{report}");

    let global_set_place_ok = format!(
        "{setup}#set place(auto, float: true, scope: \"parent\")\n#slide(id: \"s1\")[Body.]"
    );
    let (code, report) = cli_eval_report(&source, &global_set_place_ok, &["--expected-pages", "1"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["metrics"]["pages"], 1, "{report}");

    let global_set_place_spill = format!(
        "{setup}#set place(auto, float: true, scope: \"parent\")\n\
         #slide(id: \"s1\")[#block(height: 330pt)[Body.]\n#place(top)[#block(height: 200pt)[Float.]]]\n\
         #slide(id: \"s2\")[Second.]"
    );
    let (code, report) = cli_eval_report(&source, &global_set_place_spill, &["--json"]);
    assert_eq!(code, Some(3), "{report}");
    assert_slide_spill(&report, "s1", 2);

    let (failed, mcp_global_ok) = rpc(
        &mut server,
        "eval",
        json!({"code": global_set_place_ok, "date": DATE}),
    );
    assert!(!failed, "{mcp_global_ok}");
    assert_eq!(mcp_global_ok["metrics"]["pages"], 1, "{mcp_global_ok}");
}

#[test]
fn poster_a1_enforces_single_sheet_by_default_with_explicit_opt_out() {
    let scratch = Scratch::new();
    let source = scratch.path("poster.typ");
    let two_page_poster = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "poster-a1", theme: "slate-light")
= Page One Poster
#pagebreak()
= Spilled Page Two
"##;

    let (code, report) = cli_eval_report(&source, two_page_poster, &["--json"]);
    assert_eq!(code, Some(3), "{report}");
    assert!(
        report["errors"].as_array().unwrap().iter().any(|e| {
            e["code"] == "OVERFLOW" && e["target"] == "doc-setup" && e["location"]["page"] == 2
        }),
        "expected doc-setup single-sheet OVERFLOW on page 2, got: {report}"
    );

    let mut server = ScultaDocMcp::new();
    let (failed, mcp_err) = rpc(
        &mut server,
        "eval",
        json!({"code": two_page_poster, "date": DATE}),
    );
    assert!(failed, "{mcp_err}");
    assert_eq!(mcp_err["errors"][0]["code"], "OVERFLOW", "{mcp_err}");

    let opt_out = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "poster-a1", theme: "slate-light", single_sheet: false)
= Page One Wall Chart
#pagebreak()
= Page Two Wall Chart
"##;
    let (code_ok, report_ok) = cli_eval_report(&source, opt_out, &["--expected-pages", "2"]);
    assert_eq!(code_ok, Some(0), "{report_ok}");
    assert_eq!(report_ok["metrics"]["pages"], 2, "{report_ok}");
}

#[test]
fn mcp_inspect_and_finalize_invalidate_cache_on_edited_include_or_sidecar() {
    let scratch = Scratch::new();
    let include_path = scratch.path("body.typ");
    let img_path = scratch.path("chart.png");
    let sidecar_path = sidecar_path_for(&img_path);
    fs::write(&include_path, "#let note = \"ORIGINAL INCLUDE\"\n#note").unwrap();
    let img = sculta_core::proof::RgbaImage::new_solid(320, 200, [29, 78, 216, 255]).unwrap();
    fs::write(&img_path, sculta_core::proof::encode_png(&img).unwrap()).unwrap();
    let sidecar_v1 = json!({
        "schema_version": "1.0",
        "producer": { "tool": "sculta-viz", "version": "0.1.0", "source_sha256": sha256_hex(b"v1") },
        "artifact_path": "chart.png",
        "format": "png",
        "units": "pt",
        "bounds": { "width": 320.0, "height": 200.0, "intrinsic_px": [320, 200] },
        "palette_tokens": { "background": "#ffffff", "primary_ink": "#0f172a" }
    });
    fs::write(
        &sidecar_path,
        serde_json::to_string_pretty(&sidecar_v1).unwrap(),
    )
    .unwrap();

    let source = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9", theme: "slate-light", version: "1.0.0", status: "final", date: "2026-12-17")[
  #slide(title: "Cache Freshness")[
    #include "body.typ"
    #figure-ref("chart.png", width: 160pt, id: "chart_fig")
  ]
]
"##;

    let mut server = ScultaDocMcp::with_root(Some(scratch.0.clone()));
    let (failed, ev) = rpc(&mut server, "eval", json!({"code": source}));
    assert!(!failed, "{ev}");

    // Mutate included file and sidecar after eval; inspect & finalize must notice both.
    fs::write(&include_path, "#let note = \"UPDATED INCLUDE\"\n#note").unwrap();
    let sidecar_v2 = json!({
        "schema_version": "1.0",
        "producer": { "tool": "sculta-viz", "version": "0.1.0", "source_sha256": sha256_hex(b"v2") },
        "artifact_path": "chart.png",
        "format": "png",
        "units": "pt",
        "bounds": { "width": 320.0, "height": 200.0, "intrinsic_px": [320, 200] },
        "palette_tokens": { "background": "#0f172a", "primary_ink": "#f8fafc" }
    });
    fs::write(
        &sidecar_path,
        serde_json::to_string_pretty(&sidecar_v2).unwrap(),
    )
    .unwrap();

    let (failed_insp, insp) = rpc(&mut server, "inspect", json!({"lint": true}));
    assert!(!failed_insp, "{insp}");
    let updated_hash = sha256_hex(b"#let note = \"UPDATED INCLUDE\"\n#note");
    assert_eq!(insp["accessed_assets"]["body.typ"], updated_hash, "{insp}");
    let fig_sidecar_bg =
        &insp["page_details"][0]["assets"][0]["sidecar"]["palette_tokens"]["background"];
    assert_eq!(fig_sidecar_bg, "#0f172a", "{insp}");

    let (failed_fin, fin) = rpc(&mut server, "tx", json!({"action": "finalize"}));
    assert!(!failed_fin, "{fin}");
    let lock_raw = fs::read_to_string(scratch.path("sculta-doc.lock.json")).unwrap();
    let lock_json: Value = serde_json::from_str(&lock_raw).unwrap();
    assert!(lock_json["versions"]["1.0.0"]["assets_sha256"].is_string());
    // Mutating include after finalize must reject export/finalize under locked version.
    fs::write(&include_path, "#let note = \"POST FINAL EDIT\"\n#note").unwrap();
    let (failed_post, post_fin) = rpc(
        &mut server,
        "export",
        json!({"path": scratch.path("post.pdf")}),
    );
    assert!(failed_post, "{post_fin}");
    assert_eq!(
        post_fin["errors"][0]["code"], "REPRODUCIBILITY",
        "{post_fin}"
    );
}

#[test]
fn selected_page_svg_and_png_sidecars_match_requested_page_coordinates() {
    let scratch = Scratch::new();
    let source = scratch.path("mixed.typ");
    let doc = r##"
#import "@sculta/doc:0.1.0": *
#set page(width: 240pt, height: 200pt, margin: 12pt)
#card(id: "card_p1")[Page one card]
#pagebreak()
#set page(width: 360pt, height: 300pt, margin: 12pt)
#card(id: "card_p2")[Page two card]
"##;
    fs::write(&source, doc).unwrap();
    let svg_p2 = scratch.path("p2.svg");
    let png_p2 = scratch.path("p2.png");
    let svg_arg = svg_p2.to_str().unwrap();
    let png_arg = png_p2.to_str().unwrap();

    let out = cli(
        "export",
        &source,
        &["--pages", "2", "--out", svg_arg, "--out", png_arg],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let svg_text = fs::read_to_string(&svg_p2).unwrap();
    assert!(svg_text.contains("viewBox=\"0 0 360 300\""), "{svg_text}");

    for path in [&svg_p2, &png_p2] {
        let meta_raw = fs::read_to_string(sidecar_path_for(path)).unwrap();
        let meta: Value = serde_json::from_str(&meta_raw).unwrap();
        assert_eq!(meta["units"], "pt", "{meta}");
        assert_eq!(meta["bounds"]["width"], 360.0, "{meta}");
        assert_eq!(meta["bounds"]["height"], 300.0, "{meta}");
        let anchors = meta["semantic_anchors"].as_object().unwrap();
        assert!(anchors.contains_key("page_2"), "{meta}");
        assert!(anchors.contains_key("card_p2"), "{meta}");
        assert!(!anchors.contains_key("page_1"), "{meta}");
        assert!(!anchors.contains_key("card_p1"), "{meta}");
    }
}

#[test]
fn preflight_rejects_unsupported_second_output_without_partial_writes() {
    let scratch = Scratch::new();
    let source = scratch.path("multi.typ");
    let valid = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "deck-16x9")
#slide(id: "s1", title: "Preflight")[Clean content.]
"##;
    let first_pdf = scratch.path("first.pdf");
    let second_bad = scratch.path("second.unsupported");
    let (code, report) = cli_eval_report(
        &source,
        valid,
        &[
            "--out",
            first_pdf.to_str().unwrap(),
            "--out",
            second_bad.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(2), "{report}");
    assert!(!first_pdf.exists(), "partial first.pdf should not exist");
    assert!(
        !sidecar_path_for(&first_pdf).exists(),
        "partial sidecar should not exist"
    );

    let mut server = ScultaDocMcp::new();
    let (ev_fail, _) = rpc(&mut server, "eval", json!({"code": valid, "date": DATE}));
    assert!(!ev_fail);
    let (exp_fail, exp_err) = rpc(
        &mut server,
        "export",
        json!({"paths": [first_pdf, second_bad]}),
    );
    assert!(exp_fail, "{exp_err}");
    assert!(
        !first_pdf.exists(),
        "MCP partial first.pdf should not exist"
    );
}

#[test]
fn inline_raw_consecutive_bullets_pass_both_lint_and_poppler_oracle() {
    let scratch = Scratch::new();
    let source = scratch.path("raw_bullets.typ");
    let pdf_path = scratch.path("raw_bullets.pdf");
    let doc = r##"
#import "@sculta/doc:0.1.0": *
#show: doc-setup.with(format: "letter", theme: "slate-light", min_font: 10pt)
#card(id: "rollback_card", title: "Rollback Behavior")[
  - Prior `output.pdf` retains its exact bytes on error.
  - `--expected-pages` mismatch exits `3` and triggers rollback.
  - `--expected-pages` mismatch *still* rolls back (`3`) with `strict: true`.
  - Sidecar `output.pdf.sculta-meta.json` stays synchronized.
]
"##;
    let (code, report) = cli_eval_report(&source, doc, &["--out", pdf_path.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["summary"]["errors"], 0, "{report}");

    let oracle_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("sculta-bench/oracles/pdf_oracle.py");
    if oracle_path.is_file() {
        let out = Command::new("python3")
            .arg(&oracle_path)
            .arg(&pdf_path)
            .args(["--min-pages", "1", "--min-font-pt", "8.5"])
            .output()
            .expect("run pdf_oracle.py");
        assert_eq!(
            out.status.code(),
            Some(0),
            "pdf_oracle failed: stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn cli_eval_accepts_explicit_strict_flag() {
    let scratch = Scratch::new();
    let source = scratch.path("strict_flag.typ");
    let doc = r##"
#import "@sculta/doc:0.1.0": *
#doc-setup(format: "deck-16x9")[
  #slide(title: "Explicit Strict")[Clean slide.]
]
"##;
    let (code, report) = cli_eval_report(&source, doc, &["--strict"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["ok"], true, "{report}");

    let conflict = cli("eval", &source, &["--strict", "--no-strict"]);
    assert_eq!(conflict.status.code(), Some(2));
}

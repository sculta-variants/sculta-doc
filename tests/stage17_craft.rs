//! Stage 1.7 visual defaults and rendered frame contracts.

use sculta_core::lint::contrast_ratio;
use sculta_core::mcp::{ExitCode, McpBackend, estimate_schema_tokens};
use sculta_doc::frame::{ExtractedDocument, ExtractedPage, ShapeLeaf, TextLeaf, extract_document};
use sculta_doc::lint::lint_document;
use sculta_doc::mcp::ScultaDocMcp;
use sculta_doc::session::{DocSession, EvalRequest, topic_reference};
use sculta_doc::world::compile_source;

const DECK_BODY: f64 = 14.;
const THEMES: [&str; 4] = [
    "slate-light",
    "slate-dark",
    "editorial-light",
    "midnight-dark",
];

fn source(format: &str, theme: &str, body: &str) -> String {
    format!(
        r#"#import "@sculta/doc:0.1.0": *
#doc-setup(format:"{format}", theme:"{theme}", footer:"Series")[{body}]"#
    )
}

fn clean(code: &str) -> ExtractedDocument {
    clean_with_root(code, None)
}

fn clean_with_root(code: &str, root: Option<&std::path::Path>) -> ExtractedDocument {
    let c = compile_source(code, root).expect("compile craft fixture");
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    let doc = extract_document(&c.document, Some(&c.main_source));
    let report = lint_document(&c.document, &doc, &c.warnings, true, 0);
    assert!(
        report.errors.is_empty() && report.warnings.is_empty(),
        "{code}\n{report:?}"
    );
    doc
}

fn text<'a>(p: &'a ExtractedPage, token: &str) -> &'a TextLeaf {
    p.texts
        .iter()
        .find(|t| t.text.trim() == token)
        .unwrap_or_else(|| {
            panic!(
                "missing {token} in {:?}",
                p.texts.iter().map(|t| &t.text).collect::<Vec<_>>()
            )
        })
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

#[test]
fn cover_strips_share_a_row_and_keep_the_running_footer() {
    for theme in THEMES {
        let doc = clean(&source(
            "deck-16x9",
            theme,
            r#"
#let data = (
  (value:"12", label:"Sites", detail:"North"),
  (value:"32", label:"Samples", detail:"Across all participating regions and sites"),
  (value:"44", label:"Visits", detail:"South"),
  (value:"82%", label:"Coverage", detail:"Total", tone:"success"),
)
#for n in (3,1,2,4) {
  cover-slide(title:"Survey", kicker:"Fieldwork", tag:"Draft", subtitle:"Report", meta:"Byline", highlights:data.slice(0,n))
}
#slide(title:"Summary")[Results]
"#,
        ));
        assert_eq!(doc.pages.len(), 5);
        for (count, p) in [3, 1, 2, 4, 0].into_iter().zip(&doc.pages) {
            assert!(text(p, "Series").is_marginal);
            if count == 0 {
                continue;
            }
            let byline = text(p, "Byline");
            assert!(!byline.is_marginal && byline.bbox.y0 > text(p, "Report").bbox.y1);
            assert!(close(text(p, "Survey").font_size_pt, 48.));
            assert!(close(text(p, "12").font_size_pt, 34.));
            assert!(close(text(p, "Sites").font_size_pt, DECK_BODY));
            assert!(close(text(p, "Report").font_size_pt, DECK_BODY + 3.5));
            assert!(byline.font_size_pt >= 12.5);
            assert!(text(p, "North").font_size_pt >= 12.5);
            let cards: Vec<_> = p.containers.iter().filter(|c| c.role == "card").collect();
            assert_eq!(cards.len(), count);
            if count == 3 {
                let third = cards[2].bbox;
                assert!(third.y1 >= p.height_pt * 0.74, "{third:?}");
                let accent = match theme {
                    "slate-dark" => 0x93c5fd,
                    "midnight-dark" => 0x7dd3fc,
                    "editorial-light" => 0x57534e,
                    _ => 0x475569,
                };
                assert_eq!(text(p, "44").fill_rgba, Some(rgba(accent)));
                assert!(p.shapes.iter().any(|s| {
                    close(s.bbox.x0, third.x0)
                        && close(s.bbox.y0, third.y0)
                        && close(s.bbox.height(), 3.5)
                        && s.fill_rgba == Some(rgba(accent))
                }));
            }
            for pair in cards.windows(2) {
                let (a, b) = (pair[0].bbox, pair[1].bbox);
                assert!(close(a.y0, b.y0) && close(a.y1, b.y1) && close(a.width(), b.width()));
                assert!(close(b.x0 - a.x1, 16.));
            }
        }
    }
}

#[test]
fn cover_aside_fallback_and_strict_vertical_budget() {
    let code = source(
        "deck-4x3",
        "slate-light",
        r#"
#cover-slide(title:"Split", meta:"Author", aside:[Sidebar], highlights:("Chip",))
#cover-slide(title:"Many", highlights:("One","Two","Three","Four","Five"))
#cover-slide(title:"Minimal", meta:"Owner")
"#,
    )
    .replace(", footer:\"Series\"", "");
    let d = clean(&code);
    assert_eq!(d.pages.len(), 3);
    let split = &d.pages[0];
    assert!(text(split, "Author").is_marginal && text(&d.pages[2], "Owner").is_marginal);
    assert!(text(split, "Sidebar").bbox.x0 > split.width_pt / 2.);
    assert!(text(&d.pages[1], "Five").bbox.y0 > text(&d.pages[1], "One").bbox.y1);
    let tall = source(
        "deck-16x9",
        "slate-light",
        r#"#cover-slide(kicker:"Deck", title:"Tall Cover",
        subtitle:block(height:220pt)[Subtitle], highlights:("A","B"), meta:"Team")"#,
    );
    assert_eq!(clean(&tall).pages.len(), 1);
    let result = DocSession::new().eval(EvalRequest {
        code: tall.replace("220pt", "360pt"),
        strict: true,
        ..Default::default()
    });
    assert_eq!(result.exit_code, ExitCode::StrictLintFailure);
    assert!(
        result.json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "OVERFLOW")
    );
}

#[test]
fn timeline_joins_centers_and_adapts_to_available_width() {
    for theme in THEMES {
        let d = clean(&source(
            "deck-16x9",
            theme,
            r#"
#let phases = (
  (date:"jan",title:"Design",detail:"Scope",status:"Done",tone:"success"),
  (date:"feb",title:"Test",detail:"Review",status:none),
  (date:"mar",title:"Deliver",detail:"Publish",status:""),
)
#slide(title:"Roadmap")[#timeline(items:phases)]
#slide(title:"Panel")[#card(variant:"hero")[#timeline(items:phases,variant:"track")]]
#slide(title:"Cards")[#timeline(items:phases,variant:"cards")]
#slide(title:"Narrow")[#block(width:185pt)[#timeline(items:phases,variant:"track")]]
#slide(title:"Compact")[#block(width:315pt)[#timeline(items:phases,variant:"track")]]
"#,
        ));
        assert_eq!(d.pages.len(), 5);
        for (i, p) in d.pages.iter().enumerate() {
            let dots: Vec<_> = p
                .shapes
                .iter()
                .filter(|s| {
                    close(s.stroke_width_pt, 1.5)
                        && close(s.bbox.width(), 12.5)
                        && close(s.bbox.height(), 12.5)
                })
                .collect();
            let cards = p.containers.iter().filter(|c| c.role == "card").count();
            assert!(text(p, "Done").font_weight >= 600);
            assert!(close(text(p, "Done").font_size_pt, 11.5));
            assert!(close(text(p, "Design").font_size_pt, DECK_BODY + 1.));
            assert!(text(p, "Scope").font_size_pt >= 13.);
            if i == 2 || i == 3 {
                assert!(dots.is_empty());
                assert_eq!(cards, if i == 2 { 3 } else { 0 });
                if i == 3 {
                    assert!(text(p, "Design").bbox.y1 < text(p, "Test").bbox.y0);
                }
                continue;
            }
            assert_eq!(cards, usize::from(i == 1));
            assert_eq!(dots.len(), 3, "{:?}", p.shapes);
            let rail = p
                .shapes
                .iter()
                .find(|s| s.is_line && close(s.stroke_width_pt, 1.5))
                .unwrap();
            assert!(close(rail.bbox.x0, dots[0].bbox.x0 + 6.25));
            assert!(close(rail.bbox.x1, dots[2].bbox.x0 + 6.25));
            for (dot, date) in dots.iter().zip(["JAN", "FEB", "MAR"]) {
                assert!(close(dot.bbox.y0 + 6.25, rail.bbox.y0 + 0.75));
                assert!(dot.bbox.y1 < text(p, date).bbox.y0);
                assert_eq!(dot.fill_rgba, text(p, date).fill_rgba);
                assert!(close(text(p, date).font_size_pt, 11.5));
            }
        }
    }
}

#[test]
fn invalid_variants_and_optional_text_name_the_argument() {
    for (call, name) in [
        (r#"#timeline(variant:"rail")"#, "timeline variant"),
        (r#"#doc-header(variant:"banner")"#, "doc-header variant"),
        (
            "#timeline(items:((status:123,),))",
            "timeline items[0].status",
        ),
        ("#card(num:123)[X]", "card num"),
        ("#doc-header(authors:123)", "doc-header authors"),
    ] {
        let err = compile_source(&source("letter", "slate-light", call), None)
            .err()
            .unwrap();
        assert!(err.join(" ").contains(name), "{err:?}");
    }
}

fn rgba(hex: u32) -> [u8; 4] {
    let [_, r, g, b] = hex.to_be_bytes();
    [r, g, b, 255]
}

fn background<'a>(p: &'a ExtractedPage, t: &TextLeaf) -> &'a ShapeLeaf {
    p.shapes
        .iter()
        .rev()
        .find(|s| {
            s.z_index < t.z_index
                && s.fill_rgba.is_some()
                && s.hollow_ring.is_none()
                && s.bbox.x0 <= t.bbox.x0
                && s.bbox.x1 >= t.bbox.x1
                && s.bbox.y0 <= t.bbox.y0
                && s.bbox.y1 >= t.bbox.y1
        })
        .expect("solid background behind text")
}

#[test]
fn slate_dark_callouts_keep_contrast_on_soft_backgrounds() {
    let d = clean(&source(
        "deck-16x9",
        "slate-dark",
        r#"
#slide(title:"Status")[
  #callout(tone:"success", title:"Ready")[Completed]
  #callout(tone:"warn", title:"Watch")[In progress]
  #callout(tone:"danger", title:"Blocked")[Needs attention]
]"#,
    ));
    let p = &d.pages[0];
    for (token, fg, bg, minimum) in [
        ("Ready", 0x4ade80, 0x102a24, 7.5),
        ("Watch", 0xfbbf24, 0x2b2112, 7.5),
        ("Blocked", 0xf87171, 0x2f171d, 6.0),
    ] {
        let title = text(p, token);
        assert_eq!(title.fill_rgba, Some(rgba(fg)));
        assert_eq!(background(p, title).fill_rgba, Some(rgba(bg)));
        assert!(
            contrast_ratio(
                rgba(bg)[..3].try_into().unwrap(),
                rgba(fg)[..3].try_into().unwrap()
            ) >= minimum
        );
    }
}

#[test]
fn deck_rules_use_borders_unless_explicitly_accented() {
    for (theme, border, success, hero_border) in [
        ("slate-light", 0xcbd5e1, 0x166534, 0x334155),
        ("slate-dark", 0x334155, 0x4ade80, 0x3b82f6),
    ] {
        let d = clean(&source(
            "deck-16x9",
            theme,
            r#"
#slide(title:"Summary")[
  #cols[
    #card(id:"plain", variant:"rule")[Sites]
  ][
    #card(id:"colored", variant:"rule", accent:"success")[Ready]
  ][
    #card(variant:"hero")[#card(id:"nested", variant:"rule")[Notes]]
  ]
  #cols[
    #metric("42",id:"count",variant:"tufte",label:"Visits",context-note:"Weekly",source:"Survey")
  ][
    #metric("19",id:"positive",variant:"tufte",tone:"success",label:"Active")
  ]
  #bar-chart(id:"chart", variant:"tufte", items:((label:"North", value:9),))
]"#,
        ));
        let p = &d.pages[0];
        for (id, width, color) in [
            ("plain", 1., border),
            ("colored", 1.5, success),
            ("nested", 1., hero_border),
            ("count", 1.5, border),
            ("positive", 1.5, success),
            ("chart", 1., border),
        ] {
            let panel = p.containers.iter().find(|c| c.id == id).unwrap().bbox;
            assert!(
                p.shapes.iter().any(|s| {
                    close(s.bbox.width(), panel.width())
                        && close(s.bbox.x0, panel.x0)
                        && close(s.bbox.y0 + width / 2., panel.y0)
                        && close(s.bbox.height(), width)
                        && s.fill_rgba.or(s.stroke_rgba) == Some(rgba(color))
                }),
                "{theme}, {id}: {panel:?} {:?}",
                p.shapes
            );
        }
        assert!(close(text(p, "Visits").font_size_pt, DECK_BODY));
        for token in ["Weekly", "Source: Survey"] {
            assert!(close(text(p, token).font_size_pt, 12.));
        }
    }
}

#[test]
fn deck_charts_share_row_and_source_sizes() {
    for format in ["deck-16x9", "deck-4x3"] {
        let d = clean(&source(
            format,
            "midnight-dark",
            r#"
#slide(title:"Overview")[
  #bar-chart(items:((label:"River",value:4),),source:"A")
  #dot-interval(items:((label:"Forest",value:4,lo:3,hi:5),),source:"B")
  #small-multiples(panels:((title:"East",items:((label:"Park",value:10),)),),source:"C")
]
#slide(title:"Change")[
  #slopegraph(left-label:"Before",right-label:"After",items:((label:"Lake",left:4,right:6),),source:"D")
]"#,
        ));
        assert_eq!(d.pages.len(), 2);
        for (page, token, prov) in [
            (0, "River", "Source: A"),
            (0, "Forest", "Source: B"),
            (0, "Park", "Shared scale: 0 – 10 · Source: C"),
            (1, "Lake", "Source: D"),
        ] {
            let p = &d.pages[page];
            assert!(close(text(p, token).font_size_pt, DECK_BODY - 0.5));
            assert!(close(text(p, prov).font_size_pt, 11.5));
        }
    }
}

#[test]
fn focal_header_balances_dark_and_light_themes_and_tufte_keeps_soft_fill() {
    for (theme, accent, on_accent, soft, ink) in [
        ("slate-light", 0x1d4ed8, 0xffffff, 0xeff6ff, 0x0f172a),
        ("slate-dark", 0x60a5fa, 0x0f172a, 0x172a46, 0xf8fafc),
        ("editorial-light", 0x3730a3, 0xffffff, 0xeef2ff, 0x1c1917),
        ("midnight-dark", 0x38bdf8, 0x0b1120, 0x0e2b40, 0xf1f5f9),
    ] {
        let d = clean(&source(
            "deck-16x9",
            theme,
            r#"
#for style in ("minimal","boxed","tufte") {
  slide(title:style)[
    #table-clean(variant:style,headers:("Year","Focus","Base"),rows:(("2026","81","52"),),highlight-col:1,num-cols:(1,2))
  ]
}
"#,
        ));
        assert_eq!(d.pages.len(), 3);
        for (i, p) in d.pages.iter().enumerate() {
            let dark = theme.ends_with("-dark");
            let (head_bg, head_fg) = if i == 2 {
                (soft, accent)
            } else if dark {
                (
                    soft,
                    if theme == "slate-dark" {
                        0x93c5fd
                    } else {
                        0x7dd3fc
                    },
                )
            } else {
                (accent, on_accent)
            };
            for (token, bg, fg) in [("Focus", head_bg, head_fg), ("81", soft, ink)] {
                let t = text(p, token);
                assert_eq!(t.fill_rgba, Some(rgba(fg)));
                assert!(t.font_weight >= 600);
                let cell = background(p, t);
                if token == "Focus" && dark && i != 2 {
                    for (edge, width) in [(cell.bbox.y0, 2.), (cell.bbox.y1, 1.5)] {
                        assert!(
                            p.shapes.iter().any(|s| {
                                s.stroke_rgba == Some(rgba(accent))
                                    && close(s.stroke_width_pt, width)
                                    && close(s.bbox.y0 + width / 2., edge)
                                    && s.bbox.x0 <= t.bbox.x0
                                    && s.bbox.x1 >= t.bbox.x1
                            }),
                            "{theme} variant {i}, edge {edge}: {:?}",
                            p.shapes
                        );
                    }
                }
                assert_eq!(cell.fill_rgba, Some(rgba(bg)));
                assert!(
                    contrast_ratio(
                        rgba(bg)[..3].try_into().unwrap(),
                        rgba(fg)[..3].try_into().unwrap()
                    ) >= if dark && i != 2 && token == "Focus" {
                        6.
                    } else {
                        4.5
                    }
                );
            }
        }
    }
}

#[test]
fn hero_headers_and_numbered_rules_respect_format_and_scope() {
    for theme in THEMES {
        for (format, title_sz, author_sz) in [
            ("letter", 12., 10.5),
            ("deck-16x9", DECK_BODY + 2., DECK_BODY),
            ("poster-a1", 27., 22.),
        ] {
            let d = clean(&source(
                format,
                theme,
                r#"
#doc-header(variant:"hero",title:"Findings",subtitle:"Survey",authors:"Authors",kicker:"Fieldwork",tag:"Final")
#cols[
  #card(id:"short",num:"01",variant:"rule",title:"Sites")[East]
][
  #card(id:"long",num:"02",variant:"rule",title:"Count")[Line one.\ Line two.\ Line three.]
]
#card(variant:"hero")[#card(num:"03",variant:"rule",title:"Notes")[Inside]]
"#,
            ));
            assert_eq!(d.pages.len(), 1);
            let p = &d.pages[0];
            let container = |id: &str| p.containers.iter().find(|c| c.id == id).unwrap().bbox;
            let (short, long) = (container("short"), container("long"));
            assert!(close(short.y1, long.y1) && close(short.y0, long.y0));
            assert!(p.shapes.iter().any(|s| close(s.bbox.height(), 1.)
                && close(s.bbox.width(), short.width())
                && close(s.bbox.y0 + 0.5, short.y0)));
            assert!(
                !p.shapes
                    .iter()
                    .any(|s| close(s.bbox.width(), short.width())
                        && s.bbox.height() >= short.height())
            );
            assert!(close(text(p, "01").baseline_y, text(p, "Sites").baseline_y));
            assert!(close(text(p, "Sites").font_size_pt, title_sz));
            assert!(close(text(p, "Authors").font_size_pt, author_sz));
            assert_eq!(text(p, "03").fill_rgba, text(p, "FIELDWORK").fill_rgba);
            assert_eq!(text(p, "Inside").fill_rgba, text(p, "Findings").fill_rgba);
            if format == "poster-a1" {
                assert!(close(text(p, "Findings").font_size_pt, 64.));
                assert!(close(text(p, "Survey").font_size_pt, 26.));
            }
        }
        let d = clean(&source(
            "poster-a1",
            theme,
            r#"#doc-header(title:"Poster",subtitle:"Summary",authors:"Team")"#,
        ));
        for (token, size) in [("Poster", 64.), ("Summary", 26.), ("Team", 22.)] {
            assert!(close(text(&d.pages[0], token).font_size_pt, size));
        }
    }
}

#[test]
fn bar_labels_handle_large_numbers_small_fractions_and_float_noise() {
    let d = clean(&source(
        "deck-16x9",
        "slate-light",
        r#"
#slide(title:"Numbers")[
  #bar-chart(variant:"tufte",unit:"s",items:((label:"Fraction",value:1/300),(label:"Noise",value:0.1+0.2-0.3)))
  #bar-chart(variant:"tufte",items:((label:"Large",value:1e19),))
]"#,
    ));
    let p = &d.pages[0];
    assert!(text(p, "0.00333s").font_weight >= 600);
    assert!(text(p, "0s").font_weight >= 600);
    assert!(
        p.texts
            .iter()
            .any(|t| t.font_weight >= 600 && t.text.parse::<f64>() == Ok(1e19))
    );
}

#[test]
fn poster_chart_labels_use_a_distance_readable_scale() {
    for theme in THEMES {
        let d = clean(&source(
            "poster-a1",
            theme,
            r#"
#bar-chart(title:"Bars",items:((label:"River",value:4),))
#dot-interval(title:"Ranges",items:((label:"Forest",value:4,lo:3,hi:5),))
#cols[
 #slopegraph(title:"Change",left-label:"Before",right-label:"After",items:((label:"Lake",left:4,right:6),(label:"Hill",left:4.1,right:5.9)))
][
 #small-multiples(title:"Areas",panels:((title:"East",items:((label:"Park",value:10),)),(title:"West",items:((label:"Town",value:5),))))
]
"#,
        ));
        assert_eq!(d.pages.len(), 1);
        for token in [
            "River", "Forest", "Lake", "Hill", "Before", "After", "East", "Park", "Town",
        ] {
            assert!(close(text(&d.pages[0], token).font_size_pt, 19.), "{token}");
        }
    }
}

#[test]
fn reference_budgets_and_skeletons_hold() {
    let recipes = topic_reference("recipes");
    let bytes = serde_json::to_string(&recipes).unwrap().len();
    let tokens = estimate_schema_tokens(&ScultaDocMcp::new().tools());
    println!("recipes {bytes} bytes, MCP schema {tokens} tokens");
    assert!(bytes <= 3400 && tokens <= 595);
    assert_eq!(recipes["visual_craft"].as_array().unwrap().len(), 5);
    let layouts = topic_reference("layouts");
    for format in ["deck-16x9", "deck-4x3"] {
        assert!(
            layouts["formats"][format]
                .as_str()
                .unwrap()
                .contains(&format!("body {DECK_BODY}pt"))
        );
        assert!(
            recipes["budgets_usable_pt"][format]
                .as_str()
                .unwrap()
                .contains(&format!("b{DECK_BODY},"))
        );
    }
    let skeletons = recipes["skeletons"].as_object().unwrap();
    assert_eq!(skeletons.len(), 3);
    for (format, code) in skeletons {
        assert_eq!(clean(code.as_str().unwrap()).config.format, *format);
    }
}

#[test]
fn deck_metrics_fit_narrow_columns_and_keep_full_size_when_roomy() {
    for (format, size) in [("deck-16x9", 36.), ("deck-4x3", 34.)] {
        let d = clean(&source(
            format,
            "slate-light",
            r#"
#slide(title:"Bandwidth")[
  #cols(widths:(120pt,1fr))[
    #metric("98.25%",label:"Uptime",variant:"tufte")
  ][
    #metric("43",label:"Nodes")
  ]
]
"#,
        ));
        let p = &d.pages[0];
        let compact = text(p, "98.25%");
        assert!(compact.font_size_pt < size && compact.font_size_pt >= size * 0.8);
        assert!(close(text(p, "43").font_size_pt, size));
        for fraction in [0.72, 0.28] {
            assert!(p.shapes.iter().any(
                |s| close(s.bbox.height(), 3.5) && close(s.bbox.width(), p.width_pt * fraction)
            ));
        }
    }
}

#[test]
fn bar_chart_keeps_exact_decimals_and_rejects_negative_values() {
    let doc = clean(&source(
        "deck-16x9",
        "slate-light",
        r#"#slide(title:"Values")[
          #bar-chart(items:(99.995,99.999,0.005,0.014,1.005,50%,42.0).enumerate().map(
            ((i,v)) => (label:"Sample " + str(i),value:v)
          ))
        ]"#,
    ));
    for value in ["99.995", "99.999", "0.005", "0.014", "1.005", "0.5", "42"] {
        assert!(text(&doc.pages[0], value).font_weight >= 600);
    }
    let large = clean(&source(
        "deck-16x9",
        "slate-light",
        r#"
#let values = (8328603841, 65356656542, 7910881454873, 7442347645.69, 1000000000000000, 9001719413467157)
#for samples in (values, values.slice(0, 4).map(float) + (1e15, 9001719413467157.0)) {
  slide(title:"Large values")[
    #bar-chart(items:samples.enumerate().map(
      ((i,v)) => (label:"Sample " + str(i),value:v)
    ))
  ]
}
"#,
    ));
    assert_eq!(large.pages.len(), 2);
    for page in &large.pages {
        for value in [
            "8328603841",
            "65356656542",
            "7910881454873",
            "7442347645.69",
            "1000000000000000",
            "9001719413467157",
        ] {
            assert!(text(page, value).font_weight >= 600);
        }
    }
    let code = source(
        "deck-16x9",
        "slate-light",
        r#"#bar-chart(items:((label:"Negative",value:-1),))"#,
    );
    let errors = compile_source(&code, None).expect_err("reject negative bar");
    assert!(errors.join(" ").contains("SCALE_INTEGRITY"), "{errors:?}");
}

#[test]
fn cover_values_share_one_size_and_reflow_only_when_needed() {
    for (format, value, reflow) in [
        ("deck-4x3", "$123,456", false),
        ("deck-4x3", "$1,234,567", true),
        ("deck-4x3", "1,234,567/s", true),
        ("deck-16x9", "$1,234,567,890", true),
        ("deck-16x9", "Unprecedented", true),
        ("deck-16x9", "$1,234,567", false),
    ] {
        let doc = clean(&source(
            format,
            "slate-light",
            &format!(
                r#"#cover-slide(title:"Survey", highlights:(
              (value:"{value}",label:"Total",detail:"Annual"),
              (value:"22",label:"Sites"),
              (value:"33",label:"Visits"),
              (value:"44",label:"Samples"),
            ))"#
            ),
        ));
        assert_eq!(doc.pages.len(), 1);
        let p = &doc.pages[0];
        let size = text(p, value).font_size_pt;
        assert!((27.2..=34.0).contains(&size), "{value}: {size}");
        for token in ["22", "33", "44"] {
            assert!(close(text(p, token).font_size_pt, size));
        }
        let cards: Vec<_> = p
            .containers
            .iter()
            .filter(|c| c.role == "card")
            .map(|c| c.bbox)
            .collect();
        assert_eq!(cards.len(), 4);
        assert!(close(cards[0].y1, cards[1].y1) && close(cards[2].y1, cards[3].y1));
        if reflow {
            assert!(close(cards[2].y0 - cards[0].y1, 12.), "{value}: {cards:?}");
            assert!(close(cards[0].x0, cards[2].x0));
            assert!(cards[0].height() > cards[2].height());
            assert!(close(size, 34.));
        } else {
            assert!(close(cards[0].y0, cards[3].y0), "{value}: {cards:?}");
            assert!(size < 34.);
        }
    }
}

#[test]
fn six_poster_metrics_fit_across_one_row() {
    let doc = clean(&source(
        "poster-a1",
        "slate-light",
        r#"#cols(..range(6).map(i => metric("$1,234,567",label:"Revenue")))"#,
    ));
    assert_eq!(doc.pages.len(), 1);
    let values: Vec<_> = doc.pages[0]
        .texts
        .iter()
        .filter(|t| t.text.trim() == "$1,234,567")
        .collect();
    assert_eq!(values.len(), 6);
    for t in &values {
        assert!((41.6..52.).contains(&t.font_size_pt));
        assert!(close(t.baseline_y, values[0].baseline_y));
    }
}

#[test]
fn flexible_slide_spacer_keeps_callout_and_timeline_at_footer_reserve() {
    for format in ["deck-16x9", "deck-4x3"] {
        let doc = clean(&source(
            format,
            "slate-light",
            r#"#slide(title: "S")[Top#v(1fr)#callout(title: "Anchor")[Bottom]]
               #slide(title: "T")[Top#v(1fr)#timeline(items:((date:"May",title:"Design"),(date:"June",title:"Open")))]"#,
        ));
        assert_eq!(doc.pages.len(), 2);
        for (role, p) in ["callout", "timeline"].into_iter().zip(&doc.pages) {
            let edge = p
                .containers
                .iter()
                .find(|c| c.role == role)
                .unwrap()
                .bbox
                .y1;
            let reserve = doc.config.min_font_pt * 1.5 + 14.;
            let gap = p.height_pt - doc.config.safe_margin_pt - reserve - edge;
            assert!(
                (0.0..=25.0).contains(&gap),
                "{format} {role} gap to footer reserve {gap}"
            );
        }
    }
}

#[test]
fn card_number_stands_alone_without_title() {
    let doc = clean(&source(
        "deck-16x9",
        "slate-light",
        r#"#card(num: "77")[X]"#,
    ));
    let p = &doc.pages[0];
    assert!(text(p, "77").bbox.y1 < text(p, "X").bbox.y0);
}

#[test]
fn captions_respect_deck_floor_and_custom_poster_body_size() {
    let root = std::env::temp_dir().join(format!("sculta-caption-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("plot.svg");
    std::fs::write(&path, r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="80"><rect width="200" height="80" fill="blue"/></svg>"#).unwrap();
    for format in ["deck-16x9", "deck-4x3"] {
        let code = source(
            format,
            "slate-light",
            r#"#figure-ref("plot.svg",width:200pt,caption:"Caption")"#,
        );
        let doc = clean_with_root(&code, Some(&root));
        assert!(close(text(&doc.pages[0], "Caption").font_size_pt, 12.));
    }
    for body in ["auto", "19pt"] {
        let code = format!(
            r#"#import "@sculta/doc:0.1.0": *
          #doc-setup(format:"poster-a1",body_font:{body})[
            #figure-ref("plot.svg",width:200pt,caption:"Caption")
          ]"#
        );
        let doc = clean_with_root(&code, Some(&root));
        assert!(close(text(&doc.pages[0], "Caption").font_size_pt, 17.5));
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn auto_timeline_checks_words_before_choosing_a_track() {
    for (field, word) in [
        ("title", "Internationalization"),
        ("date", "Internationalization2026"),
        ("status", "Internationalization2026"),
    ] {
        let code = source(
            "deck-4x3",
            "slate-light",
            &format!(
                r#"#slide(title:"Plan")[
              #timeline(items:range(5).map(i => (
                date:"May", title:"Release", status:"Ready",
              ) + ({field}:"{word}",)))
            ]"#
            ),
        );
        let doc = clean(&code);
        assert_eq!(doc.pages.len(), 1);
        let p = &doc.pages[0];
        assert_eq!(
            p.texts.iter().filter(|t| t.text.trim() == word).count(),
            5,
            "{field}: {:?}",
            p.texts.iter().map(|t| &t.text).collect::<Vec<_>>()
        );
        let cards: Vec<_> = p.containers.iter().filter(|c| c.role == "card").collect();
        assert_eq!(cards.len(), 5);
        assert!(cards[2].bbox.y0 > cards[0].bbox.y1);
    }
    let doc = clean(&source(
        "deck-16x9",
        "slate-light",
        r#"#slide(title:"Plan")[#timeline(items:range(6).map(i => (date:"May",title:"Release",status:"Ready")))]"#,
    ));
    let p = &doc.pages[0];
    assert_eq!(
        p.shapes
            .iter()
            .filter(|s| close(s.bbox.width(), 12.5) && close(s.bbox.height(), 12.5))
            .count(),
        6
    );
}

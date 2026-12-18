//! Gate benchmark runner (`sculta-doc bench <suite.json>`) executing repeated warm
//! compile + lint + PNG grid proof iterations paired with an external oracle binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use sculta_core::mcp::ExitCode;
use sculta_core::proof::DEFAULT_PROOF_SIZE_PX;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::TOOL_NAME;
use crate::session::{DocSession, EvalRequest};

#[derive(Debug, Deserialize)]
struct SuiteSpec {
    suite: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    oracle: Option<String>,
    tasks: Vec<TaskSpec>,
}

#[derive(Debug, Deserialize)]
struct TaskSpec {
    id: String,
    category: String,
    format: String,
    min_pages: usize,
    min_font_pt: f64,
    #[serde(default)]
    required_terms: Vec<String>,
    #[serde(default)]
    sculta_fixture: Option<String>,
}

/// Configuration options for [`run_bench`].
#[derive(Debug, Clone)]
pub struct BenchOptions {
    /// Path to suite manifest JSON (e.g. `sculta-bench/suites/gate1_doc_20.json`).
    pub suite_path: PathBuf,
    /// Optional path where the JSON benchmark report will be written.
    pub out_path: Option<PathBuf>,
    /// Number of warm timed iterations per task after one warmup pass.
    pub runs: usize,
    /// Optional explicit external oracle script path overriding `suite.oracle`.
    pub oracle_path: Option<PathBuf>,
    /// Skip invoking the external Python oracle (metrics/lint only).
    pub skip_oracle: bool,
}

/// Result returned by [`run_bench`].
#[derive(Debug, Clone)]
pub struct BenchOutcome {
    /// Process exit code (`0` all passed, `2` CLI/IO error, `3` lint or oracle failure).
    pub exit_code: ExitCode,
    /// Structured JSON benchmark report.
    pub json: Value,
}

fn resolve_relative_to_suite(suite_path: &Path, rel: &str) -> Option<PathBuf> {
    let direct = Path::new(rel);
    if direct.is_absolute() && direct.exists() {
        return Some(direct.to_path_buf());
    }
    let mut dir_opt = suite_path.parent();
    for _ in 0..4 {
        let Some(dir) = dir_opt else {
            break;
        };
        let candidate = dir.join(rel);
        if candidate.exists() {
            return Some(candidate);
        }
        dir_opt = dir.parent();
    }
    None
}

fn estimate_tokens(text: &str) -> usize {
    let byte_est = text.len().div_ceil(3);
    let mut lexical = 0_usize;
    let mut in_word = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if !in_word {
                lexical += 1;
                in_word = true;
            }
        } else {
            in_word = false;
            if !ch.is_whitespace() {
                lexical += 1;
            }
        }
    }
    byte_est.max(lexical)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len().saturating_sub(1) as f64) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn round_2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn synthesize_fallback_typst(task: &TaskSpec) -> String {
    let mut out = format!(
        "#import \"@sculta/doc:0.1.0\": *\n#doc-setup(format: \"{}\", min_font: {}pt)[\n",
        task.format, task.min_font_pt
    );
    let terms = if task.required_terms.is_empty() {
        String::from("Structured verification baseline.")
    } else {
        task.required_terms.join(" ")
    };
    for idx in 1..=task.min_pages.max(1) {
        out.push_str(&format!(
            "  #slide(title: \"{} Page {idx}\")[#card[{}]]\n",
            task.id, terms
        ));
    }
    out.push_str("]\n");
    out
}

fn run_external_oracle(
    oracle_script: &Path,
    pdf_path: &Path,
    task: &TaskSpec,
) -> Result<Value, String> {
    let mut cmd = Command::new("python3");
    cmd.arg(oracle_script)
        .arg(pdf_path)
        .arg("--min-pages")
        .arg(task.min_pages.to_string())
        .arg("--min-font-pt")
        .arg(format!("{:.1}", task.min_font_pt));

    for term in &task.required_terms {
        cmd.arg("--require-term").arg(term);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("failed to launch oracle `{}`: {e}", oracle_script.display()))?;

    let code = output.status.code().unwrap_or(2);
    if code == 2 {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("oracle CLI/IO error: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str::<Value>(&stdout).map_err(|e| {
        format!(
            "invalid JSON from oracle `{}`: {e}",
            oracle_script.display()
        )
    })
}

/// Executes every task defined in `opts.suite_path` and emits a standardized Gate report.
pub fn run_bench(opts: &BenchOptions) -> BenchOutcome {
    let canonical_suite =
        fs::canonicalize(&opts.suite_path).unwrap_or_else(|_| opts.suite_path.clone());
    let raw_suite = match fs::read_to_string(&canonical_suite) {
        Ok(s) => s,
        Err(e) => {
            return BenchOutcome {
                exit_code: ExitCode::CliIoError,
                json: json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": format!("failed to read suite `{}`: {e}", opts.suite_path.display()),
                }),
            };
        }
    };

    let suite: SuiteSpec = match serde_json::from_str(&raw_suite) {
        Ok(parsed) => parsed,
        Err(e) => {
            return BenchOutcome {
                exit_code: ExitCode::CliIoError,
                json: json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": format!("invalid suite JSON `{}`: {e}", opts.suite_path.display()),
                }),
            };
        }
    };

    if suite.tasks.is_empty() {
        return BenchOutcome {
            exit_code: ExitCode::CliIoError,
            json: json!({
                "ok": false,
                "tool": TOOL_NAME,
                "error": "benchmark suite contains zero tasks",
            }),
        };
    }

    let oracle_script = if opts.skip_oracle {
        None
    } else if let Some(ref p) = opts.oracle_path {
        if !p.is_file() {
            return BenchOutcome {
                exit_code: ExitCode::CliIoError,
                json: json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": format!("oracle script not found: `{}`", p.display()),
                }),
            };
        }
        Some(p.clone())
    } else if let Some(ref rel) = suite.oracle {
        match resolve_relative_to_suite(&canonical_suite, rel) {
            Some(found) if found.is_file() => Some(found),
            _ => {
                return BenchOutcome {
                    exit_code: ExitCode::CliIoError,
                    json: json!({
                        "ok": false,
                        "tool": TOOL_NAME,
                        "error": format!("suite oracle `{rel}` could not be located relative to suite"),
                    }),
                };
            }
        }
    } else {
        None
    };

    let runs_n = opts.runs.max(1);
    let temp_root = std::env::temp_dir().join(format!(
        "sculta_doc_bench_{}_{}",
        suite.suite,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp_root);
    if let Err(e) = fs::create_dir_all(&temp_root) {
        return BenchOutcome {
            exit_code: ExitCode::CliIoError,
            json: json!({
                "ok": false,
                "tool": TOOL_NAME,
                "error": format!("failed to create temp run dir: {e}"),
            }),
        };
    }

    let mut task_reports = Vec::with_capacity(suite.tasks.len());
    let mut all_p50_ms = Vec::with_capacity(suite.tasks.len());
    let mut all_latencies_ms = Vec::with_capacity(suite.tasks.len() * runs_n);
    let mut total_tokens = 0_usize;
    let mut internal_passed = 0_usize;
    let mut oracle_passed = 0_usize;

    for task in &suite.tasks {
        let (code, root_dir) = if let Some(ref rel) = task.sculta_fixture {
            let Some(abs) = resolve_relative_to_suite(&canonical_suite, rel) else {
                let _ = fs::remove_dir_all(&temp_root);
                return BenchOutcome {
                    exit_code: ExitCode::CliIoError,
                    json: json!({
                        "ok": false,
                        "tool": TOOL_NAME,
                        "error": format!("missing sculta_fixture `{rel}` for task `{}`", task.id),
                    }),
                };
            };
            let src = match fs::read_to_string(&abs) {
                Ok(s) => s,
                Err(e) => {
                    let _ = fs::remove_dir_all(&temp_root);
                    return BenchOutcome {
                        exit_code: ExitCode::CliIoError,
                        json: json!({
                            "ok": false,
                            "tool": TOOL_NAME,
                            "error": format!("failed to read `{}`: {e}", abs.display()),
                        }),
                    };
                }
            };
            (src, abs.parent().map(Path::to_path_buf))
        } else {
            (synthesize_fallback_typst(task), None)
        };

        let source_tokens = estimate_tokens(&code);
        total_tokens += source_tokens;

        let pdf_path = temp_root.join(format!("{}.pdf", task.id));
        let grid_path = temp_root.join(format!("{}_grid.png", task.id));
        let out_vec = vec![
            pdf_path.display().to_string(),
            grid_path.display().to_string(),
        ];

        // Warmup run (cold/first-compile initialization).
        let mut session = DocSession::with_root(root_dir);
        let warmup = session.eval(EvalRequest {
            code: code.clone(),
            out: out_vec.clone(),
            pages: Some(String::from("grid")),
            size: DEFAULT_PROOF_SIZE_PX,
            ..EvalRequest::default()
        });

        let mut run_ms = Vec::with_capacity(runs_n);
        let mut final_outcome = warmup;
        for _ in 0..runs_n {
            let t0 = Instant::now();
            final_outcome = session.eval(EvalRequest {
                code: code.clone(),
                out: out_vec.clone(),
                pages: Some(String::from("grid")),
                size: DEFAULT_PROOF_SIZE_PX,
                ..EvalRequest::default()
            });
            run_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }

        let mut sorted_ms = run_ms.clone();
        sorted_ms.sort_by(f64::total_cmp);
        let p50 = percentile(&sorted_ms, 0.50);
        let p95 = percentile(&sorted_ms, 0.95);
        let mean = run_ms.iter().sum::<f64>() / (run_ms.len() as f64);
        all_p50_ms.push(p50);
        all_latencies_ms.extend(run_ms);

        let internal_ok = final_outcome.exit_code == ExitCode::Success;
        if internal_ok {
            internal_passed += 1;
        }

        let oracle_val = if let Some(ref oracle_bin) = oracle_script {
            if pdf_path.is_file() {
                match run_external_oracle(oracle_bin, &pdf_path, task) {
                    Ok(v) => {
                        if v.get("ok").and_then(Value::as_bool) == Some(true) {
                            oracle_passed += 1;
                        }
                        Some(v)
                    }
                    Err(err) => {
                        let _ = fs::remove_dir_all(&temp_root);
                        return BenchOutcome {
                            exit_code: ExitCode::CliIoError,
                            json: json!({
                                "ok": false,
                                "tool": TOOL_NAME,
                                "error": err,
                            }),
                        };
                    }
                }
            } else {
                Some(json!({
                    "ok": false,
                    "errors": [{ "code": "MISSING_PDF", "message": "eval did not produce PDF" }]
                }))
            }
        } else {
            None
        };

        task_reports.push(json!({
            "id": task.id,
            "category": task.category,
            "format": task.format,
            "internal_ok": internal_ok,
            "source_tokens": source_tokens,
            "p50_ms": round_2(p50),
            "p95_ms": round_2(p95),
            "mean_ms": round_2(mean),
            "eval_summary": final_outcome.json.get("summary"),
            "oracle": oracle_val,
        }));
    }

    let _ = fs::remove_dir_all(&temp_root);

    let total = suite.tasks.len();
    all_latencies_ms.sort_by(f64::total_cmp);
    all_p50_ms.sort_by(f64::total_cmp);
    let suite_p50 = percentile(&all_latencies_ms, 0.50);
    let suite_p95 = percentile(&all_latencies_ms, 0.95);
    let mean_tokens = total_tokens as f64 / total as f64;
    let internal_rate = internal_passed as f64 / total as f64;
    let oracle_rate = if oracle_script.is_some() {
        Some(round_2((oracle_passed as f64 / total as f64) * 100.0))
    } else {
        None
    };

    let all_ok = internal_passed == total && (oracle_script.is_none() || oracle_passed == total);

    let report = json!({
        "ok": all_ok,
        "tool": TOOL_NAME,
        "suite": suite.suite,
        "suite_version": suite.version,
        "runs_per_task": runs_n,
        "tasks_total": total,
        "internal_passed": internal_passed,
        "internal_pass_rate_pct": round_2(internal_rate * 100.0),
        "oracle_verified": oracle_script.is_some(),
        "oracle_passed": if oracle_script.is_some() { Some(oracle_passed) } else { None },
        "oracle_pass_rate_pct": oracle_rate,
        "warm_p50_ms": round_2(suite_p50),
        "warm_p95_ms": round_2(suite_p95),
        "median_task_p50_ms": round_2(percentile(&all_p50_ms, 0.50)),
        "mean_source_tokens": round_2(mean_tokens),
        "tasks": task_reports,
    });

    if let Some(ref out_path) = opts.out_path {
        if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty())
            && let Err(e) = fs::create_dir_all(parent)
        {
            return BenchOutcome {
                exit_code: ExitCode::CliIoError,
                json: json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": format!("failed to create output dir `{}`: {e}", parent.display()),
                }),
            };
        }
        let mut pretty = serde_json::to_string_pretty(&report).unwrap_or_default();
        pretty.push('\n');
        if let Err(e) = fs::write(out_path, pretty) {
            return BenchOutcome {
                exit_code: ExitCode::CliIoError,
                json: json!({
                    "ok": false,
                    "tool": TOOL_NAME,
                    "error": format!("failed to write report `{}`: {e}", out_path.display()),
                }),
            };
        }
    }

    BenchOutcome {
        exit_code: if all_ok {
            ExitCode::Success
        } else {
            ExitCode::StrictLintFailure
        },
        json: report,
    }
}

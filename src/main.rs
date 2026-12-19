//! CLI entrypoint for `sculta-doc`.

use std::fs;
use std::io::{self, Read};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sculta_core::mcp::{ExitCode, serve_stdio};
use sculta_core::meta::lock_path_for;
use sculta_core::proof::DEFAULT_PROOF_SIZE_PX;
use sculta_doc::TOOL_NAME;
use sculta_doc::bench::{BenchOptions, run_bench};
use sculta_doc::mcp::ScultaDocMcp;
use sculta_doc::session::{
    DocSession, DocState, EvalRequest, ExportRequest, InspectRequest, topic_reference,
};

#[derive(Parser)]
#[command(
    name = "sculta-doc",
    version,
    about = "Pure-Rust Typst document & deck synthesizer"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compile Typst source, run structural lints, and optionally export artifacts
    Eval {
        /// Source file path or `-` for stdin
        file: String,
        /// Enforce strict rollback on lint failures (default behavior)
        #[arg(long, conflicts_with = "no_strict")]
        strict: bool,
        /// Disable strict rollback on lint failures
        #[arg(long)]
        no_strict: bool,
        /// Disable deterministic structural lints
        #[arg(long)]
        no_lint: bool,
        /// Require exactly N compiled pages before exporting. A mismatch exits with code 3 even with --no-strict or --no-lint.
        #[arg(long, value_name = "N")]
        expected_pages: Option<NonZeroU32>,
        /// Root directory for resolving relative .typ includes and assets
        #[arg(long, value_name = "DIR")]
        root: Option<PathBuf>,
        /// Explicit ISO UTC date (YYYY-MM-DD) for draft #datetime.today()
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Option<String>,
        /// Explicit .sculta-lock.json lockfile path
        #[arg(long, value_name = "PATH")]
        lock: Option<PathBuf>,
        /// Export paths (.pdf, .svg, .png); repeatable
        #[arg(long = "out", value_name = "PATH")]
        out: Vec<String>,
        /// Optional page selection (e.g. "1,3-4" or "grid")
        #[arg(long)]
        pages: Option<String>,
        /// Longest-edge PNG proof pixel dimension
        #[arg(long, default_value_t = DEFAULT_PROOF_SIZE_PX)]
        size: u32,
        /// Emit compact JSON envelope
        #[arg(long)]
        json: bool,
    },
    /// Inspect document metrics, lints, or lazy @sculta/doc topics
    Inspect {
        /// Optional source file path or `-` for stdin
        file: Option<String>,
        /// Include lint diagnostics
        #[arg(long)]
        lint: bool,
        /// Root directory for resolving relative .typ includes and assets
        #[arg(long, value_name = "DIR")]
        root: Option<PathBuf>,
        /// Explicit ISO UTC date (YYYY-MM-DD) for draft #datetime.today()
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Option<String>,
        /// Explicit .sculta-lock.json lockfile path
        #[arg(long, value_name = "PATH")]
        lock: Option<PathBuf>,
        /// Filter to 1-based page number
        #[arg(long)]
        page: Option<u32>,
        /// Filter to semantic target identifier
        #[arg(long)]
        target: Option<String>,
        /// Lazy stdlib reference topic (recipes|primitives|themes|layouts|lints|sidecars|versioning)
        #[arg(long)]
        topic: Option<String>,
        /// Emit JSON output
        #[arg(long)]
        json: bool,
    },
    /// Export compiled document to PDF, SVG, or PNG + .sculta-meta.json
    Export {
        /// Source file path or `-` for stdin
        file: String,
        /// Output paths (.pdf, .svg, .png); repeatable
        #[arg(long = "out", required = true, value_name = "PATH")]
        out: Vec<String>,
        /// Root directory for resolving relative .typ includes and assets
        #[arg(long, value_name = "DIR")]
        root: Option<PathBuf>,
        /// Explicit ISO UTC date (YYYY-MM-DD) for draft #datetime.today()
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Option<String>,
        /// Explicit .sculta-lock.json lockfile path
        #[arg(long, value_name = "PATH")]
        lock: Option<PathBuf>,
        /// Optional page selection (e.g. "1,3-4" or "grid")
        #[arg(long)]
        pages: Option<String>,
        /// Longest-edge PNG pixel dimension
        #[arg(long, default_value_t = DEFAULT_PROOF_SIZE_PX)]
        size: u32,
        /// Suppress writing .sculta-meta.json sidecar files
        #[arg(long)]
        no_meta: bool,
    },
    /// Lock a clean `status: "final"` document version into <file>.sculta-lock.json
    Finalize {
        /// Source file path
        file: String,
        /// Root directory for resolving relative .typ includes and assets
        #[arg(long, value_name = "DIR")]
        root: Option<PathBuf>,
        /// Explicit version check/override (if omitted, reads #doc-setup version)
        #[arg(long)]
        version: Option<String>,
        /// Explicit pinned UTC date check/override (YYYY-MM-DD)
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Option<String>,
        /// Explicit .sculta-lock.json lockfile path
        #[arg(long, value_name = "PATH")]
        lock: Option<PathBuf>,
        /// Emit pretty JSON output
        #[arg(long)]
        json: bool,
    },
    /// Run the 4-tool stdio JSON-RPC 2.0 MCP server
    Mcp {
        /// Serve over stdin/stdout (default transport)
        #[arg(long)]
        stdio: bool,
        /// Workspace root directory for local .typ includes, assets, and lockfile (or SCULTA_DOC_ROOT env)
        #[arg(long, value_name = "DIR")]
        root: Option<PathBuf>,
    },
    /// Print concise @sculta/doc authoring spec and copy-ready recipes
    Spec {
        /// Reference topic (recipes|primitives|themes|layouts|lints|sidecars|versioning)
        #[arg(long)]
        topic: Option<String>,
        /// Emit pretty JSON output
        #[arg(long)]
        json: bool,
    },
    /// Run Gate benchmark suite paired with an independent external oracle
    Bench {
        /// Benchmark suite JSON path
        suite: PathBuf,
        /// Optional benchmark report JSON output path
        #[arg(long)]
        out: Option<PathBuf>,
        /// Number of warm iterations per task
        #[arg(long, default_value_t = 5)]
        runs: usize,
        /// Optional explicit external oracle script path overriding suite.oracle
        #[arg(long)]
        oracle: Option<PathBuf>,
        /// Skip external oracle execution (internal compile + lint timing only)
        #[arg(long)]
        skip_oracle: bool,
    },
}

struct InputSpec {
    code: String,
    root_dir: Option<PathBuf>,
    lock_path: Option<PathBuf>,
}

fn validate_root_dir(dir: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    let Some(path) = dir else {
        return Ok(None);
    };
    let canonical = fs::canonicalize(&path)
        .map_err(|e| format!("invalid root directory `{}`: {e}", path.display()))?;
    if !canonical.is_dir() {
        return Err(format!(
            "root path `{}` is not a directory",
            canonical.display()
        ));
    }
    Ok(Some(canonical))
}

fn read_input(
    spec: &str,
    explicit_root: Option<PathBuf>,
    explicit_lock: Option<PathBuf>,
) -> Result<InputSpec, String> {
    let validated_root = validate_root_dir(explicit_root)?;
    if spec == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed to read stdin: {e}"))?;
        Ok(InputSpec {
            code: buf,
            root_dir: validated_root,
            lock_path: explicit_lock,
        })
    } else {
        let path = Path::new(spec);
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
        let inferred_root = path.parent().map(|p| {
            if p.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                p.to_path_buf()
            }
        });
        let root_dir = validated_root.or(inferred_root);
        let lock_path = explicit_lock.or_else(|| Some(lock_path_for(path)));
        Ok(InputSpec {
            code: text,
            root_dir,
            lock_path,
        })
    }
}

fn run() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(parsed) => parsed,
        Err(err) => {
            let code = match err.kind() {
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion => {
                    ExitCode::Success
                }
                _ => ExitCode::CliIoError,
            };
            let _ = err.print();
            return code;
        }
    };

    match cli.command {
        Commands::Eval {
            file,
            strict,
            no_strict,
            no_lint,
            expected_pages,
            root,
            date,
            lock,
            out,
            pages,
            size,
            json,
        } => {
            let _ = strict;
            let input = match read_input(&file, root, lock) {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    return ExitCode::CliIoError;
                }
            };
            let mut session = DocSession::new();
            let outcome = session.eval_with_expected_pages(
                EvalRequest {
                    code: input.code,
                    root_dir: input.root_dir,
                    date,
                    lock_path: input.lock_path,
                    strict: !no_strict,
                    lint: !no_lint,
                    out,
                    pages,
                    size,
                },
                expected_pages,
            );
            if json || outcome.exit_code != ExitCode::Success {
                let text = serde_json::to_string_pretty(&outcome.json).unwrap_or_default();
                if outcome.exit_code == ExitCode::Success {
                    println!("{text}");
                } else {
                    eprintln!("{text}");
                }
            } else {
                println!(
                    "{}",
                    serde_json::to_string(&outcome.json).unwrap_or_default()
                );
            }
            outcome.exit_code
        }
        Commands::Inspect {
            file,
            lint,
            root,
            date,
            lock,
            page,
            target,
            topic,
            json,
        } => {
            let mut session = DocSession::new();
            if let Some(spec) = file {
                let input = match read_input(&spec, root, lock) {
                    Ok(v) => v,
                    Err(err) => {
                        eprintln!("{TOOL_NAME}: {err}");
                        return ExitCode::CliIoError;
                    }
                };
                let outcome = session.eval(EvalRequest {
                    code: input.code,
                    root_dir: input.root_dir,
                    date,
                    lock_path: input.lock_path,
                    strict: false,
                    lint: true,
                    ..EvalRequest::default()
                });
                if outcome.exit_code == ExitCode::EvalError {
                    eprintln!(
                        "{}",
                        serde_json::to_string_pretty(&outcome.json).unwrap_or_default()
                    );
                    return ExitCode::EvalError;
                }
            }

            match session.inspect(InspectRequest {
                lint,
                page,
                target,
                topic,
            }) {
                Ok(val) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default());
                    } else {
                        println!("{}", serde_json::to_string(&val).unwrap_or_default());
                    }
                    ExitCode::Success
                }
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    ExitCode::EvalError
                }
            }
        }
        Commands::Export {
            file,
            out,
            root,
            date,
            lock,
            pages,
            size,
            no_meta,
        } => {
            let input = match read_input(&file, root, lock) {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    return ExitCode::CliIoError;
                }
            };
            let state = DocState {
                source: input.code,
                root_dir: input.root_dir,
                lock_path: input.lock_path,
                date_override: date,
            };
            match DocSession::new().export_source(
                &state,
                ExportRequest {
                    paths: out,
                    pages,
                    size,
                    emit_meta: !no_meta,
                },
            ) {
                Ok(exported) => {
                    println!(
                        "{}",
                        serde_json::to_string(&exported.json).unwrap_or_default()
                    );
                    ExitCode::Success
                }
                Err(err) => {
                    eprintln!(
                        "{}",
                        serde_json::to_string_pretty(&err.json).unwrap_or_default()
                    );
                    err.exit_code
                }
            }
        }
        Commands::Finalize {
            file,
            root,
            version,
            date,
            lock,
            json,
        } => {
            if file == "-" && lock.is_none() {
                eprintln!("{TOOL_NAME}: `finalize` from stdin requires explicit `--lock <PATH>`");
                return ExitCode::CliIoError;
            }
            let input = match read_input(&file, root, lock) {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    return ExitCode::CliIoError;
                }
            };
            let mut session = DocSession::new();
            let eval_out = session.eval(EvalRequest {
                code: input.code,
                root_dir: input.root_dir,
                date: date.clone(),
                lock_path: input.lock_path.clone(),
                strict: true,
                lint: true,
                ..EvalRequest::default()
            });
            if eval_out.exit_code != ExitCode::Success {
                eprintln!(
                    "{}",
                    serde_json::to_string_pretty(&eval_out.json).unwrap_or_default()
                );
                return eval_out.exit_code;
            }
            match session.finalize(version, date, input.lock_path) {
                Ok(val) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default());
                    } else {
                        println!("{}", serde_json::to_string(&val).unwrap_or_default());
                    }
                    ExitCode::Success
                }
                Err((code, val)) => {
                    eprintln!("{}", serde_json::to_string_pretty(&val).unwrap_or_default());
                    code
                }
            }
        }
        Commands::Mcp { stdio: _, root } => {
            let effective_root = root.or_else(|| {
                std::env::var_os("SCULTA_DOC_ROOT")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
            });
            let validated = match validate_root_dir(effective_root) {
                Ok(r) => r,
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    return ExitCode::CliIoError;
                }
            };
            let mut server = ScultaDocMcp::with_root(validated);
            if let Err(err) = serve_stdio(&mut server) {
                eprintln!("{TOOL_NAME} mcp I/O error: {err}");
                return ExitCode::CliIoError;
            }
            ExitCode::Success
        }
        Commands::Spec { topic, json } => {
            let val = topic_reference(topic.as_deref().unwrap_or("recipes"));
            if val.get("ok").and_then(serde_json::Value::as_bool) == Some(false) {
                eprintln!("{}", serde_json::to_string_pretty(&val).unwrap_or_default());
                return ExitCode::CliIoError;
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default());
            } else {
                println!("{}", serde_json::to_string(&val).unwrap_or_default());
            }
            ExitCode::Success
        }
        Commands::Bench {
            suite,
            out,
            runs,
            oracle,
            skip_oracle,
        } => {
            let outcome = run_bench(&BenchOptions {
                suite_path: suite,
                out_path: out,
                runs,
                oracle_path: oracle,
                skip_oracle,
            });
            let pretty = serde_json::to_string_pretty(&outcome.json).unwrap_or_default();
            if outcome.exit_code == ExitCode::Success {
                println!("{pretty}");
            } else {
                eprintln!("{pretty}");
            }
            outcome.exit_code
        }
    }
}

fn main() -> std::process::ExitCode {
    run().into()
}

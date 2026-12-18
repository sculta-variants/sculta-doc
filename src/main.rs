//! CLI entrypoint for `sculta-doc`.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sculta_core::mcp::{ExitCode, serve_stdio};
use sculta_core::proof::DEFAULT_PROOF_SIZE_PX;
use sculta_doc::TOOL_NAME;
use sculta_doc::mcp::ScultaDocMcp;
use sculta_doc::session::{DocSession, EvalRequest, ExportRequest, InspectRequest};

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
        /// Disable strict rollback on lint failures
        #[arg(long)]
        no_strict: bool,
        /// Disable deterministic structural lints
        #[arg(long)]
        no_lint: bool,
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
        /// Filter to 1-based page number
        #[arg(long)]
        page: Option<u32>,
        /// Filter to semantic target identifier
        #[arg(long)]
        target: Option<String>,
        /// Lazy stdlib reference topic (primitives|themes|layouts|lints|sidecars)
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
    /// Run the 4-tool stdio JSON-RPC 2.0 MCP server
    Mcp {
        /// Serve over stdin/stdout (default transport)
        #[arg(long)]
        stdio: bool,
    },
    /// Run Gate 1 benchmark suite (housed in sculta-bench; wired in Week 4)
    Bench {
        /// Benchmark suite JSON path
        suite: PathBuf,
        /// Optional benchmark report output path
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn read_input(spec: &str) -> Result<(String, Option<PathBuf>), String> {
    if spec == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed to read stdin: {e}"))?;
        Ok((buf, None))
    } else {
        let path = Path::new(spec);
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
        let root_dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf);
        Ok((text, root_dir))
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
            no_strict,
            no_lint,
            out,
            pages,
            size,
            json,
        } => {
            let (code, root_dir) = match read_input(&file) {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    return ExitCode::CliIoError;
                }
            };
            let mut session = DocSession::new();
            let outcome = session.eval(EvalRequest {
                code,
                root_dir,
                strict: !no_strict,
                lint: !no_lint,
                out,
                pages,
                size,
            });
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
            page,
            target,
            topic,
            json,
        } => {
            let mut session = DocSession::new();
            if let Some(spec) = file {
                let (code, root_dir) = match read_input(&spec) {
                    Ok(v) => v,
                    Err(err) => {
                        eprintln!("{TOOL_NAME}: {err}");
                        return ExitCode::CliIoError;
                    }
                };
                let outcome = session.eval(EvalRequest {
                    code,
                    root_dir,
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
            pages,
            size,
            no_meta,
        } => {
            let (code, root_dir) = match read_input(&file) {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    return ExitCode::CliIoError;
                }
            };
            let mut session = DocSession::new();
            let eval_out = session.eval(EvalRequest {
                code,
                root_dir,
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
            match session.export(ExportRequest {
                paths: out,
                pages,
                size,
                emit_meta: !no_meta,
            }) {
                Ok(exported) => {
                    println!(
                        "{}",
                        serde_json::to_string(&exported.json).unwrap_or_default()
                    );
                    ExitCode::Success
                }
                Err(err) => {
                    eprintln!("{TOOL_NAME}: {err}");
                    ExitCode::CliIoError
                }
            }
        }
        Commands::Mcp { stdio: _ } => {
            let mut server = ScultaDocMcp::new();
            if let Err(err) = serve_stdio(&mut server) {
                eprintln!("{TOOL_NAME} mcp I/O error: {err}");
                return ExitCode::CliIoError;
            }
            ExitCode::Success
        }
        Commands::Bench { suite, out } => {
            eprintln!(
                "{TOOL_NAME}: benchmark runner for `{}`{} is wired in Stage 1 Week 4 (see sculta-bench).",
                suite.display(),
                out.map(|p| format!(" -> `{}`", p.display()))
                    .unwrap_or_default()
            );
            ExitCode::CliIoError
        }
    }
}

fn main() -> std::process::ExitCode {
    run().into()
}

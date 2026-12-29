//! Omni-Rust compiler/LSP orchestrator CLI (`omni-rustc`).
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use omni_rust_borrow::{extract_borrow_loan_graphs, parse_rustc_json_diagnostics, rank_repairs};
use omni_rust_compiler::cal::{check_workspace, inspect_mir_file};
use omni_rust_compiler::impact::plan_impact;
use omni_rust_compiler::layout::inspect_type_layouts;
use omni_rust_compiler::lsp_daemon::LspSession;
use omni_rust_compiler::speculate::{PatchProposal, speculate_patches};
use omni_rust_core::schema::{Edition, RustVersion};
use serde_json::{Value, json};

const EXIT_OK: u8 = 0;
const EXIT_ERR: u8 = 1;

#[derive(Debug, Parser)]
#[command(
    name = "omni-rustc",
    version,
    about = "Omni-Rust CAL compiler, borrow-graph, LSP hole, speculative overlay, MIR, layout, and impact CLI."
)]
struct Cli {
    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run CAL `cargo check` enriched with borrow loan graphs and structural repairs.
    Check {
        /// Workspace directory to check.
        path: PathBuf,
        /// Optional requested MSRV override.
        #[arg(long)]
        msrv: Option<String>,
    },
    /// Parse rustc JSON diagnostics into loan graphs and ranked repairs.
    Borrow {
        /// Inline rustc JSON lines or path to a file.
        json_or_file: String,
        /// Optional source file for patch synthesis context.
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Query a typed hole via warm `rust-analyzer` LSP session (1-based line and col).
    Hole {
        /// Rust source file.
        file: PathBuf,
        /// 1-based line number.
        line: u32,
        /// 1-based column number.
        col: u32,
        /// Workspace root containing `Cargo.toml`.
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },
    /// Evaluate candidate patches in isolated temporary overlays.
    Speculate {
        /// Workspace root directory.
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
        /// JSON array of `PatchProposal` objects or path to JSON file.
        #[arg(long)]
        proposals: String,
        /// Optional MSRV override.
        #[arg(long)]
        msrv: Option<String>,
    },
    /// Emit and summarize MIR for a standalone Rust file.
    Mir {
        /// Rust source file.
        file: PathBuf,
        /// Rust edition.
        #[arg(long, default_value = "2024")]
        edition: String,
        /// Optional MSRV override.
        #[arg(long)]
        msrv: Option<String>,
    },
    /// Inspect exact type sizes, alignments, field offsets, and padding waste.
    Layout {
        /// Rust source file containing the type definitions.
        #[arg(long)]
        file: Option<PathBuf>,
        /// Inline Rust source snippet.
        #[arg(long)]
        source: Option<String>,
        /// Comma-separated type names.
        #[arg(long, value_delimiter = ',')]
        types: Vec<String>,
        /// Rust edition.
        #[arg(long, default_value = "2024")]
        edition: String,
    },
    /// Compute transitive reverse-dependency blast radius and targeted nextest command.
    Impact {
        /// Changed file paths.
        #[arg(required = true)]
        files: Vec<String>,
        /// Workspace root directory.
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(EXIT_ERR)
        }
    }
}

fn run(cli: Cli) -> Result<u8> {
    let json_mode = cli.json;
    match cli.command {
        Commands::Check { path, msrv } => {
            let msrv_v = msrv.as_deref().map(RustVersion::from_str).transpose()?;
            let report = check_workspace(&path, msrv_v)?;
            let passed = report.passed;
            emit(json_mode, &serde_json::to_value(&report)?)?;
            Ok(if passed { EXIT_OK } else { EXIT_ERR })
        }
        Commands::Borrow {
            json_or_file,
            source,
        } => {
            let raw = read_inline_or_file(&json_or_file)?;
            let src_text = source.map(fs::read_to_string).transpose()?;
            let diags = parse_rustc_json_diagnostics(&raw);
            let graphs = extract_borrow_loan_graphs(&diags);
            let repairs: Vec<Value> = graphs
                .iter()
                .map(|g| {
                    json!({
                        "error_code": g.error_code,
                        "graph": g,
                        "repairs": rank_repairs(g, src_text.as_deref()),
                    })
                })
                .collect();
            emit(
                json_mode,
                &json!({
                    "diagnostics_count": diags.len(),
                    "loan_graphs": graphs,
                    "repairs": repairs,
                }),
            )?;
            Ok(EXIT_OK)
        }
        Commands::Hole {
            file,
            line,
            col,
            workspace,
        } => {
            let mut session = LspSession::start(&workspace)?;
            let res =
                session.query_typed_hole(&file, line.saturating_sub(1), col.saturating_sub(1));
            session.shutdown();
            let hole = res?;
            emit(json_mode, &serde_json::to_value(&hole)?)?;
            Ok(EXIT_OK)
        }
        Commands::Speculate {
            workspace,
            proposals,
            msrv,
        } => {
            let raw = read_inline_or_file(&proposals)?;
            let parsed: Vec<PatchProposal> = serde_json::from_str(&raw)
                .context("proposals must be a JSON array of PatchProposal objects")?;
            let msrv_v = msrv.as_deref().map(RustVersion::from_str).transpose()?;
            let report = speculate_patches(&workspace, &parsed, msrv_v)?;
            emit(json_mode, &serde_json::to_value(&report)?)?;
            Ok(EXIT_OK)
        }
        Commands::Mir {
            file,
            edition,
            msrv,
        } => {
            let ed = Edition::from_str(&edition)?;
            let msrv_v = msrv.as_deref().map(RustVersion::from_str).transpose()?;
            let summaries = inspect_mir_file(&file, ed, msrv_v)?;
            emit(json_mode, &serde_json::to_value(&summaries)?)?;
            Ok(EXIT_OK)
        }
        Commands::Layout {
            file,
            source,
            types,
            edition,
        } => {
            if types.is_empty() {
                bail!("--types must list at least one type name");
            }
            let src = match (file, source) {
                (Some(path), _) => fs::read_to_string(&path)
                    .with_context(|| format!("read layout source '{}'", path.display()))?,
                (None, Some(inline)) => inline,
                (None, None) => bail!("provide either --file <path> or --source <snippet>"),
            };
            let ed = Edition::from_str(&edition)?;
            let refs: Vec<&str> = types.iter().map(String::as_str).collect();
            let reports = inspect_type_layouts(&src, &refs, ed)?;
            emit(json_mode, &serde_json::to_value(&reports)?)?;
            Ok(EXIT_OK)
        }
        Commands::Impact { files, workspace } => {
            let plan = plan_impact(&workspace, &files)?;
            emit(json_mode, &serde_json::to_value(&plan)?)?;
            Ok(EXIT_OK)
        }
    }
}

fn emit(_json_mode: bool, value: &Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn read_inline_or_file(raw: &str) -> Result<String> {
    let path = Path::new(raw);
    if path.is_file() {
        fs::read_to_string(path).with_context(|| format!("read file '{}'", path.display()))
    } else {
        Ok(raw.to_owned())
    }
}

//! Omni-Rust toolchain and Upstream Inbox CLI (`omni-rustup`).
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use omni_rust_core::schema::{Edition, RustVersion};
use omni_rust_up::doctor::run_doctor;
use omni_rust_up::resolver::{resolve_for_channel, resolve_for_workspace};
use omni_rust_up::upstream::{AI_POLICY_REFERENCE, AUTO_SUBMIT_FORBIDDEN, package_upstream_draft};
use omni_rust_up::watchdog::{run_matrix, watch_version_delta_for_edition};
use serde_json::{Value, json};

const EXIT_OK: u8 = 0;
const EXIT_ERR: u8 = 1;
const EXIT_POLICY: u8 = 3;

#[derive(Debug, Parser)]
#[command(
    name = "omni-rustup",
    version,
    about = "Omni-Rust toolchain resolver, host doctor, compatibility matrix, and Upstream Inbox."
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
    /// Audit host hardware, PATH shadowing, rustup toolchains, LLVM, and companion tools.
    Doctor {
        /// Workspace path to inspect.
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
    /// Resolve the best installed rustup toolchain for a workspace, MSRV, or channel.
    Resolve {
        /// Optional requested MSRV (e.g., `1.88.0`).
        #[arg(long)]
        msrv: Option<String>,
        /// Optional explicit toolchain channel (e.g., `stable`, `nightly`).
        #[arg(long)]
        channel: Option<String>,
        /// Workspace directory.
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
    /// Run `cargo check` across every installed rustup toolchain.
    Matrix {
        /// Workspace directory.
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Extra arguments passed to `cargo check`.
        #[arg(long, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<String>,
    },
    /// List idiomatic migration recipes unlocked between two MSRV versions.
    Watch {
        /// Starting Rust version.
        #[arg(long)]
        from: String,
        /// Target Rust version.
        #[arg(long)]
        to: String,
        /// Rust edition context.
        #[arg(long, default_value = "2024")]
        edition: String,
    },
    /// Policy-locked Upstream Inbox (`draft` writes locally; `submit` always fails).
    Upstream {
        #[command(subcommand)]
        action: UpstreamCommands,
    },
}

#[derive(Debug, Args)]
struct DraftArgs {
    /// Draft kind (e.g., `ice`, `diagnostic`, `miscompile`).
    #[arg(long, default_value = "diagnostic")]
    kind: String,
    /// Draft title.
    #[arg(long)]
    title: String,
    /// Concise reproduction summary.
    #[arg(long)]
    summary: String,
    /// Path to MCVE file or inline Rust snippet.
    #[arg(long)]
    mcve: String,
    /// Local Upstream Inbox directory.
    #[arg(long, default_value = ".omni-rust/upstream-inbox")]
    inbox: PathBuf,
    /// Optional rustc version string.
    #[arg(long)]
    rustc_version: Option<String>,
    /// Optional regressed commit SHA.
    #[arg(long)]
    bisect: Option<String>,
}

#[derive(Debug, Subcommand)]
enum UpstreamCommands {
    /// Package a human-review-only draft inside the local Upstream Inbox.
    Draft(Box<DraftArgs>),
    /// Always refused under the August 2026 rust-lang/rust LLM/AI Contribution Policy.
    Submit,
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
        Commands::Doctor { path } => {
            let report = run_doctor(&path)?;
            emit(json_mode, &serde_json::to_value(&report)?)?;
            Ok(EXIT_OK)
        }
        Commands::Resolve {
            msrv,
            channel,
            path,
        } => {
            let resolved = if let Some(ch) = channel {
                resolve_for_channel(&ch)?
            } else {
                let msrv_v = msrv.as_deref().map(RustVersion::from_str).transpose()?;
                resolve_for_workspace(&path, msrv_v)?
            };
            emit(json_mode, &serde_json::to_value(&resolved)?)?;
            Ok(EXIT_OK)
        }
        Commands::Matrix { path, args } => {
            let report = run_matrix(&path, &args)?;
            let all_passed = report.all_required_ok();
            emit(json_mode, &serde_json::to_value(&report)?)?;
            Ok(if all_passed { EXIT_OK } else { EXIT_ERR })
        }
        Commands::Watch { from, to, edition } => {
            let from_v = RustVersion::from_str(&from)?;
            let to_v = RustVersion::from_str(&to)?;
            let ed = Edition::from_str(&edition)?;
            let delta = watch_version_delta_for_edition(from_v, to_v, ed);
            emit(json_mode, &serde_json::to_value(&delta)?)?;
            Ok(EXIT_OK)
        }
        Commands::Upstream { action } => match action {
            UpstreamCommands::Draft(args) => {
                let DraftArgs {
                    kind,
                    title,
                    summary,
                    mcve,
                    inbox,
                    rustc_version,
                    bisect,
                } = *args;
                let mcve_src = read_inline_or_file(&mcve)?;
                let orig_lines = mcve_src.lines().count();
                let draft = package_upstream_draft(
                    &kind,
                    &title,
                    &summary,
                    &mcve_src,
                    orig_lines,
                    rustc_version,
                    bisect,
                    &inbox,
                )?;
                emit(json_mode, &serde_json::to_value(&draft)?)?;
                Ok(EXIT_OK)
            }
            UpstreamCommands::Submit => {
                let payload = json!({
                    "allowed": !AUTO_SUBMIT_FORBIDDEN,
                    "policy_reference": AI_POLICY_REFERENCE,
                    "error": format!(
                        "automated upstream submission is forbidden under {AI_POLICY_REFERENCE}; use 'omni-rustup upstream draft' for local human review"
                    ),
                });
                if json_mode {
                    emit(true, &payload)?;
                } else {
                    eprintln!(
                        "DENIED: automated upstream submission is forbidden under {AI_POLICY_REFERENCE}. Use `omni-rustup upstream draft` for local human review."
                    );
                }
                Ok(EXIT_POLICY)
            }
        },
    }
}

trait MatrixExt {
    fn all_required_ok(&self) -> bool;
}

impl MatrixExt for omni_rust_up::watchdog::CompatibilityMatrixReportV1 {
    fn all_required_ok(&self) -> bool {
        self.all_passed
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

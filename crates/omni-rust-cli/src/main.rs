//! Omni-Rust unified CLI (`omni-rust`).
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use omni_rust_architect::linter::{lint_workspace, summarize_findings};
use omni_rust_architect::router::evaluate;
use omni_rust_borrow::{extract_borrow_loan_graphs, parse_rustc_json_diagnostics, rank_repairs};
use omni_rust_compiler::cal::{check_workspace, inspect_mir_file};
use omni_rust_compiler::impact::plan_impact;
use omni_rust_compiler::layout::inspect_type_layouts;
use omni_rust_compiler::lsp_daemon::LspSession;
use omni_rust_compiler::speculate::{PatchProposal, speculate_patches};
use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::schema::{
    ConstraintVector8, Edition, ExecutionMode, ExtensionAxis, Hotness, LifecycleComplexity,
    OwnershipGraph, RepetitionCost, RustVersion, SharingPattern, TrustBoundary,
    VerificationReceiptV1, VerificationTier,
};
use omni_rust_dst::{WalFaultFlags, run_dst_suite, run_wal_scenario};
use omni_rust_protocol::mcp::serve_mcp_stdio;
use omni_rust_protocol::ngc::{serve_ngc_stdio, serve_ngc_unix};
use omni_rust_silicon::{MicroSpikeSpec, inspect_multi_arch, run_micro_spike};
use omni_rust_up::doctor::run_doctor;
use omni_rust_up::upstream::{AI_POLICY_REFERENCE, AUTO_SUBMIT_FORBIDDEN, package_upstream_draft};
use omni_rust_verify::ladder::run_verification_ladder;
use omni_rust_verify::port_oracle::{
    extract_static_branches, run_rust_anything_selftest_with_only,
};
use omni_rust_verify::receipt_builder::{build_and_sign_receipt, verify_receipt_offline};
use serde_json::{Value, json};
use tokio::sync::watch;

const EXIT_OK: u8 = 0;
const EXIT_ERR: u8 = 1;
const EXIT_POLICY: u8 = 3;

const DEFAULT_MCA_SOURCE: &str = r#"
#[no_mangle]
pub fn axpy_f32_8(a: f32, x: &[f32; 8], y: &mut [f32; 8]) {
    for i in 0..8 {
        y[i] = a * x[i] + y[i];
    }
}
"#;

#[derive(Debug, Parser)]
#[command(
    name = "omni-rust",
    version,
    about = "Omni-Rust unified CLI: architecture, compiler/LSP, DST, silicon, verification, and GAP/MCP servers."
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
    /// Inspect host hardware, PATH shadowing, rustup toolchains, LLVM, and companion tools.
    Doctor {
        /// Workspace path to inspect.
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
    /// Run the 8-axis architectural paradigm router.
    Arch(ArchArgs),
    /// Run Design-as-Lints (`OR001`-`OR010`) on a crate or workspace.
    Lint {
        /// Workspace or crate directory to lint.
        path: PathBuf,
    },
    /// Run CAL `cargo check` enriched with borrow loan graphs and structural repairs.
    Check {
        /// Workspace directory to check.
        path: PathBuf,
        /// Optional requested MSRV override.
        #[arg(long)]
        msrv: Option<String>,
    },
    /// Parse rustc JSON diagnostics (inline JSON or file path) into loan graphs and ranked repairs.
    Borrow {
        /// Raw rustc JSON lines or path to a file containing them.
        json_or_file: String,
        /// Optional source file path for patch synthesis context.
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Query a typed hole via warm `rust-analyzer` LSP session (1-based line and column).
    Hole {
        /// Rust source file to query.
        file: PathBuf,
        /// 1-based line number.
        line: u32,
        /// 1-based column number.
        col: u32,
        /// Workspace root containing `Cargo.toml`.
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },
    /// Evaluate candidate patches in isolated temporary overlays without mutating the workspace.
    Speculate {
        /// Workspace root to copy into temporary overlays.
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
        /// JSON array of `PatchProposal` objects or path to a JSON file.
        #[arg(long)]
        proposals: String,
        /// Optional MSRV override.
        #[arg(long)]
        msrv: Option<String>,
    },
    /// Emit and summarize MIR for a standalone Rust file.
    Mir {
        /// Rust source file path.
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
        /// Inline Rust snippet containing the type definitions.
        #[arg(long)]
        source: Option<String>,
        /// Comma-separated type names to inspect.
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
    /// Run the progressive verification ladder (`L0`-`L3`) and optionally emit a signed W3C VC v2.0 receipt.
    Verify(Box<VerifyArgs>),
    /// Run deterministic simulation testing (`omni-rust-dst`) against the reference WAL store.
    Dst {
        /// Number of deterministic seeds to run.
        #[arg(long, default_value_t = 500)]
        seeds: u64,
        /// Starting seed.
        #[arg(long, default_value_t = 1)]
        seed_start: u64,
        /// Inject `bug_skip_fsync_before_ack`.
        #[arg(long)]
        buggy: bool,
        /// Inject `bug_unordered_net_apply`.
        #[arg(long)]
        buggy_net: bool,
    },
    /// Silicon hardware profile, `llvm-mca` modeling, and release micro-spike arena.
    Silicon {
        #[command(subcommand)]
        action: SiliconCommands,
    },
    /// Differential port oracle (`rust-anything` selftest and static branch extraction).
    Port {
        #[command(subcommand)]
        action: PortCommands,
    },
    /// Verify signed W3C VC v2.0 verification receipts offline.
    Receipt {
        #[command(subcommand)]
        action: ReceiptCommands,
    },
    /// Toolchain doctor and policy-locked Upstream Inbox.
    Upstream {
        #[command(subcommand)]
        action: UpstreamCommands,
    },
    /// Serve the GAP NGC JSON-RPC 2.0 server over stdio or an owner-only Unix domain socket.
    ServeNgc {
        /// Optional Unix domain socket path (0700 dir, 0600 socket).
        #[arg(long)]
        unix: Option<PathBuf>,
    },
    /// Serve the compact static 6-tool MCP JSON-RPC 2.0 server over stdio.
    ServeMcp,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum TierArg {
    #[value(name = "L0")]
    L0,
    #[value(name = "L1")]
    L1,
    #[value(name = "L2")]
    L2,
    #[value(name = "L3")]
    L3,
}

impl From<TierArg> for VerificationTier {
    fn from(value: TierArg) -> Self {
        match value {
            TierArg::L0 => Self::L0,
            TierArg::L1 => Self::L1,
            TierArg::L2 => Self::L2,
            TierArg::L3 => Self::L3,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PresetArg {
    Security,
    Performance,
    Distributed,
    LegacyMigration,
    MegaRepo,
}

#[derive(Debug, Args)]
struct ArchArgs {
    /// Named 8-axis preset profile.
    #[arg(long, value_enum)]
    preset: Option<PresetArg>,
    /// Axis 1: `fixed-variants-many-ops` or `open-types-fixed-ops`.
    #[arg(long)]
    extension: Option<String>,
    /// Axis 2: `tree-or-dag` or `cyclic-or-shared-graph`.
    #[arg(long)]
    ownership: Option<String>,
    /// Axis 3: `cold-path` or `hot-path`.
    #[arg(long)]
    hotness: Option<String>,
    /// Axis 4: `pure-transform`, `read-mostly`, or `multi-writer`.
    #[arg(long)]
    sharing: Option<String>,
    /// Axis 5: `untrusted-external` or `validated-internal`.
    #[arg(long)]
    trust: Option<String>,
    /// Axis 6: `cpu-bound`, `io-bound`, or `hard-real-time`.
    #[arg(long)]
    exec_mode: Option<String>,
    /// Axis 7: `compile-time-order` or `runtime-protocol-events`.
    #[arg(long)]
    lifecycle: Option<String>,
    /// Axis 8: `behavior-abstraction` or `syntax-or-schema-boilerplate`.
    #[arg(long)]
    repetition: Option<String>,
    /// Target MSRV.
    #[arg(long, default_value = "1.88.0")]
    msrv: String,
    /// Target Rust edition.
    #[arg(long, default_value = "2024")]
    edition: String,
}

#[derive(Debug, Subcommand)]
enum SiliconCommands {
    /// Detect host SIMD profile and run multi-arch `llvm-mca` modeling.
    Inspect {
        /// Optional Rust source file (defaults to built-in `axpy_f32_8` probe).
        #[arg(long)]
        source: Option<PathBuf>,
        /// Unmangled symbol name to model.
        #[arg(long, default_value = "axpy_f32_8")]
        symbol: String,
        /// Optional comma-separated `triple:mcpu` targets.
        #[arg(long, value_delimiter = ',')]
        targets: Vec<String>,
    },
    /// Run the empirical release Micro-Spike comparing AoS allocation vs zero-alloc SoA.
    Spike {
        /// Unmeasured warmup iterations.
        #[arg(long, default_value_t = 100)]
        warmup: u32,
        /// Sampled benchmark iterations.
        #[arg(long, default_value_t = 500)]
        samples: u32,
    },
}

#[derive(Debug, Subcommand)]
enum PortCommands {
    /// Run `rust-anything selftest --json`.
    Selftest {
        /// Optional language filter.
        #[arg(long)]
        lang: Option<String>,
        /// Optional comma-separated bug IDs.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
    },
    /// Extract static control-flow branches from a source file or directory.
    Branches {
        /// Source file or directory path.
        path: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum ReceiptCommands {
    /// Verify a signed W3C VC v2.0 receipt offline against an Ed25519 PEM or hex public key.
    Verify {
        /// Path to receipt JSON file.
        receipt: PathBuf,
        /// Path to PEM/hex public key file or inline key string.
        #[arg(long)]
        pubkey: String,
    },
}

#[derive(Debug, Args)]
struct VerifyArgs {
    /// Workspace directory to verify.
    #[arg(long, default_value = ".")]
    path: PathBuf,
    /// Verification tier (`L0`, `L1`, `L2`, or `L3`).
    #[arg(long, value_enum, default_value_t = TierArg::L1)]
    tier: TierArg,
    /// Optional output path for the signed W3C VC v2.0 receipt JSON.
    #[arg(long)]
    receipt: Option<PathBuf>,
    /// Optional output path for the Ed25519 SPKI PEM public key.
    #[arg(long)]
    pubkey: Option<PathBuf>,
    /// Issuer DID recorded in the receipt.
    #[arg(long, default_value = "did:key:omni-rust")]
    issuer: String,
    /// Optional explicit 64-hex-char Ed25519 seed (otherwise generated from OS CSPRNG).
    #[arg(long)]
    seed: Option<String>,
    /// Skip nested `cargo check` / `cargo nextest` invocations.
    #[arg(long)]
    skip_cargo_check: bool,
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
    /// Inspect toolchain, host hardware, and PATH shadowing.
    Doctor {
        /// Workspace path.
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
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
        Commands::Arch(args) => {
            let msrv = RustVersion::from_str(&args.msrv)?;
            let edition = Edition::from_str(&args.edition)?;
            let constraints = resolve_constraints(&args)?;
            let decision = evaluate(&constraints, msrv, edition);
            emit(json_mode, &serde_json::to_value(&decision)?)?;
            Ok(EXIT_OK)
        }
        Commands::Lint { path } => {
            let findings = lint_workspace(&path)?;
            let summary = summarize_findings(&findings);
            emit(
                json_mode,
                &json!({ "summary": summary, "findings": findings }),
            )?;
            Ok(if summary.active_errors > 0 {
                EXIT_ERR
            } else {
                EXIT_OK
            })
        }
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
        Commands::Verify(args) => {
            let VerifyArgs {
                path,
                tier,
                receipt,
                pubkey,
                issuer,
                seed,
                skip_cargo_check,
            } = *args;
            let tier_val: VerificationTier = tier.into();
            let report = run_verification_ladder(&path, tier_val, skip_cargo_check)?;
            let mut output = serde_json::to_value(&report)?;

            if let Some(receipt_path) = receipt {
                let (signing_seed, seed_source) = match seed.as_deref() {
                    Some(hex_seed) => (parse_seed_hex(hex_seed)?, "explicit_flag"),
                    None => (read_os_seed_32()?, "os_urandom"),
                };
                let bundle = build_and_sign_receipt(
                    &report.workspace,
                    tier_val,
                    &report.checks,
                    signing_seed,
                    &issuer,
                )?;
                let pubkey_path = pubkey.unwrap_or_else(|| {
                    let mut p = receipt_path.clone();
                    p.set_extension("pubkey.pem");
                    p
                });
                write_with_parents(
                    &receipt_path,
                    format!("{}\n", serde_json::to_string_pretty(&bundle.receipt)?).as_bytes(),
                )?;
                write_with_parents(&pubkey_path, bundle.public_key_pem.as_bytes())?;

                let fingerprint = &bundle.public_key_hex[..16];
                if let Some(obj) = output.as_object_mut() {
                    obj.insert(
                        "receipt_written".to_owned(),
                        json!({
                            "id": bundle.receipt.id,
                            "receipt_path": receipt_path.display().to_string(),
                            "pubkey_path": pubkey_path.display().to_string(),
                            "pubkey_hex": bundle.public_key_hex,
                            "pubkey_fingerprint": fingerprint,
                            "blake3_digest": bundle.receipt.proof.blake3_digest,
                            "seed_source": seed_source,
                        }),
                    );
                }
                if !json_mode {
                    eprintln!(
                        "receipt saved: {} (pubkey: {}, fingerprint: {}, seed_source: {})",
                        receipt_path.display(),
                        pubkey_path.display(),
                        fingerprint,
                        seed_source
                    );
                }
            }

            emit(json_mode, &output)?;
            Ok(if report.all_required_passed {
                EXIT_OK
            } else {
                EXIT_ERR
            })
        }
        Commands::Dst {
            seeds,
            seed_start,
            buggy,
            buggy_net,
        } => {
            let flags = WalFaultFlags {
                bug_skip_fsync_before_ack: buggy,
                bug_unordered_net_apply: buggy_net,
            };
            let summary = run_dst_suite(seed_start, seeds, |seed| run_wal_scenario(seed, flags));
            let failed = summary.failures > 0;
            emit(json_mode, &serde_json::to_value(&summary)?)?;
            Ok(if failed { EXIT_ERR } else { EXIT_OK })
        }
        Commands::Silicon { action } => match action {
            SiliconCommands::Inspect {
                source,
                symbol,
                targets,
            } => {
                let src = match source {
                    Some(path) => fs::read_to_string(&path)
                        .with_context(|| format!("read MCA source '{}'", path.display()))?,
                    None => DEFAULT_MCA_SOURCE.to_owned(),
                };
                let target_pairs: Vec<(String, String)> = if targets.is_empty() {
                    let host = HardwareProfile::detect();
                    let triple = host_triple(&host);
                    vec![(triple.to_owned(), host.host_mcpu_hint)]
                } else {
                    targets
                        .iter()
                        .map(|item| {
                            let (t, m) = item.split_once(':').ok_or_else(|| {
                                anyhow::anyhow!("target '{item}' must use 'triple:mcpu' syntax")
                            })?;
                            Ok((t.trim().to_owned(), m.trim().to_owned()))
                        })
                        .collect::<Result<Vec<_>>>()?
                };
                let target_refs: Vec<(&str, &str)> = target_pairs
                    .iter()
                    .map(|(t, m)| (t.as_str(), m.as_str()))
                    .collect();
                let report = inspect_multi_arch(&src, &symbol, &target_refs)?;
                emit(json_mode, &serde_json::to_value(&report)?)?;
                Ok(EXIT_OK)
            }
            SiliconCommands::Spike { warmup, samples } => {
                let spec = default_micro_spike_spec(warmup, samples);
                let cmp = run_micro_spike(&spec)?;
                emit(json_mode, &serde_json::to_value(&cmp)?)?;
                Ok(EXIT_OK)
            }
        },
        Commands::Port { action } => match action {
            PortCommands::Selftest { lang, only } => {
                let only_refs: Vec<&str> = only.iter().map(String::as_str).collect();
                let only_opt = if only_refs.is_empty() {
                    None
                } else {
                    Some(only_refs.as_slice())
                };
                let report = run_rust_anything_selftest_with_only(lang.as_deref(), only_opt)?;
                let passed = report.passed;
                emit(json_mode, &serde_json::to_value(&report)?)?;
                Ok(if passed { EXIT_OK } else { EXIT_ERR })
            }
            PortCommands::Branches { path } => {
                let map = extract_static_branches(&path)?;
                emit(json_mode, &serde_json::to_value(&map)?)?;
                Ok(EXIT_OK)
            }
        },
        Commands::Receipt { action } => match action {
            ReceiptCommands::Verify { receipt, pubkey } => {
                let r_text = fs::read_to_string(&receipt)
                    .with_context(|| format!("read receipt '{}'", receipt.display()))?;
                let parsed: VerificationReceiptV1 = serde_json::from_str(&r_text)?;
                let pk_text = read_inline_or_file(&pubkey)?;
                match verify_receipt_offline(&parsed, &pk_text) {
                    Ok(()) => {
                        emit(
                            json_mode,
                            &json!({
                                "valid": true,
                                "id": parsed.id,
                                "issuer": parsed.issuer,
                                "blake3_digest": parsed.proof.blake3_digest,
                            }),
                        )?;
                        Ok(EXIT_OK)
                    }
                    Err(err) => {
                        emit(
                            json_mode,
                            &json!({
                                "valid": false,
                                "id": parsed.id,
                                "error": err.to_string(),
                            }),
                        )?;
                        Ok(EXIT_POLICY)
                    }
                }
            }
        },
        Commands::Upstream { action } => match action {
            UpstreamCommands::Doctor { path } => {
                let report = run_doctor(&path)?;
                emit(json_mode, &serde_json::to_value(&report)?)?;
                Ok(EXIT_OK)
            }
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
                        "automated upstream submission is forbidden under {AI_POLICY_REFERENCE}; use 'omni-rust upstream draft' for local human review"
                    ),
                });
                if json_mode {
                    emit(true, &payload)?;
                } else {
                    eprintln!(
                        "DENIED: automated upstream submission is forbidden under {AI_POLICY_REFERENCE}. Use `omni-rust upstream draft` for local human review."
                    );
                }
                Ok(EXIT_POLICY)
            }
        },
        Commands::ServeNgc { unix } => {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .context("initialize Tokio runtime for serve-ngc")?;
            rt.block_on(async move {
                if let Some(sock_path) = unix {
                    let (tx, rx) = watch::channel(false);
                    tokio::spawn(async move {
                        if tokio::signal::ctrl_c().await.is_ok() {
                            let _ = tx.send(true);
                        }
                    });
                    serve_ngc_unix(&sock_path, rx).await
                } else {
                    serve_ngc_stdio().await
                }
            })?;
            Ok(EXIT_OK)
        }
        Commands::ServeMcp => {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .context("initialize Tokio runtime for serve-mcp")?;
            rt.block_on(serve_mcp_stdio())?;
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

fn write_with_parents(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("create parent dir '{}'", parent.display()))?;
    }
    fs::write(path, bytes).with_context(|| format!("write '{}'", path.display()))
}

fn read_os_seed_32() -> Result<[u8; 32]> {
    let mut seed = [0u8; 32];
    let mut urandom = fs::File::open("/dev/urandom")
        .context("failed to open /dev/urandom for Ed25519 signing seed; pass --seed explicitly")?;
    urandom
        .read_exact(&mut seed)
        .context("failed to read 32 entropy bytes from /dev/urandom")?;
    Ok(seed)
}

fn parse_seed_hex(raw: &str) -> Result<[u8; 32]> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("--seed must be exactly 64 hexadecimal characters (32 bytes)");
    }
    let mut out = [0u8; 32];
    let (chunks, _) = trimmed.as_bytes().as_chunks::<2>();
    for (idx, chunk) in chunks.iter().enumerate() {
        let pair = std::str::from_utf8(chunk)?;
        out[idx] = u8::from_str_radix(pair, 16)?;
    }
    Ok(out)
}

fn host_triple(host: &omni_rust_core::schema::HardwareProfileV1) -> &'static str {
    if host.host_arch == "aarch64" && host.host_os == "macos" {
        "aarch64-apple-darwin"
    } else if host.host_arch == "x86_64" && host.host_os == "macos" {
        "x86_64-apple-darwin"
    } else if host.host_arch == "aarch64" {
        "aarch64-unknown-linux-gnu"
    } else {
        "x86_64-unknown-linux-gnu"
    }
}

fn resolve_constraints(args: &ArchArgs) -> Result<ConstraintVector8> {
    if let Some(preset) = args.preset {
        return Ok(match preset {
            PresetArg::Security => ConstraintVector8 {
                extension_axis: ExtensionAxis::FixedVariantsManyOps,
                ownership_graph: OwnershipGraph::TreeOrDag,
                hotness: Hotness::ColdPath,
                sharing_pattern: SharingPattern::PureTransform,
                trust_boundary: TrustBoundary::UntrustedExternal,
                execution_mode: ExecutionMode::IoBound,
                lifecycle: LifecycleComplexity::CompileTimeOrder,
                repetition: RepetitionCost::BehaviorAbstraction,
            },
            PresetArg::Performance => ConstraintVector8 {
                extension_axis: ExtensionAxis::FixedVariantsManyOps,
                ownership_graph: OwnershipGraph::TreeOrDag,
                hotness: Hotness::HotPath,
                sharing_pattern: SharingPattern::PureTransform,
                trust_boundary: TrustBoundary::ValidatedInternal,
                execution_mode: ExecutionMode::CpuBound,
                lifecycle: LifecycleComplexity::RuntimeProtocolEvents,
                repetition: RepetitionCost::BehaviorAbstraction,
            },
            PresetArg::Distributed => ConstraintVector8 {
                extension_axis: ExtensionAxis::FixedVariantsManyOps,
                ownership_graph: OwnershipGraph::CyclicOrSharedGraph,
                hotness: Hotness::HotPath,
                sharing_pattern: SharingPattern::MultiWriter,
                trust_boundary: TrustBoundary::UntrustedExternal,
                execution_mode: ExecutionMode::IoBound,
                lifecycle: LifecycleComplexity::RuntimeProtocolEvents,
                repetition: RepetitionCost::SyntaxOrSchemaBoilerplate,
            },
            PresetArg::LegacyMigration => ConstraintVector8 {
                extension_axis: ExtensionAxis::OpenTypesFixedOps,
                ownership_graph: OwnershipGraph::TreeOrDag,
                hotness: Hotness::ColdPath,
                sharing_pattern: SharingPattern::ReadMostly,
                trust_boundary: TrustBoundary::UntrustedExternal,
                execution_mode: ExecutionMode::IoBound,
                lifecycle: LifecycleComplexity::CompileTimeOrder,
                repetition: RepetitionCost::SyntaxOrSchemaBoilerplate,
            },
            PresetArg::MegaRepo => ConstraintVector8 {
                extension_axis: ExtensionAxis::OpenTypesFixedOps,
                ownership_graph: OwnershipGraph::CyclicOrSharedGraph,
                hotness: Hotness::HotPath,
                sharing_pattern: SharingPattern::ReadMostly,
                trust_boundary: TrustBoundary::ValidatedInternal,
                execution_mode: ExecutionMode::CpuBound,
                lifecycle: LifecycleComplexity::CompileTimeOrder,
                repetition: RepetitionCost::BehaviorAbstraction,
            },
        });
    }

    let ext = match args
        .extension
        .as_deref()
        .unwrap_or("fixed-variants-many-ops")
        .to_ascii_lowercase()
        .as_str()
    {
        "fixed-variants-many-ops" | "fixed" => ExtensionAxis::FixedVariantsManyOps,
        "open-types-fixed-ops" | "open" => ExtensionAxis::OpenTypesFixedOps,
        other => bail!("invalid --extension '{other}'"),
    };
    let own = match args
        .ownership
        .as_deref()
        .unwrap_or("tree-or-dag")
        .to_ascii_lowercase()
        .as_str()
    {
        "tree-or-dag" | "tree" => OwnershipGraph::TreeOrDag,
        "cyclic-or-shared-graph" | "cyclic" => OwnershipGraph::CyclicOrSharedGraph,
        other => bail!("invalid --ownership '{other}'"),
    };
    let hot = match args
        .hotness
        .as_deref()
        .unwrap_or("cold-path")
        .to_ascii_lowercase()
        .as_str()
    {
        "cold-path" | "cold" => Hotness::ColdPath,
        "hot-path" | "hot" => Hotness::HotPath,
        other => bail!("invalid --hotness '{other}'"),
    };
    let share = match args
        .sharing
        .as_deref()
        .unwrap_or("pure-transform")
        .to_ascii_lowercase()
        .as_str()
    {
        "pure-transform" | "pure" => SharingPattern::PureTransform,
        "read-mostly" | "read" => SharingPattern::ReadMostly,
        "multi-writer" | "multi" => SharingPattern::MultiWriter,
        other => bail!("invalid --sharing '{other}'"),
    };
    let trust = match args
        .trust
        .as_deref()
        .unwrap_or("untrusted-external")
        .to_ascii_lowercase()
        .as_str()
    {
        "untrusted-external" | "untrusted" => TrustBoundary::UntrustedExternal,
        "validated-internal" | "internal" => TrustBoundary::ValidatedInternal,
        other => bail!("invalid --trust '{other}'"),
    };
    let exec = match args
        .exec_mode
        .as_deref()
        .unwrap_or("io-bound")
        .to_ascii_lowercase()
        .as_str()
    {
        "cpu-bound" | "cpu" => ExecutionMode::CpuBound,
        "io-bound" | "io" => ExecutionMode::IoBound,
        "hard-real-time" | "rt" => ExecutionMode::HardRealTime,
        other => bail!("invalid --exec-mode '{other}'"),
    };
    let life = match args
        .lifecycle
        .as_deref()
        .unwrap_or("compile-time-order")
        .to_ascii_lowercase()
        .as_str()
    {
        "compile-time-order" | "static" => LifecycleComplexity::CompileTimeOrder,
        "runtime-protocol-events" | "runtime" => LifecycleComplexity::RuntimeProtocolEvents,
        other => bail!("invalid --lifecycle '{other}'"),
    };
    let rep = match args
        .repetition
        .as_deref()
        .unwrap_or("behavior-abstraction")
        .to_ascii_lowercase()
        .as_str()
    {
        "behavior-abstraction" | "behavior" => RepetitionCost::BehaviorAbstraction,
        "syntax-or-schema-boilerplate" | "syntax" => RepetitionCost::SyntaxOrSchemaBoilerplate,
        other => bail!("invalid --repetition '{other}'"),
    };

    Ok(ConstraintVector8 {
        extension_axis: ext,
        ownership_graph: own,
        hotness: hot,
        sharing_pattern: share,
        trust_boundary: trust,
        execution_mode: exec,
        lifecycle: life,
        repetition: rep,
    })
}

fn default_micro_spike_spec(warmup: u32, samples: u32) -> MicroSpikeSpec {
    MicroSpikeSpec {
        benchmark_name: "aos_dyn_vec_vs_zero_alloc_soa_static".to_owned(),
        shared_types_src: r#"
pub const N: usize = 256;

pub trait Op {
    fn eval(&self, x: u64) -> u64;
}

pub struct AddOp {
    pub k: u64,
    pub _pad: [u64; 3],
}

impl Op for AddOp {
    fn eval(&self, x: u64) -> u64 {
        x.wrapping_add(self.k)
    }
}

pub struct MulOp {
    pub k: u64,
    pub _pad: [u64; 3],
}

impl Op for MulOp {
    fn eval(&self, x: u64) -> u64 {
        x.wrapping_mul(self.k | 1)
    }
}

#[derive(Clone, Copy)]
pub enum StaticOp {
    Add,
    Mul,
}

pub struct SoaBatch {
    pub lhs: [u64; N],
    pub rhs: [u64; N],
    pub ops: [StaticOp; N],
}

impl SoaBatch {
    pub fn build() -> Self {
        let mut lhs = [0u64; N];
        let mut rhs = [0u64; N];
        let mut ops = [StaticOp::Add; N];
        for i in 0..N {
            lhs[i] = i as u64;
            rhs[i] = (i as u64).wrapping_add(3);
            ops[i] = if i % 2 == 0 { StaticOp::Add } else { StaticOp::Mul };
        }
        Self { lhs, rhs, ops }
    }
}
"#
        .to_owned(),
        variant_a_name: "alloc_aos_vec".to_owned(),
        variant_a_src: r#"
pub struct AosItem {
    pub flag: u8,
    pub val: u64,
    pub tag: u8,
    pub op: Box<dyn Op>,
}
pub const TYPE_SIZE_BYTES: usize = std::mem::size_of::<AosItem>();
pub fn run_once() -> u64 {
    let mut items: Vec<AosItem> = Vec::new();
    for i in 0..N {
        let op: Box<dyn Op> = if i % 2 == 0 {
            Box::new(AddOp { k: (i as u64).wrapping_add(3), _pad: [0; 3] })
        } else {
            Box::new(MulOp { k: (i as u64).wrapping_add(3), _pad: [0; 3] })
        };
        items.push(AosItem { flag: 1, val: i as u64, tag: 2, op });
    }
    let mut acc = 0u64;
    for item in &items {
        acc = acc.wrapping_add(item.op.eval(item.val));
    }
    acc
}
"#
        .to_owned(),
        variant_b_name: "zero_alloc_soa_static".to_owned(),
        variant_b_src: r#"
#[repr(C)]
pub struct PackedMeta {
    pub val: u64,
    pub flags: u8,
}
pub const TYPE_SIZE_BYTES: usize = std::mem::size_of::<PackedMeta>();
pub fn run_once() -> u64 {
    let batch = SoaBatch::build();
    let mut acc = 0u64;
    for i in 0..N {
        let v = match batch.ops[i] {
            StaticOp::Add => batch.lhs[i].wrapping_add(batch.rhs[i]),
            StaticOp::Mul => batch.lhs[i].wrapping_mul(batch.rhs[i] | 1),
        };
        acc = acc.wrapping_add(v);
    }
    acc
}
"#
        .to_owned(),
        warmup_iters: warmup,
        sample_iters: samples,
        mca_symbol: None,
    }
}

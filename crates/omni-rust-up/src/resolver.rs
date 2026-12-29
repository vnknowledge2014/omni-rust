//! Agent-native `rustup` resolver, PATH-shadowing detector, and LLVM/companion tool discovery.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use omni_rust_core::schema::{Edition, RustVersion, ToolCapabilityStatus};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::OmniRustUpError;

const DEFAULT_LLVM_TOOLS: &[&str] = &[
    "llvm-mca",
    "llvm-objdump",
    "llvm-nm",
    "llvm-size",
    "llvm-readobj",
    "llc",
    "opt",
    "llvm-cov",
    "llvm-profdata",
];

const COMPANION_TOOL_SPECS: &[CompanionSpec] = &[
    CompanionSpec {
        name: "rust-anything",
        install_hint: "Install rust-anything via cargo or workspace release package.",
        requires_nightly: false,
        subcommand: None,
    },
    CompanionSpec {
        name: "gap",
        install_hint: "Install gap CLI via cargo or release binary.",
        requires_nightly: false,
        subcommand: None,
    },
    CompanionSpec {
        name: "cargo-nextest",
        install_hint: "cargo install cargo-nextest --locked",
        requires_nightly: false,
        subcommand: Some("nextest"),
    },
    CompanionSpec {
        name: "cargo-miri",
        install_hint: "rustup toolchain install nightly --component miri",
        requires_nightly: true,
        subcommand: Some("miri"),
    },
    CompanionSpec {
        name: "cargo-kani",
        install_hint: "cargo install --locked kani-verifier && cargo kani setup",
        requires_nightly: false,
        subcommand: Some("kani"),
    },
    CompanionSpec {
        name: "cargo-dylint",
        install_hint: "cargo install cargo-dylint dylint-link",
        requires_nightly: false,
        subcommand: Some("dylint"),
    },
    CompanionSpec {
        name: "cargo-mutants",
        install_hint: "cargo install --locked cargo-mutants",
        requires_nightly: false,
        subcommand: Some("mutants"),
    },
    CompanionSpec {
        name: "cargo-bisect-rustc",
        install_hint: "cargo install cargo-bisect-rustc",
        requires_nightly: false,
        subcommand: Some("bisect-rustc"),
    },
    CompanionSpec {
        name: "treereduce",
        install_hint: "cargo install treereduce-rust",
        requires_nightly: false,
        subcommand: None,
    },
    CompanionSpec {
        name: "rea",
        install_hint: "Install rea binary from upstream release or source.",
        requires_nightly: false,
        subcommand: None,
    },
    CompanionSpec {
        name: "cargo-expand",
        install_hint: "cargo install cargo-expand",
        requires_nightly: false,
        subcommand: Some("expand"),
    },
    CompanionSpec {
        name: "cargo-llvm-cov",
        install_hint: "cargo install cargo-llvm-cov --locked",
        requires_nightly: false,
        subcommand: Some("llvm-cov"),
    },
    CompanionSpec {
        name: "cargo-audit",
        install_hint: "cargo install cargo-audit --locked",
        requires_nightly: false,
        subcommand: Some("audit"),
    },
];

struct CompanionSpec {
    name: &'static str,
    install_hint: &'static str,
    requires_nightly: bool,
    subcommand: Option<&'static str>,
}

/// One executable binary discovered on `$PATH`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathBinaryEntry {
    /// Path as discovered along `$PATH`.
    pub path: PathBuf,
    /// Canonicalized filesystem target, when resolvable.
    pub canonical_path: Option<PathBuf>,
    /// Reported `--version` line, when executable responded cleanly.
    pub version: Option<String>,
    /// `true` when this binary is a `rustup` proxy shim.
    pub is_rustup_proxy: bool,
    /// `true` when path, symlink target, or version string indicates Homebrew packaging.
    pub is_homebrew: bool,
}

/// Summary of `$PATH` ordering and shadowing checks for `rustc` and `cargo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathShadowReport {
    /// `true` when a non-rustup `rustc` precedes or diverges from `rustup`.
    pub shadowing_detected: bool,
    /// Ordered unique `rustc` executables found on `$PATH`.
    pub path_rustc_entries: Vec<PathBinaryEntry>,
    /// Ordered unique `cargo` executables found on `$PATH`.
    pub path_cargo_entries: Vec<PathBinaryEntry>,
    /// Path reported by `rustup which rustc`, when `rustup` is available.
    pub rustup_which_rustc: Option<PathBuf>,
    /// Actionable remediation hint when shadowing is detected.
    pub shadowing_fix_hint: Option<String>,
}

/// Metadata for one toolchain installed under `rustup`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledToolchain {
    /// Full `rustup` toolchain identifier (e.g., `1.98.1-x86_64-apple-darwin`).
    pub name: String,
    /// Absolute path to the toolchain sysroot directory.
    pub path: PathBuf,
    /// Parsed semantic `rustc` version, when queryable.
    pub version: Option<RustVersion>,
    /// Raw single-line `rustc --version` output, when queryable.
    pub version_string: Option<String>,
    /// `true` if `rustup` marks this toolchain as default.
    pub is_default: bool,
    /// `true` if `rustup` marks this toolchain as currently active.
    pub is_active: bool,
    /// `true` if the toolchain name indicates a nightly channel.
    pub is_nightly: bool,
    /// Extracted host target triple suffix, when present.
    pub host_triple: Option<String>,
}

/// Metadata for a discovered LLVM binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlvmToolEntry {
    /// Tool basename (e.g., `"llvm-mca"`).
    pub name: String,
    /// Resolved executable path.
    pub path: PathBuf,
    /// First non-empty line returned by `--version`, when available.
    pub version: Option<String>,
    /// Discovery tier label (`"homebrew-intel"`, `"homebrew-arm"`, `"path"`, `"rustup-sysroot"`).
    pub source: String,
}

/// Availability and digest record for one companion verification or analysis tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionToolEntry {
    /// Binary name (e.g., `"rust-anything"`, `"gap"`, `"cargo-miri"`).
    pub name: String,
    /// Truthful runtime availability status.
    pub status: ToolCapabilityStatus,
    /// Lowercase 64-char SHA-256 hex digest of the executable when available and readable.
    pub sha256: Option<String>,
}

/// Workspace manifest hints extracted from `Cargo.toml` and optional `rust-toolchain(.toml)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceManifestHints {
    /// Declared `rust-version` from `[package]` or `[workspace.package]`.
    pub rust_version: Option<RustVersion>,
    /// Declared `edition` from `[package]` or `[workspace.package]`.
    pub edition: Option<Edition>,
    /// Declared `channel` from `rust-toolchain.toml` or legacy `rust-toolchain`.
    pub toolchain_channel: Option<String>,
}

/// Concrete toolchain resolution immune to `$PATH` shadowing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedToolchain {
    /// Selected toolchain name (or `"system-path"` when no `rustup` exists).
    pub toolchain_name: String,
    /// Parsed `rustc` semantic version, when known.
    pub rustc_version: Option<RustVersion>,
    /// Raw `rustc --version` output, when known.
    pub rustc_version_string: Option<String>,
    /// Absolute path to the selected `rustc` executable.
    pub rustc_path: PathBuf,
    /// Absolute path to the selected `cargo` executable.
    pub cargo_path: PathBuf,
    /// Absolute path to `rust-analyzer`, when installed for this toolchain.
    pub rust_analyzer_path: Option<PathBuf>,
    /// Absolute path to `clippy-driver`, when installed for this toolchain.
    pub clippy_driver_path: Option<PathBuf>,
    /// Toolchain sysroot path reported by `rustc --print sysroot`, when available.
    pub sysroot_path: Option<PathBuf>,
    /// Path to `rustup`, when present.
    pub rustup_path: Option<PathBuf>,
    /// Workspace edition detected from `Cargo.toml`, if present.
    pub edition: Option<Edition>,
    /// Effective requested MSRV used during selection, if any.
    pub requested_msrv: Option<RustVersion>,
    /// Human-readable explanation of why this toolchain was chosen.
    pub selection_reason: String,
    /// `true` if backed by `rustup` rather than a raw system `$PATH` binary.
    pub is_rustup_managed: bool,
    /// Environment overrides (`RUSTC`, `CARGO`, `RUSTUP_TOOLCHAIN`) that bypass `$PATH` shadowing.
    pub env_overrides: BTreeMap<String, String>,
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn cargo_bin_dir() -> Option<PathBuf> {
    if let Some(cargo_home) = std::env::var_os("CARGO_HOME") {
        let p = PathBuf::from(cargo_home).join("bin");
        if p.is_dir() {
            return Some(p);
        }
    }
    home_dir().map(|h| h.join(".cargo").join("bin"))
}

fn rustup_toolchains_dir() -> Option<PathBuf> {
    if let Some(rustup_home) = std::env::var_os("RUSTUP_HOME") {
        let p = PathBuf::from(rustup_home).join("toolchains");
        if p.is_dir() {
            return Some(p);
        }
    }
    home_dir().map(|h| h.join(".rustup").join("toolchains"))
}

/// Locates the `rustup` executable, preferring `$CARGO_HOME/bin/rustup` / `~/.cargo/bin/rustup`
/// before falling back to `$PATH`.
#[must_use]
pub fn find_rustup_bin() -> Option<PathBuf> {
    if let Some(cargo_bin) = cargo_bin_dir() {
        let candidate = cargo_bin.join(exe_name("rustup"));
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name("rustup"));
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) && !base.ends_with(".exe") {
        format!("{base}.exe")
    } else {
        base.to_owned()
    }
}

fn find_first_on_path_or_cargo_bin(name: &str) -> Option<PathBuf> {
    let binary = exe_name(name);
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&binary);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    if let Some(cargo_bin) = cargo_bin_dir() {
        let candidate = cargo_bin.join(&binary);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_rustup_proxy(path: &Path, rustup_canonical: Option<&Path>) -> bool {
    if let Ok(target) = fs::read_link(path) {
        let file_name = target.file_name().and_then(|s| s.to_str());
        if matches!(file_name, Some("rustup" | "rustup.exe")) {
            return true;
        }
    }
    if let Ok(canonical) = fs::canonicalize(path) {
        if let Some(rustup_canon) = rustup_canonical
            && canonical == rustup_canon
        {
            return true;
        }
        let file_name = canonical.file_name().and_then(|s| s.to_str());
        if matches!(file_name, Some("rustup" | "rustup.exe")) {
            return true;
        }
    }
    false
}

fn looks_like_homebrew(path: &Path, canonical: Option<&Path>, version: Option<&str>) -> bool {
    let has_brew_marker = |p: &Path| {
        let s = p.to_string_lossy();
        s.contains("/Cellar/")
            || s.contains("/homebrew/")
            || s.contains("/linuxbrew/")
            || s.contains("/opt/homebrew/")
    };
    if has_brew_marker(path) || canonical.is_some_and(has_brew_marker) {
        return true;
    }
    version.is_some_and(|v| v.contains("(Homebrew)"))
}

fn run_version_probe(runner: &OsProcessRunner, program: &Path, args: &[&str]) -> Option<String> {
    let mut spec = CommandSpec::new(program.to_string_lossy().into_owned(), args.iter().copied());
    spec.timeout_ms = 5_000;
    spec.max_output_bytes = 64 * 1024;
    let out = runner.run(&spec).ok()?;
    if !out.success() {
        return None;
    }
    first_non_empty_line(&out.stdout_lossy()).or_else(|| first_non_empty_line(&out.stderr_lossy()))
}

fn first_non_empty_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// Scans `$PATH` using `std::env::split_paths` and returns every unique executable named `name`
/// in first-seen precedence order.
#[must_use]
pub fn scan_path_binaries(name: &str) -> Vec<PathBinaryEntry> {
    let runner = OsProcessRunner::new();
    scan_path_binaries_with_runner(&runner, name)
}

fn scan_path_binaries_with_runner(runner: &OsProcessRunner, name: &str) -> Vec<PathBinaryEntry> {
    let Some(path_var) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    let rustup_canon = find_rustup_bin().and_then(|p| fs::canonicalize(p).ok());
    let binary = exe_name(name);
    let mut seen = HashSet::new();
    let mut entries = Vec::new();

    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(&binary);
        if !seen.insert(candidate.clone()) {
            continue;
        }
        if !is_executable_file(&candidate) {
            continue;
        }
        let canonical_path = fs::canonicalize(&candidate).ok();
        let proxy = is_rustup_proxy(&candidate, rustup_canon.as_deref());
        let version = run_version_probe(runner, &candidate, &["--version"]);
        let is_homebrew =
            looks_like_homebrew(&candidate, canonical_path.as_deref(), version.as_deref());
        entries.push(PathBinaryEntry {
            path: candidate,
            canonical_path,
            version,
            is_rustup_proxy: proxy,
            is_homebrew,
        });
    }

    entries
}

/// Detects whether a non-rustup `rustc` (for example Homebrew `/usr/local/bin/rustc`) shadows
/// `rustup` on `$PATH` or diverges from `rustup which rustc`.
#[must_use]
pub fn detect_path_shadowing(runner: &OsProcessRunner) -> PathShadowReport {
    let path_rustc_entries = scan_path_binaries_with_runner(runner, "rustc");
    let path_cargo_entries = scan_path_binaries_with_runner(runner, "cargo");
    let rustup_which_rustc = find_rustup_bin().and_then(|rustup| {
        let mut spec = CommandSpec::new(rustup.to_string_lossy().into_owned(), ["which", "rustc"]);
        spec.timeout_ms = 5_000;
        let out = runner.run(&spec).ok()?;
        if !out.success() {
            return None;
        }
        let line = first_non_empty_line(&out.stdout_lossy())?;
        let p = PathBuf::from(line);
        p.exists().then_some(p)
    });

    let (shadowing_detected, shadowing_fix_hint) =
        evaluate_shadowing(&path_rustc_entries, rustup_which_rustc.as_deref());

    PathShadowReport {
        shadowing_detected,
        path_rustc_entries,
        path_cargo_entries,
        rustup_which_rustc,
        shadowing_fix_hint,
    }
}

fn evaluate_shadowing(
    path_rustc_entries: &[PathBinaryEntry],
    rustup_which_rustc: Option<&Path>,
) -> (bool, Option<String>) {
    let Some(first) = path_rustc_entries.first() else {
        return (false, None);
    };
    if first.is_rustup_proxy {
        return (false, None);
    }

    let rustup_entry_later = path_rustc_entries.iter().skip(1).any(|e| e.is_rustup_proxy);
    let differs_from_rustup_which = match (first.canonical_path.as_deref(), rustup_which_rustc) {
        (Some(first_canon), Some(which_path)) => {
            let which_canon =
                fs::canonicalize(which_path).unwrap_or_else(|_| which_path.to_path_buf());
            first_canon != which_canon
        }
        (None, Some(_)) => true,
        _ => false,
    };

    if rustup_entry_later || differs_from_rustup_which {
        let source_label = if first.is_homebrew {
            "Homebrew"
        } else {
            "non-rustup"
        };
        let hint = format!(
            "{source_label} rustc at '{}' shadows rustup on PATH; prepend \"$HOME/.cargo/bin\" before '{}' in your shell profile (or unlink the {source_label} rust package). Omni-Rust bypasses this automatically via absolute RUSTC/CARGO overrides.",
            first.path.display(),
            first
                .path
                .parent()
                .unwrap_or_else(|| Path::new("/usr/local/bin"))
                .display()
        );
        (true, Some(hint))
    } else {
        (false, None)
    }
}

/// Invokes `rustup which --toolchain <toolchain> <tool>` using [`find_rustup_bin`].
#[must_use]
pub fn rustup_which(runner: &OsProcessRunner, toolchain: &str, tool: &str) -> Option<PathBuf> {
    let rustup = find_rustup_bin()?;
    let mut spec = CommandSpec::new(
        rustup.to_string_lossy().into_owned(),
        ["which", "--toolchain", toolchain, tool],
    );
    spec.timeout_ms = 5_000;
    let out = runner.run(&spec).ok()?;
    if !out.success() {
        return None;
    }
    let line = first_non_empty_line(&out.stdout_lossy())?;
    let p = PathBuf::from(line);
    p.exists().then_some(p)
}

/// Queries `rustup toolchain list -v` and inspects each installed toolchain's `rustc --version`.
pub fn list_installed_toolchains(
    runner: &OsProcessRunner,
) -> Result<Vec<InstalledToolchain>, OmniRustUpError> {
    let Some(rustup) = find_rustup_bin() else {
        return Ok(Vec::new());
    };
    let mut spec = CommandSpec::new(
        rustup.to_string_lossy().into_owned(),
        ["toolchain", "list", "-v"],
    );
    spec.timeout_ms = 10_000;
    let out = runner.run(&spec)?;
    if !out.success() {
        return Err(OmniRustUpError::CommandFailed {
            program: rustup.display().to_string(),
            status: out.exit_code,
            stderr: out.stderr_lossy().trim().to_owned(),
        });
    }

    let mut toolchains = parse_toolchain_list_v(&out.stdout_lossy());
    for tc in &mut toolchains {
        let rustc_bin = rustup_which(runner, &tc.name, "rustc")
            .unwrap_or_else(|| tc.path.join("bin").join(exe_name("rustc")));
        if is_executable_file(&rustc_bin)
            && let Some(ver_line) = run_version_probe(runner, &rustc_bin, &["--version"])
        {
            tc.version = parse_rustc_version_string(&ver_line);
            tc.version_string = Some(ver_line);
        }
    }
    Ok(toolchains)
}

fn parse_toolchain_list_v(stdout: &str) -> Vec<InstalledToolchain> {
    let mut results = Vec::new();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(name_tok) = tokens.first() else {
            continue;
        };
        let Some(path_tok) = tokens.last() else {
            continue;
        };
        if tokens.len() < 2 {
            continue;
        }
        let name = (*name_tok).to_owned();
        let is_default = line.contains("default");
        let is_active = line.contains("active");
        let is_nightly = name.contains("nightly");
        let host_triple = extract_host_triple(&name);
        results.push(InstalledToolchain {
            name,
            path: PathBuf::from(*path_tok),
            version: None,
            version_string: None,
            is_default,
            is_active,
            is_nightly,
            host_triple,
        });
    }
    results
}

fn extract_host_triple(toolchain_name: &str) -> Option<String> {
    let (_, rest) = toolchain_name.split_once('-')?;
    // Handle `nightly-2026-10-01-x86_64-apple-darwin` or `stable-x86_64-apple-darwin`.
    for marker in [
        "x86_64-", "aarch64-", "arm64-", "armv7-", "i686-", "riscv64", "wasm32-",
    ] {
        if let Some(idx) = rest.find(marker) {
            return Some(rest[idx..].to_owned());
        }
    }
    None
}

fn parse_rustc_version_string(line: &str) -> Option<RustVersion> {
    let token = line.split_whitespace().nth(1)?;
    RustVersion::from_str(token).ok()
}

/// Queries `rustup target list --installed` (optionally scoped to `toolchain`).
pub fn list_installed_targets(
    runner: &OsProcessRunner,
    toolchain: Option<&str>,
) -> Result<Vec<String>, OmniRustUpError> {
    let Some(rustup) = find_rustup_bin() else {
        return Ok(Vec::new());
    };
    let mut args = vec!["target", "list", "--installed"];
    if let Some(tc) = toolchain {
        args.push("--toolchain");
        args.push(tc);
    }
    let mut spec = CommandSpec::new(rustup.to_string_lossy().into_owned(), args);
    spec.timeout_ms = 10_000;
    let out = runner.run(&spec)?;
    if !out.success() {
        return Err(OmniRustUpError::CommandFailed {
            program: rustup.display().to_string(),
            status: out.exit_code,
            stderr: out.stderr_lossy().trim().to_owned(),
        });
    }
    let targets = out
        .stdout_lossy()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(targets)
}

/// Searches standard LLVM locations, `$PATH`, and rustup sysroot bins for `name`.
///
/// Search order:
/// 1. `/usr/local/opt/llvm/bin/<name>`
/// 2. `/opt/homebrew/opt/llvm/bin/<name>`
/// 3. `$PATH`
/// 4. Rustup sysroot `lib/rustlib/<host>/bin/<name>`
#[must_use]
pub fn find_llvm_tool(name: &str) -> Option<PathBuf> {
    let runner = OsProcessRunner::new();
    find_llvm_tool_with_source(&runner, name).map(|(p, _)| p)
}

fn find_llvm_tool_with_source(runner: &OsProcessRunner, name: &str) -> Option<(PathBuf, String)> {
    let binary = exe_name(name);

    let intel = Path::new("/usr/local/opt/llvm/bin").join(&binary);
    if is_executable_file(&intel) {
        return Some((intel, "homebrew-intel".to_owned()));
    }

    let arm = Path::new("/opt/homebrew/opt/llvm/bin").join(&binary);
    if is_executable_file(&arm) {
        return Some((arm, "homebrew-arm".to_owned()));
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&binary);
            if is_executable_file(&candidate) {
                return Some((candidate, "path".to_owned()));
            }
        }
    }

    if let Some(sysroot_tool) = find_in_rustup_sysroots(runner, &binary) {
        return Some((sysroot_tool, "rustup-sysroot".to_owned()));
    }

    None
}

fn find_in_rustup_sysroots(runner: &OsProcessRunner, binary: &str) -> Option<PathBuf> {
    if let Some(rustup) = find_rustup_bin()
        && let Ok(sysroot_out) = runner.run(&CommandSpec::new(
            rustup.to_string_lossy().into_owned(),
            ["run", "stable", "rustc", "--print", "sysroot"],
        ))
        && sysroot_out.success()
        && let Some(sysroot_line) = first_non_empty_line(&sysroot_out.stdout_lossy())
    {
        let rustlib = PathBuf::from(sysroot_line).join("lib").join("rustlib");
        if let Some(found) = scan_rustlib_bins(&rustlib, binary) {
            return Some(found);
        }
    }

    if let Some(toolchains_dir) = rustup_toolchains_dir()
        && let Ok(entries) = fs::read_dir(toolchains_dir)
    {
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for tc_dir in dirs {
            let rustlib = tc_dir.join("lib").join("rustlib");
            if let Some(found) = scan_rustlib_bins(&rustlib, binary) {
                return Some(found);
            }
        }
    }

    None
}

fn scan_rustlib_bins(rustlib_dir: &Path, binary: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(rustlib_dir).ok()?;
    let mut targets: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    targets.sort();
    for target_dir in targets {
        let candidate = target_dir.join("bin").join(binary);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Discovers standard LLVM analysis and inspection binaries across all search tiers.
#[must_use]
pub fn discover_llvm_tools(runner: &OsProcessRunner) -> Vec<LlvmToolEntry> {
    let mut tools = Vec::new();
    for name in DEFAULT_LLVM_TOOLS {
        if let Some((path, source)) = find_llvm_tool_with_source(runner, name) {
            let version = run_version_probe(runner, &path, &["--version"]);
            tools.push(LlvmToolEntry {
                name: (*name).to_owned(),
                path,
                version,
                source,
            });
        }
    }
    tools
}

/// Computes the lowercase 64-character SHA-256 hex digest of a file using streaming 64 KiB reads.
pub fn sha256_file_hex(path: &Path) -> Result<String, OmniRustUpError> {
    let mut file = File::open(path).map_err(|err| OmniRustUpError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf).map_err(|err| OmniRustUpError::Io {
            path: path.display().to_string(),
            message: err.to_string(),
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Probes all standard companion verification/analysis tools truthfully, recording streaming
/// SHA-256 digests and version strings for available tools and never fabricating absent tools.
#[must_use]
pub fn discover_companion_tools(
    runner: &OsProcessRunner,
    has_nightly: bool,
) -> Vec<CompanionToolEntry> {
    let rustup_canon = find_rustup_bin().and_then(|p| fs::canonicalize(p).ok());
    let mut results = Vec::with_capacity(COMPANION_TOOL_SPECS.len());

    for spec in COMPANION_TOOL_SPECS {
        let Some(path) = find_first_on_path_or_cargo_bin(spec.name) else {
            let status = if spec.requires_nightly && !has_nightly {
                ToolCapabilityStatus::RequiresNightly {
                    reason: format!("{} requires nightly ({})", spec.name, spec.install_hint),
                }
            } else {
                ToolCapabilityStatus::Missing {
                    install_hint: spec.install_hint.to_owned(),
                }
            };
            results.push(CompanionToolEntry {
                name: spec.name.to_owned(),
                status,
                sha256: None,
            });
            continue;
        };

        let probe_result = probe_companion_version(runner, &path, spec.subcommand);
        let proxy = is_rustup_proxy(&path, rustup_canon.as_deref());

        if spec.requires_nightly && (!has_nightly || probe_result.is_err()) {
            let detail = probe_result
                .err()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| spec.install_hint.to_owned());
            results.push(CompanionToolEntry {
                name: spec.name.to_owned(),
                status: ToolCapabilityStatus::RequiresNightly { reason: detail },
                sha256: None,
            });
            continue;
        }

        if proxy && probe_result.is_err() {
            let detail = probe_result
                .err()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| spec.install_hint.to_owned());
            results.push(CompanionToolEntry {
                name: spec.name.to_owned(),
                status: ToolCapabilityStatus::Missing {
                    install_hint: detail,
                },
                sha256: None,
            });
            continue;
        }

        let version = probe_result.ok();
        let sha256 = sha256_file_hex(&path).ok();
        results.push(CompanionToolEntry {
            name: spec.name.to_owned(),
            status: ToolCapabilityStatus::Available {
                path: path.display().to_string(),
                version,
            },
            sha256,
        });
    }

    results
}

fn probe_companion_version(
    runner: &OsProcessRunner,
    path: &Path,
    subcommand: Option<&str>,
) -> Result<String, String> {
    let mut attempts: Vec<Vec<&str>> = Vec::new();
    if let Some(sub) = subcommand {
        attempts.push(vec![sub, "--version"]);
    }
    attempts.push(vec!["--version"]);

    let mut last_err = String::new();
    for args in attempts {
        let mut spec = CommandSpec::new(path.to_string_lossy().into_owned(), args.iter().copied());
        spec.timeout_ms = 5_000;
        spec.max_output_bytes = 64 * 1024;
        match runner.run(&spec) {
            Ok(out) if out.success() => {
                if let Some(line) = first_non_empty_line(&out.stdout_lossy())
                    .or_else(|| first_non_empty_line(&out.stderr_lossy()))
                {
                    return Ok(line);
                }
                return Ok(String::new());
            }
            Ok(out) => {
                if let Some(err_line) = first_non_empty_line(&out.stderr_lossy())
                    .or_else(|| first_non_empty_line(&out.stdout_lossy()))
                {
                    last_err = err_line;
                }
            }
            Err(err) => {
                last_err = err.to_string();
            }
        }
    }

    Err(last_err)
}

/// Parses `Cargo.toml` (`rust-version`, `edition`) and optional `rust-toolchain.toml` (or legacy
/// `rust-toolchain`) inside `workspace_root`.
pub fn parse_workspace_hints(
    workspace_root: &Path,
) -> Result<WorkspaceManifestHints, OmniRustUpError> {
    let mut hints = WorkspaceManifestHints::default();

    let cargo_toml = workspace_root.join("Cargo.toml");
    if cargo_toml.is_file() {
        let text = fs::read_to_string(&cargo_toml).map_err(|err| OmniRustUpError::Io {
            path: cargo_toml.display().to_string(),
            message: err.to_string(),
        })?;
        let doc: toml::Value =
            toml::from_str(&text).map_err(|err| OmniRustUpError::ParseManifest {
                path: cargo_toml.display().to_string(),
                message: err.to_string(),
            })?;

        let pkg_rv = doc
            .get("package")
            .and_then(|p| p.get("rust-version"))
            .and_then(toml::Value::as_str);
        let ws_rv = doc
            .get("workspace")
            .and_then(|w| w.get("package"))
            .and_then(|p| p.get("rust-version"))
            .and_then(toml::Value::as_str);
        if let Some(raw_rv) = pkg_rv.or(ws_rv) {
            hints.rust_version = Some(RustVersion::from_str(raw_rv).map_err(|err| {
                OmniRustUpError::ParseManifest {
                    path: cargo_toml.display().to_string(),
                    message: err.to_string(),
                }
            })?);
        }

        let pkg_ed = doc
            .get("package")
            .and_then(|p| p.get("edition"))
            .and_then(toml::Value::as_str);
        let ws_ed = doc
            .get("workspace")
            .and_then(|w| w.get("package"))
            .and_then(|p| p.get("edition"))
            .and_then(toml::Value::as_str);
        if let Some(raw_ed) = pkg_ed.or(ws_ed) {
            hints.edition =
                Some(
                    Edition::from_str(raw_ed).map_err(|err| OmniRustUpError::ParseManifest {
                        path: cargo_toml.display().to_string(),
                        message: err.to_string(),
                    })?,
                );
        }
    }

    let tc_toml = workspace_root.join("rust-toolchain.toml");
    let tc_legacy = workspace_root.join("rust-toolchain");
    if tc_toml.is_file() {
        let text = fs::read_to_string(&tc_toml).map_err(|err| OmniRustUpError::Io {
            path: tc_toml.display().to_string(),
            message: err.to_string(),
        })?;
        let doc: toml::Value =
            toml::from_str(&text).map_err(|err| OmniRustUpError::ParseManifest {
                path: tc_toml.display().to_string(),
                message: err.to_string(),
            })?;
        hints.toolchain_channel = doc
            .get("toolchain")
            .and_then(|t| t.get("channel"))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
    } else if tc_legacy.is_file() {
        let text = fs::read_to_string(&tc_legacy).map_err(|err| OmniRustUpError::Io {
            path: tc_legacy.display().to_string(),
            message: err.to_string(),
        })?;
        if let Some(line) = first_non_empty_line(&text) {
            hints.toolchain_channel = Some(line);
        }
    }

    Ok(hints)
}

/// Resolves the best installed `rustup` toolchain for `workspace_root` (never selecting a
/// shadowing non-rustup binary when any `rustup` toolchain exists).
///
/// Precedence:
/// 1. Explicit `requested_msrv`: exact installed version match, else lowest installed `>= msrv`,
///    else default `rustup` toolchain.
/// 2. `rust-toolchain.toml` (`channel`): exact channel/version match, else default `rustup`.
/// 3. `Cargo.toml` (`rust-version`): same MSRV selection rule.
/// 4. Default `rustup` toolchain (or first installed toolchain).
/// 5. Only if zero `rustup` toolchains exist, falls back to first `rustc`/`cargo` on `$PATH`.
pub fn resolve_for_workspace(
    workspace_root: &Path,
    requested_msrv: Option<RustVersion>,
) -> Result<ResolvedToolchain, OmniRustUpError> {
    let runner = OsProcessRunner::new();
    let hints = parse_workspace_hints(workspace_root)?;
    let toolchains = list_installed_toolchains(&runner)?;
    let rustup_path = find_rustup_bin();

    if toolchains.is_empty() {
        return fallback_system_toolchain(
            &runner,
            rustup_path,
            hints.edition,
            requested_msrv.or(hints.rust_version),
        );
    }

    let (chosen, effective_msrv, reason) = if let Some(msrv) = requested_msrv {
        let (tc, why) = select_by_msrv(&toolchains, msrv)?;
        (tc, Some(msrv), why)
    } else if let Some(channel) = hints.toolchain_channel.as_deref() {
        let (tc, why) = select_by_channel(&toolchains, channel)?;
        (tc, hints.rust_version, why)
    } else if let Some(msrv) = hints.rust_version {
        let (tc, why) = select_by_msrv(&toolchains, msrv)?;
        (tc, Some(msrv), why)
    } else {
        let tc = select_default(&toolchains)?;
        (
            tc,
            None,
            format!("selected default rustup toolchain '{}'", tc.name),
        )
    };

    build_resolved_rustup(
        &runner,
        chosen,
        rustup_path,
        hints.edition,
        effective_msrv,
        reason,
    )
}

/// Resolves an installed `rustup` toolchain matching an explicit channel or version name
/// (such as `"stable"`, `"nightly"`, or `"1.98.1"`).
pub fn resolve_for_channel(channel: &str) -> Result<ResolvedToolchain, OmniRustUpError> {
    let trimmed = channel.trim();
    if trimmed.is_empty() {
        return Err(OmniRustUpError::InvalidInput {
            reason: "toolchain channel must not be empty".to_owned(),
        });
    }
    let runner = OsProcessRunner::new();
    let toolchains = list_installed_toolchains(&runner)?;
    let rustup_path = find_rustup_bin();
    if toolchains.is_empty() {
        return Err(OmniRustUpError::NoToolchainFound {
            reason: format!("no rustup toolchains installed to satisfy channel '{trimmed}'"),
        });
    }
    let (chosen, reason) = select_by_channel(&toolchains, trimmed)?;
    let requested_msrv = RustVersion::from_str(trimmed).ok();
    build_resolved_rustup(&runner, chosen, rustup_path, None, requested_msrv, reason)
}

fn select_default(
    toolchains: &[InstalledToolchain],
) -> Result<&InstalledToolchain, OmniRustUpError> {
    toolchains
        .iter()
        .find(|tc| tc.is_default)
        .or_else(|| toolchains.iter().find(|tc| tc.is_active))
        .or_else(|| toolchains.first())
        .ok_or_else(|| OmniRustUpError::NoToolchainFound {
            reason: "installed rustup toolchain list is empty".to_owned(),
        })
}

fn select_by_msrv(
    toolchains: &[InstalledToolchain],
    msrv: RustVersion,
) -> Result<(&InstalledToolchain, String), OmniRustUpError> {
    // 1. Exact version match (prefer non-nightly, then explicit versioned channel over moving alias).
    let mut exact: Vec<&InstalledToolchain> = toolchains
        .iter()
        .filter(|tc| tc.version == Some(msrv))
        .collect();
    exact.sort_by_key(|tc| {
        (
            tc.is_nightly,
            tc.name.starts_with("stable-"),
            tc.name.as_str(),
        )
    });
    if let Some(tc) = exact.first() {
        return Ok((
            tc,
            format!("exact rustup match for MSRV {msrv} -> '{}'", tc.name),
        ));
    }

    // 2. Lowest installed version >= MSRV (prefer non-nightly).
    let mut newer: Vec<&InstalledToolchain> = toolchains
        .iter()
        .filter(|tc| tc.version.is_some_and(|v| v >= msrv))
        .collect();
    newer.sort_by_key(|tc| {
        (
            tc.is_nightly,
            tc.version
                .unwrap_or(RustVersion::new(u32::MAX, u32::MAX, u32::MAX)),
            tc.name.as_str(),
        )
    });
    if let Some(tc) = newer.first() {
        return Ok((
            tc,
            format!(
                "lowest installed rustup toolchain >= MSRV {msrv} -> '{}'",
                tc.name
            ),
        ));
    }

    // 3. Fall back to default rustup toolchain.
    let tc = select_default(toolchains)?;
    Ok((
        tc,
        format!(
            "no installed toolchain >= MSRV {msrv}; fell back to default rustup toolchain '{}'",
            tc.name
        ),
    ))
}

fn select_by_channel<'a>(
    toolchains: &'a [InstalledToolchain],
    channel: &str,
) -> Result<(&'a InstalledToolchain, String), OmniRustUpError> {
    if let Some(tc) = toolchains.iter().find(|tc| tc.name == channel) {
        return Ok((
            tc,
            format!(
                "exact rustup channel match for '{channel}' -> '{}'",
                tc.name
            ),
        ));
    }

    let prefix = format!("{channel}-");
    let mut prefixed: Vec<&InstalledToolchain> = toolchains
        .iter()
        .filter(|tc| tc.name.starts_with(&prefix))
        .collect();
    prefixed.sort_by_key(|tc| (!tc.is_default, tc.name.as_str()));
    if let Some(tc) = prefixed.first() {
        return Ok((
            tc,
            format!(
                "prefix rustup channel match for '{channel}' -> '{}'",
                tc.name
            ),
        ));
    }

    if let Ok(ver) = RustVersion::from_str(channel) {
        return select_by_msrv(toolchains, ver);
    }

    let tc = select_default(toolchains)?;
    Ok((
        tc,
        format!(
            "channel '{channel}' not installed; fell back to default rustup toolchain '{}'",
            tc.name
        ),
    ))
}

fn build_resolved_rustup(
    runner: &OsProcessRunner,
    chosen: &InstalledToolchain,
    rustup_path: Option<PathBuf>,
    edition: Option<Edition>,
    requested_msrv: Option<RustVersion>,
    selection_reason: String,
) -> Result<ResolvedToolchain, OmniRustUpError> {
    let rustc_path = rustup_which(runner, &chosen.name, "rustc")
        .unwrap_or_else(|| chosen.path.join("bin").join(exe_name("rustc")));
    let cargo_path = rustup_which(runner, &chosen.name, "cargo")
        .unwrap_or_else(|| chosen.path.join("bin").join(exe_name("cargo")));

    if !is_executable_file(&rustc_path) {
        return Err(OmniRustUpError::NoToolchainFound {
            reason: format!(
                "selected rustup toolchain '{}' has no executable rustc at '{}'",
                chosen.name,
                rustc_path.display()
            ),
        });
    }
    if !is_executable_file(&cargo_path) {
        return Err(OmniRustUpError::NoToolchainFound {
            reason: format!(
                "selected rustup toolchain '{}' has no executable cargo at '{}'",
                chosen.name,
                cargo_path.display()
            ),
        });
    }

    let rust_analyzer_path = rustup_which(runner, &chosen.name, "rust-analyzer");
    let clippy_driver_path = rustup_which(runner, &chosen.name, "clippy-driver");
    let sysroot_path = run_version_probe(runner, &rustc_path, &["--print", "sysroot"])
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| chosen.path.exists().then(|| chosen.path.clone()));

    let mut env_overrides = BTreeMap::new();
    env_overrides.insert("RUSTC".to_owned(), rustc_path.display().to_string());
    env_overrides.insert("CARGO".to_owned(), cargo_path.display().to_string());
    env_overrides.insert("RUSTUP_TOOLCHAIN".to_owned(), chosen.name.clone());

    Ok(ResolvedToolchain {
        toolchain_name: chosen.name.clone(),
        rustc_version: chosen.version,
        rustc_version_string: chosen.version_string.clone(),
        rustc_path,
        cargo_path,
        rust_analyzer_path,
        clippy_driver_path,
        sysroot_path,
        rustup_path,
        edition,
        requested_msrv,
        selection_reason,
        is_rustup_managed: true,
        env_overrides,
    })
}

fn fallback_system_toolchain(
    runner: &OsProcessRunner,
    rustup_path: Option<PathBuf>,
    edition: Option<Edition>,
    requested_msrv: Option<RustVersion>,
) -> Result<ResolvedToolchain, OmniRustUpError> {
    let rustc_entries = scan_path_binaries_with_runner(runner, "rustc");
    let cargo_entries = scan_path_binaries_with_runner(runner, "cargo");
    let Some(rustc_entry) = rustc_entries.first() else {
        return Err(OmniRustUpError::NoToolchainFound {
            reason: "no rustup toolchains installed and no rustc found on PATH".to_owned(),
        });
    };
    let Some(cargo_entry) = cargo_entries.first() else {
        return Err(OmniRustUpError::NoToolchainFound {
            reason: "no rustup toolchains installed and no cargo found on PATH".to_owned(),
        });
    };

    let rustc_version = rustc_entry
        .version
        .as_deref()
        .and_then(parse_rustc_version_string);
    let sysroot_path = run_version_probe(runner, &rustc_entry.path, &["--print", "sysroot"])
        .map(PathBuf::from)
        .filter(|p| p.exists());

    let mut env_overrides = BTreeMap::new();
    env_overrides.insert("RUSTC".to_owned(), rustc_entry.path.display().to_string());
    env_overrides.insert("CARGO".to_owned(), cargo_entry.path.display().to_string());

    Ok(ResolvedToolchain {
        toolchain_name: "system-path".to_owned(),
        rustc_version,
        rustc_version_string: rustc_entry.version.clone(),
        rustc_path: rustc_entry.path.clone(),
        cargo_path: cargo_entry.path.clone(),
        rust_analyzer_path: find_first_on_path_or_cargo_bin("rust-analyzer"),
        clippy_driver_path: find_first_on_path_or_cargo_bin("clippy-driver"),
        sysroot_path,
        rustup_path,
        edition,
        requested_msrv,
        selection_reason: "no rustup toolchains available; fell back to system PATH binary"
            .to_owned(),
        is_rustup_managed: false,
        env_overrides,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(path: &str, proxy: bool, homebrew: bool) -> PathBinaryEntry {
        PathBinaryEntry {
            path: PathBuf::from(path),
            canonical_path: Some(PathBuf::from(path)),
            version: None,
            is_rustup_proxy: proxy,
            is_homebrew: homebrew,
        }
    }

    #[test]
    fn evaluates_homebrew_shadowing_accurately() {
        let entries = vec![
            mk_entry("/usr/local/bin/rustc", false, true),
            mk_entry("/Users/demo/.cargo/bin/rustc", true, false),
        ];
        let (shadowed, hint) = evaluate_shadowing(
            &entries,
            Some(Path::new(
                "/Users/demo/.rustup/toolchains/stable-x86_64-apple-darwin/bin/rustc",
            )),
        );
        assert!(shadowed);
        let hint_text = hint.unwrap();
        assert!(hint_text.contains("Homebrew"));
        assert!(hint_text.contains("/usr/local/bin/rustc"));
        assert!(hint_text.contains("$HOME/.cargo/bin"));
    }

    #[test]
    fn rustup_first_is_not_shadowed() {
        let entries = vec![
            mk_entry("/Users/demo/.cargo/bin/rustc", true, false),
            mk_entry("/usr/local/bin/rustc", false, true),
        ];
        let (shadowed, hint) = evaluate_shadowing(&entries, None);
        assert!(!shadowed);
        assert!(hint.is_none());
    }

    #[test]
    fn parses_toolchain_list_v_lines() {
        let sample = "\
stable-x86_64-apple-darwin (active, default) /Users/demo/.rustup/toolchains/stable-x86_64-apple-darwin
1.95.0-x86_64-apple-darwin /Users/demo/.rustup/toolchains/1.95.0-x86_64-apple-darwin
1.98.1-x86_64-apple-darwin /Users/demo/.rustup/toolchains/1.98.1-x86_64-apple-darwin
nightly-2026-11-01-aarch64-apple-darwin /Users/demo/.rustup/toolchains/nightly-2026-11-01-aarch64-apple-darwin
";
        let parsed = parse_toolchain_list_v(sample);
        assert_eq!(parsed.len(), 4);
        assert!(parsed[0].is_default);
        assert!(parsed[0].is_active);
        assert!(!parsed[0].is_nightly);
        assert_eq!(
            parsed[0].host_triple.as_deref(),
            Some("x86_64-apple-darwin")
        );
        assert_eq!(parsed[2].name, "1.98.1-x86_64-apple-darwin");
        assert!(parsed[3].is_nightly);
        assert_eq!(
            parsed[3].host_triple.as_deref(),
            Some("aarch64-apple-darwin")
        );
    }

    #[test]
    fn selects_exact_then_lowest_ge_then_default() {
        let tcs = vec![
            InstalledToolchain {
                name: "stable-x86_64-apple-darwin".to_owned(),
                path: PathBuf::from("/tc/stable"),
                version: Some(RustVersion::new(1, 100, 0)),
                version_string: None,
                is_default: true,
                is_active: true,
                is_nightly: false,
                host_triple: Some("x86_64-apple-darwin".to_owned()),
            },
            InstalledToolchain {
                name: "1.95.0-x86_64-apple-darwin".to_owned(),
                path: PathBuf::from("/tc/1.95.0"),
                version: Some(RustVersion::new(1, 95, 0)),
                version_string: None,
                is_default: false,
                is_active: false,
                is_nightly: false,
                host_triple: Some("x86_64-apple-darwin".to_owned()),
            },
            InstalledToolchain {
                name: "1.98.1-x86_64-apple-darwin".to_owned(),
                path: PathBuf::from("/tc/1.98.1"),
                version: Some(RustVersion::new(1, 98, 1)),
                version_string: None,
                is_default: false,
                is_active: false,
                is_nightly: false,
                host_triple: Some("x86_64-apple-darwin".to_owned()),
            },
        ];

        let (exact, _) = select_by_msrv(&tcs, RustVersion::new(1, 98, 1)).unwrap();
        assert_eq!(exact.name, "1.98.1-x86_64-apple-darwin");

        let (lowest, _) = select_by_msrv(&tcs, RustVersion::new(1, 90, 0)).unwrap();
        assert_eq!(lowest.name, "1.95.0-x86_64-apple-darwin");

        let (fallback, _) = select_by_msrv(&tcs, RustVersion::new(1, 105, 0)).unwrap();
        assert_eq!(fallback.name, "stable-x86_64-apple-darwin");
    }

    #[test]
    fn parses_workspace_hints_cargo_and_rust_toolchain() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace.package]\nedition = \"2024\"\nrust-version = \"1.88.0\"\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"1.98.1\"\n",
        )
        .unwrap();

        let hints = parse_workspace_hints(dir.path()).unwrap();
        assert_eq!(hints.edition, Some(Edition::E2024));
        assert_eq!(hints.rust_version, Some(RustVersion::new(1, 88, 0)));
        assert_eq!(hints.toolchain_channel.as_deref(), Some("1.98.1"));
    }

    #[test]
    fn sha256_streaming_matches_known_digest() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("hello.txt");
        fs::write(&file, b"hello").unwrap();
        let digest = sha256_file_hex(&file).unwrap();
        assert_eq!(
            digest,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}

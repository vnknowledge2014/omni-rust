//! Host environment doctor summarizing hardware, PATH shadowing, toolchains, LLVM, and companions.

use std::path::Path;

use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::schema::{Edition, HardwareProfileV1, RustVersion, SCHEMA_VERSION};
use omni_rust_ports::{ClockPort, OsClock, OsProcessRunner};
use serde::{Deserialize, Serialize};

use crate::OmniRustUpError;
use crate::resolver::{
    CompanionToolEntry, InstalledToolchain, LlvmToolEntry, PathBinaryEntry, ResolvedToolchain,
    detect_path_shadowing, discover_companion_tools, discover_llvm_tools, find_rustup_bin,
    list_installed_targets, list_installed_toolchains, parse_workspace_hints,
    resolve_for_workspace,
};

/// Comprehensive host and workspace diagnostics report (`omni-rust doctor --json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReportV1 {
    /// Canonical schema version (`omni_rust_core::schema::SCHEMA_VERSION`).
    pub schema_version: String,
    /// RFC 3339 generation timestamp.
    pub generated_at: String,
    /// Audited workspace root path.
    pub workspace_root: String,
    /// Detected host CPU SIMD tier, cores, cache line, OS, and architecture.
    pub hardware: HardwareProfileV1,
    /// Resolved `rustup` binary path, if installed.
    pub rustup_path: Option<String>,
    /// `true` when a non-rustup `rustc` shadows `rustup` on `$PATH`.
    pub path_shadowing_detected: bool,
    /// Ordered unique `rustc` binaries found on `$PATH`.
    pub path_rustc_entries: Vec<PathBinaryEntry>,
    /// Ordered unique `cargo` binaries found on `$PATH`.
    pub path_cargo_entries: Vec<PathBinaryEntry>,
    /// Path reported by `rustup which rustc`, when available.
    pub rustup_which_rustc: Option<String>,
    /// Remediation instructions when `$PATH` shadowing is detected.
    pub shadowing_fix_hint: Option<String>,
    /// Installed `rustup` toolchains with parsed versions.
    pub installed_toolchains: Vec<InstalledToolchain>,
    /// Installed target triples for the default toolchain.
    pub installed_targets: Vec<String>,
    /// Discovered LLVM inspection and modeling tools.
    pub llvm_tools: Vec<LlvmToolEntry>,
    /// Companion tool capability matrix with truthful availability and SHA-256 digests.
    pub companion_tools: Vec<CompanionToolEntry>,
    /// Workspace manifest `rust-version`, if declared.
    pub manifest_msrv: Option<RustVersion>,
    /// Workspace manifest `edition`, if declared.
    pub manifest_edition: Option<Edition>,
    /// Workspace `rust-toolchain(.toml)` channel override, if declared.
    pub toolchain_channel_override: Option<String>,
    /// Resolved toolchain selected for `workspace_root`, if any usable toolchain exists.
    pub resolved_workspace_toolchain: Option<ResolvedToolchain>,
}

/// Runs a full non-mutating diagnostic audit of the host machine and `workspace_root`.
pub fn run_doctor(workspace_root: &Path) -> Result<DoctorReportV1, OmniRustUpError> {
    let runner = OsProcessRunner::new();
    let clock = OsClock::new();

    let hardware = HardwareProfile::detect();
    let rustup_path = find_rustup_bin().map(|p| p.display().to_string());
    let shadow = detect_path_shadowing(&runner);
    let installed_toolchains = list_installed_toolchains(&runner)?;
    let has_nightly = installed_toolchains.iter().any(|tc| tc.is_nightly);
    let default_tc = installed_toolchains
        .iter()
        .find(|tc| tc.is_default)
        .map(|tc| tc.name.as_str());
    let installed_targets = list_installed_targets(&runner, default_tc)?;
    let llvm_tools = discover_llvm_tools(&runner);
    let companion_tools = discover_companion_tools(&runner, has_nightly);
    let hints = parse_workspace_hints(workspace_root)?;
    let resolved_workspace_toolchain = resolve_for_workspace(workspace_root, None).ok();

    Ok(DoctorReportV1 {
        schema_version: SCHEMA_VERSION.to_owned(),
        generated_at: clock.now_rfc3339(),
        workspace_root: workspace_root.display().to_string(),
        hardware,
        rustup_path,
        path_shadowing_detected: shadow.shadowing_detected,
        path_rustc_entries: shadow.path_rustc_entries,
        path_cargo_entries: shadow.path_cargo_entries,
        rustup_which_rustc: shadow.rustup_which_rustc.map(|p| p.display().to_string()),
        shadowing_fix_hint: shadow.shadowing_fix_hint,
        installed_toolchains,
        installed_targets,
        llvm_tools,
        companion_tools,
        manifest_msrv: hints.rust_version,
        manifest_edition: hints.edition,
        toolchain_channel_override: hints.toolchain_channel,
        resolved_workspace_toolchain,
    })
}

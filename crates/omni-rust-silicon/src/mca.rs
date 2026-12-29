//! Cross-architecture `rustc --emit=asm` + `llvm-mca -json` microarchitectural modeling.

use std::fs;
use std::path::{Path, PathBuf};

use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::schema::{McaMetricsV1, SiliconReportV1};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::{ResolvedToolchain, find_llvm_tool, resolve_for_workspace};
use serde::Deserialize;

use crate::SiliconError;

const DEFAULT_MCA_ITERATIONS: u32 = 100;
const COMPILE_TIMEOUT_MS: u64 = 60_000;
const MCA_TIMEOUT_MS: u64 = 30_000;

/// Input specification for compiling a Rust snippet and analyzing one symbol with `llvm-mca`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McaRequest {
    /// Standalone Rust library source containing the target symbol.
    pub source: String,
    /// Unmangled symbol name (without leading Mach-O `_`).
    pub symbol: String,
    /// LLVM target triple (for example `"x86_64-apple-darwin"` or `"aarch64-apple-darwin"`).
    pub target_triple: String,
    /// LLVM `-mcpu` selector (for example `"skylake"` or `"apple-m3"`).
    pub mcpu: String,
    /// Optional `-C target-feature=...` flag forwarded to `rustc`.
    pub target_features: Option<String>,
    /// Number of simulated loop iterations passed to `llvm-mca -iterations`.
    pub iterations: u32,
}

#[derive(Debug, Deserialize)]
struct McaJsonDocument {
    #[serde(rename = "CodeRegions", default)]
    code_regions: Vec<McaCodeRegion>,
    #[serde(rename = "TargetInfo")]
    target_info: Option<McaTargetInfo>,
}

#[derive(Debug, Deserialize)]
struct McaTargetInfo {
    #[serde(rename = "CPUName")]
    cpu_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct McaCodeRegion {
    #[serde(rename = "Instructions", default)]
    instructions: Vec<String>,
    #[serde(rename = "SummaryView")]
    summary_view: Option<McaSummaryView>,
}

#[derive(Debug, Deserialize)]
struct McaSummaryView {
    #[serde(rename = "Instructions")]
    instructions: usize,
    #[serde(rename = "Iterations")]
    iterations: Option<u64>,
    #[serde(rename = "TotalCycles")]
    total_cycles: Option<u64>,
    #[serde(rename = "DispatchWidth")]
    dispatch_width: Option<u64>,
    #[serde(rename = "TotaluOps")]
    total_uops: f64,
    #[serde(rename = "BlockRThroughput")]
    block_rthroughput: f64,
    #[serde(rename = "IPC")]
    ipc: f64,
    #[serde(rename = "uOpsPerCycle")]
    uops_per_cycle: Option<f64>,
}

/// Extracts clean instruction lines (and local basic-block labels) for `symbol` from Mach-O or
/// ELF assembly emitted by `rustc --emit=asm`.
///
/// Matches both Mach-O (`_<symbol>:`) and ELF (`<symbol>:`) labels, strips assembler directives,
/// metadata, blank lines, and comment-only lines, and preserves local basic-block labels (such as
/// `LBB0_1:` and `.LBB0_1:`) so branch targets remain defined when piped into `llvm-mca`.
pub fn extract_symbol_instructions(asm: &str, symbol: &str) -> Result<String, SiliconError> {
    let clean_sym = symbol.trim().trim_start_matches('_');
    if clean_sym.is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "symbol name must not be empty".to_owned(),
        });
    }

    let macho_label = format!("_{clean_sym}:");
    let elf_label = format!("{clean_sym}:");

    let mut in_symbol = false;
    let mut found_symbol = false;
    let mut output_lines: Vec<&str> = Vec::new();
    let mut instruction_count: usize = 0;

    for raw_line in asm.lines() {
        let trimmed = raw_line.trim();
        if !in_symbol {
            if matches_label(trimmed, &macho_label) || matches_label(trimmed, &elf_label) {
                in_symbol = true;
                found_symbol = true;
            }
            continue;
        }

        if is_end_of_symbol(trimmed) {
            break;
        }
        if trimmed.is_empty() || is_comment_line(trimmed) {
            continue;
        }
        if is_local_bb_label(trimmed) {
            output_lines.push(trimmed);
            continue;
        }
        if trimmed.starts_with('.') {
            continue;
        }
        // Stop at the beginning of a subsequent non-local label.
        if is_non_local_label(trimmed) {
            break;
        }

        output_lines.push(trimmed);
        instruction_count += 1;
    }

    if !found_symbol {
        return Err(SiliconError::SymbolNotFound {
            symbol: clean_sym.to_owned(),
        });
    }
    if instruction_count == 0 {
        return Err(SiliconError::SymbolEmpty {
            symbol: clean_sym.to_owned(),
        });
    }

    let mut joined = output_lines.join("\n");
    joined.push('\n');
    Ok(joined)
}

fn matches_label(trimmed: &str, label: &str) -> bool {
    if trimmed == label {
        return true;
    }
    if let Some(rest) = trimmed.strip_prefix(label) {
        let rest = rest.trim_start();
        return rest.is_empty() || is_comment_line(rest);
    }
    false
}

fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with('#') || trimmed.starts_with("//") || trimmed.starts_with(';')
}

fn is_end_of_symbol(trimmed: &str) -> bool {
    trimmed.starts_with(".cfi_endproc")
        || trimmed.starts_with(".size")
        || trimmed.starts_with(".subsections_via_symbols")
        || trimmed.starts_with(".section")
        || trimmed == ".text"
        || trimmed.starts_with(".text.")
        || trimmed == ".data"
        || trimmed.starts_with(".data.")
        || trimmed.starts_with(".Lfunc_end")
        || trimmed.starts_with("Lfunc_end")
}

fn is_local_bb_label(trimmed: &str) -> bool {
    let Some(name) = label_name(trimmed) else {
        return false;
    };
    if name.starts_with(".Lfunc_end")
        || name.starts_with("Lfunc_end")
        || name.starts_with(".Ldebug")
        || name.starts_with("Ldebug")
    {
        return false;
    }
    let stripped = name.strip_prefix('.').unwrap_or(name);
    if stripped.starts_with("LBB")
        || stripped.starts_with("Ltmp")
        || stripped.starts_with("LCPI")
        || stripped.starts_with("LJTI")
        || stripped.starts_with("Ljti")
        || stripped.starts_with("lCPI")
    {
        return true;
    }
    if let Some(digits) = stripped.strip_prefix('L') {
        return !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit() || b == b'_');
    }
    false
}

fn is_non_local_label(trimmed: &str) -> bool {
    let Some(name) = label_name(trimmed) else {
        return false;
    };
    !name.starts_with('.') && !is_local_bb_label(trimmed)
}

fn label_name(trimmed: &str) -> Option<&str> {
    // Reject instruction lines that happen to contain a colon (e.g., segment overrides `%fs:0x28`).
    let (candidate, rest) = trimmed.split_once(':')?;
    if candidate.is_empty()
        || candidate
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b == b'%' || b == b'(' || b == b'[')
    {
        return None;
    }
    let rest = rest.trim_start();
    if rest.is_empty() || is_comment_line(rest) {
        Some(candidate)
    } else {
        None
    }
}

/// Parses real `llvm-mca -json` output into [`McaMetricsV1`].
///
/// Extracts instruction count, total micro-ops, reciprocal block throughput, IPC, packed SIMD
/// ratio, branch ratio, and concise audit lines from `CodeRegions[0]`.
pub fn parse_llvm_mca_json(
    json_str: &str,
    target_triple: &str,
    mcpu: &str,
    symbol: &str,
) -> Result<McaMetricsV1, SiliconError> {
    let doc: McaJsonDocument =
        serde_json::from_str(json_str).map_err(|err| SiliconError::ParseOutput {
            kind: "llvm-mca JSON",
            message: err.to_string(),
        })?;

    let region = doc
        .code_regions
        .first()
        .ok_or_else(|| SiliconError::ParseOutput {
            kind: "llvm-mca JSON",
            message: "missing CodeRegions[0]".to_owned(),
        })?;

    let summary = region
        .summary_view
        .as_ref()
        .ok_or_else(|| SiliconError::ParseOutput {
            kind: "llvm-mca JSON",
            message: "missing CodeRegions[0].SummaryView".to_owned(),
        })?;

    if !summary.total_uops.is_finite()
        || !summary.block_rthroughput.is_finite()
        || !summary.ipc.is_finite()
    {
        return Err(SiliconError::ParseOutput {
            kind: "llvm-mca JSON",
            message: "non-finite floating-point value in SummaryView".to_owned(),
        });
    }

    let region_len = region.instructions.len();
    let simd_count = region
        .instructions
        .iter()
        .filter(|insn| is_simd_instruction(insn, target_triple))
        .count();
    let branch_count = region
        .instructions
        .iter()
        .filter(|insn| is_branch_instruction(insn))
        .count();

    let (simd_instruction_ratio, branch_instruction_ratio) = if region_len > 0 {
        let denom = region_len as f64;
        (simd_count as f64 / denom, branch_count as f64 / denom)
    } else {
        (0.0, 0.0)
    };

    let mut raw_summary_lines = Vec::new();
    if let Some(cpu_name) = doc.target_info.and_then(|ti| ti.cpu_name) {
        raw_summary_lines.push(format!("llvm_cpu_name={cpu_name}"));
    }
    if let Some(iters) = summary.iterations {
        raw_summary_lines.push(format!("iterations={iters}"));
    }
    if let Some(cycles) = summary.total_cycles {
        raw_summary_lines.push(format!("total_cycles={cycles}"));
    }
    if let Some(width) = summary.dispatch_width {
        raw_summary_lines.push(format!("dispatch_width={width}"));
    }
    if let Some(uops_per_cycle) = summary.uops_per_cycle
        && uops_per_cycle.is_finite()
    {
        raw_summary_lines.push(format!("uops_per_cycle={uops_per_cycle:.3}"));
    }
    raw_summary_lines.push(format!("region_instructions={region_len}"));
    raw_summary_lines.push(format!("simd_instructions={simd_count}/{region_len}"));
    raw_summary_lines.push(format!("branch_instructions={branch_count}/{region_len}"));

    Ok(McaMetricsV1 {
        target_triple: target_triple.to_owned(),
        mcpu: mcpu.to_owned(),
        symbol: symbol.trim().trim_start_matches('_').to_owned(),
        instructions: summary.instructions,
        total_uops: summary.total_uops,
        block_rthroughput: summary.block_rthroughput,
        ipc: summary.ipc,
        simd_instruction_ratio,
        branch_instruction_ratio,
        raw_summary_lines,
    })
}

fn is_branch_instruction(insn: &str) -> bool {
    let Some(mnemonic) = insn.split_whitespace().next() else {
        return false;
    };
    let m = mnemonic.to_ascii_lowercase();
    if matches!(
        m.as_str(),
        "jmp"
            | "jmpq"
            | "jmpl"
            | "je"
            | "jne"
            | "jz"
            | "jnz"
            | "jg"
            | "jge"
            | "jl"
            | "jle"
            | "ja"
            | "jae"
            | "jb"
            | "jbe"
            | "jc"
            | "jnc"
            | "jo"
            | "jno"
            | "js"
            | "jns"
            | "jp"
            | "jnp"
            | "jpe"
            | "jpo"
            | "jrcxz"
            | "jecxz"
            | "loop"
            | "loope"
            | "loopne"
            | "call"
            | "callq"
            | "ret"
            | "retq"
            | "b"
            | "bl"
            | "br"
            | "blr"
            | "cbz"
            | "cbnz"
            | "tbz"
            | "tbnz"
    ) {
        return true;
    }
    m.starts_with("b.")
}

fn is_simd_instruction(insn: &str, target_triple: &str) -> bool {
    if is_branch_instruction(insn) {
        return false;
    }
    let Some(mnemonic) = insn.split_whitespace().next() else {
        return false;
    };
    let m = mnemonic.to_ascii_lowercase();
    let lower = insn.to_ascii_lowercase();

    if target_triple.starts_with("aarch64") || target_triple.starts_with("arm64") {
        // Explicit NEON/ASIMD packed arrangement suffixes (e.g. `fmul.4s`, `fadd.2d`, `dup.4s`).
        if let Some((_, suffix)) = m.split_once('.')
            && matches!(
                suffix,
                "4s" | "2s" | "2d" | "8h" | "4h" | "16b" | "8b" | "1d"
            )
        {
            return true;
        }
        // 128-bit NEON vector register loads/stores (`ldp q1, q2, [...]`, `stp q1, q0, [...]`, `ldr q1, [...]`).
        if matches!(
            m.as_str(),
            "ldp" | "stp" | "ldr" | "str" | "ld1" | "st1" | "ld2" | "st2" | "ld4" | "st4"
        ) && has_aarch64_q_reg(&lower)
        {
            return true;
        }
        if matches!(
            m.as_str(),
            "movi"
                | "fmov"
                | "dup"
                | "fmla"
                | "fmls"
                | "sdot"
                | "udot"
                | "faddv"
                | "addv"
                | "saddlp"
        ) && (has_aarch64_v_reg(&lower) || has_aarch64_q_reg(&lower))
        {
            return true;
        }
        return false;
    }

    // x86 / x86-64 packed SIMD (AVX-512, AVX2, AVX, SSE*).
    if matches!(m.as_str(), "vzeroupper" | "vzeroall") {
        return false;
    }
    if lower.contains("%ymm")
        || lower.contains("%zmm")
        || lower.contains("ymm")
        || lower.contains("zmm")
    {
        return true;
    }
    // Packed AVX/SSE vector ops operating on %xmm registers (excludes scalar `*ss`/`*sd`).
    if m.starts_with("vbroadcast")
        || m.starts_with("vfmadd")
        || m.starts_with("vfmsub")
        || m.starts_with("vfnmadd")
        || m.starts_with("vfnmsub")
        || m.starts_with("vgather")
        || m.starts_with("vscatter")
        || m.starts_with("vperm")
        || m.starts_with("vblend")
        || m.starts_with("vpadd")
        || m.starts_with("vpsub")
        || m.starts_with("vpmul")
        || m.starts_with("vpxor")
        || m.starts_with("vpor")
        || m.starts_with("vpand")
        || m.starts_with("vpshuf")
        || m.starts_with("vmovdqu")
        || m.starts_with("vmovdqa")
        || m.starts_with("padd")
        || m.starts_with("psub")
        || m.starts_with("pmul")
        || m.starts_with("pmadd")
        || m.starts_with("pshuf")
        || m.starts_with("unpck")
        || m.starts_with("shufp")
        || m.starts_with("movdqu")
        || m.starts_with("movdqa")
        || matches!(m.as_str(), "pxor" | "pand" | "por" | "pandn")
    {
        return true;
    }
    // Packed floating-point ops (`mulps`, `vmulps`, `addpd`, `vaddpd`, `movups`, `movaps`, etc.).
    let base = m.strip_prefix('v').unwrap_or(m.as_str());
    (base.ends_with("ps") || base.ends_with("pd"))
        && (lower.contains("xmm") || lower.contains("ymm") || lower.contains("zmm"))
}

fn has_aarch64_q_reg(lower: &str) -> bool {
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| {
            tok.strip_prefix('q')
                .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        })
}

fn has_aarch64_v_reg(lower: &str) -> bool {
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| {
            tok.strip_prefix('v')
                .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// Resolves a rustup-managed toolchain via `omni-rust-up` without inheriting an arbitrary workspace's
/// `rust-toolchain.toml` or Homebrew `$PATH` shadowing.
pub(crate) fn resolve_rustup_toolchain(
    scratch_dir: &Path,
) -> Result<ResolvedToolchain, SiliconError> {
    resolve_for_workspace(scratch_dir, None).map_err(|err| SiliconError::Toolchain {
        message: err.to_string(),
    })
}

/// Detects the default LLVM host triple reported by `rustc -vV`.
pub(crate) fn detect_host_triple(
    runner: &OsProcessRunner,
    toolchain: &ResolvedToolchain,
) -> Result<String, SiliconError> {
    let mut spec = CommandSpec::new(toolchain.rustc_path.to_string_lossy().into_owned(), ["-vV"]);
    spec.timeout_ms = 10_000;
    for (k, v) in &toolchain.env_overrides {
        spec.env_set.push((k.clone(), v.clone()));
    }
    let out = runner
        .run(&spec)
        .map_err(|err| SiliconError::CommandFailed {
            program: toolchain.rustc_path.display().to_string(),
            exit_code: None,
            timed_out: false,
            stderr: err.to_string(),
        })?;
    if !out.success() {
        return Err(SiliconError::CommandFailed {
            program: toolchain.rustc_path.display().to_string(),
            exit_code: out.exit_code,
            timed_out: out.timed_out,
            stderr: non_empty_err(&out.stderr_lossy(), &out.stdout_lossy()),
        });
    }
    for line in out.stdout_lossy().lines() {
        if let Some(triple) = line.trim().strip_prefix("host:") {
            let triple = triple.trim();
            if !triple.is_empty() {
                return Ok(triple.to_owned());
            }
        }
    }
    Err(SiliconError::ParseOutput {
        kind: "rustc -vV",
        message: "missing 'host:' line".to_owned(),
    })
}

/// Compiles `req.source` with the `omni-rust-up`-resolved `rustup` `rustc`, extracts `req.symbol`, pipes
/// the cleaned instructions into `llvm-mca -json`, and returns parsed [`McaMetricsV1`].
pub fn analyze_symbol_mca(req: &McaRequest) -> Result<McaMetricsV1, SiliconError> {
    if req.source.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "source must not be empty".to_owned(),
        });
    }
    if req.symbol.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "symbol must not be empty".to_owned(),
        });
    }
    if req.target_triple.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "target_triple must not be empty".to_owned(),
        });
    }
    if req.mcpu.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "mcpu must not be empty".to_owned(),
        });
    }

    let llvm_mca: PathBuf =
        find_llvm_tool("llvm-mca").ok_or_else(|| SiliconError::ToolMissing {
            tool: "llvm-mca".to_owned(),
            hint: "install LLVM (e.g. `brew install llvm`) or add llvm-mca to PATH".to_owned(),
        })?;

    let temp = tempfile::tempdir().map_err(|err| SiliconError::Io {
        path: None,
        message: err.to_string(),
    })?;
    let toolchain = resolve_rustup_toolchain(temp.path())?;
    let runner = OsProcessRunner::new();

    let src_path = temp.path().join("snippet.rs");
    let asm_path = temp.path().join("snippet.s");
    fs::write(&src_path, req.source.as_bytes()).map_err(|err| SiliconError::Io {
        path: Some(src_path.display().to_string()),
        message: err.to_string(),
    })?;

    let edition = if req.source.contains("unsafe(no_mangle)") {
        "2024"
    } else {
        "2021"
    };

    let mut rustc_args = vec![
        "--edition".to_owned(),
        edition.to_owned(),
        "--crate-type=lib".to_owned(),
        "-C".to_owned(),
        "opt-level=3".to_owned(),
        "--target".to_owned(),
        req.target_triple.clone(),
        "-C".to_owned(),
        format!("target-cpu={}", req.mcpu),
        "--emit=asm".to_owned(),
        "-o".to_owned(),
        asm_path.display().to_string(),
        src_path.display().to_string(),
    ];
    if let Some(features) = req.target_features.as_deref()
        && !features.trim().is_empty()
    {
        rustc_args.push("-C".to_owned());
        rustc_args.push(format!("target-feature={}", features.trim()));
    }

    let mut rustc_spec = CommandSpec::new(
        toolchain.rustc_path.to_string_lossy().into_owned(),
        rustc_args,
    );
    rustc_spec.timeout_ms = COMPILE_TIMEOUT_MS;
    for (k, v) in &toolchain.env_overrides {
        rustc_spec.env_set.push((k.clone(), v.clone()));
    }

    let rustc_out = runner
        .run(&rustc_spec)
        .map_err(|err| SiliconError::CommandFailed {
            program: toolchain.rustc_path.display().to_string(),
            exit_code: None,
            timed_out: false,
            stderr: err.to_string(),
        })?;
    if !rustc_out.success() {
        return Err(SiliconError::CommandFailed {
            program: toolchain.rustc_path.display().to_string(),
            exit_code: rustc_out.exit_code,
            timed_out: rustc_out.timed_out,
            stderr: non_empty_err(&rustc_out.stderr_lossy(), &rustc_out.stdout_lossy()),
        });
    }

    let asm = fs::read_to_string(&asm_path).map_err(|err| SiliconError::Io {
        path: Some(asm_path.display().to_string()),
        message: err.to_string(),
    })?;
    let extracted = extract_symbol_instructions(&asm, &req.symbol)?;

    let iterations = if req.iterations == 0 {
        DEFAULT_MCA_ITERATIONS
    } else {
        req.iterations
    };
    let mut mca_spec = CommandSpec::new(
        llvm_mca.to_string_lossy().into_owned(),
        [
            format!("-mtriple={}", req.target_triple),
            format!("-mcpu={}", req.mcpu),
            format!("-iterations={iterations}"),
            "-json".to_owned(),
        ],
    );
    mca_spec.timeout_ms = MCA_TIMEOUT_MS;
    mca_spec.stdin = Some(extracted.into_bytes());

    let mca_out = runner
        .run(&mca_spec)
        .map_err(|err| SiliconError::CommandFailed {
            program: llvm_mca.display().to_string(),
            exit_code: None,
            timed_out: false,
            stderr: err.to_string(),
        })?;
    if !mca_out.success() {
        return Err(SiliconError::CommandFailed {
            program: llvm_mca.display().to_string(),
            exit_code: mca_out.exit_code,
            timed_out: mca_out.timed_out,
            stderr: non_empty_err(&mca_out.stderr_lossy(), &mca_out.stdout_lossy()),
        });
    }

    parse_llvm_mca_json(
        &mca_out.stdout_lossy(),
        &req.target_triple,
        &req.mcpu,
        &req.symbol,
    )
}

/// Detects the host hardware profile and evaluates `symbol` across every `(target_triple, mcpu)`
/// pair in `targets`.
pub fn inspect_multi_arch(
    source: &str,
    symbol: &str,
    targets: &[(&str, &str)],
) -> Result<SiliconReportV1, SiliconError> {
    if targets.is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "at least one (target_triple, mcpu) target is required".to_owned(),
        });
    }
    let host = HardwareProfile::detect();
    let mut target_reports = Vec::with_capacity(targets.len());
    for &(triple, mcpu) in targets {
        let req = McaRequest {
            source: source.to_owned(),
            symbol: symbol.to_owned(),
            target_triple: triple.to_owned(),
            mcpu: mcpu.to_owned(),
            target_features: None,
            iterations: DEFAULT_MCA_ITERATIONS,
        };
        target_reports.push(analyze_symbol_mca(&req)?);
    }
    Ok(SiliconReportV1 {
        host,
        target_reports,
    })
}

fn non_empty_err(stderr: &str, stdout: &str) -> String {
    let err = stderr.trim();
    if !err.is_empty() {
        return err.to_owned();
    }
    stdout.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_macho_symbol_keeping_local_bb_labels() {
        let asm = "\
\t.section\t__TEXT,__text,regular,pure_instructions
\t.globl\t_hot_fn
\t.p2align\t4
_hot_fn:
\t.cfi_startproc
\ttestq\t%rdx, %rdx
\tje\tLBB0_1
\t.p2align\t4
LBB0_1:
\tvaddps\t(%rdi), %ymm0, %ymm0
\tretq
\t.cfi_endproc
.subsections_via_symbols
";
        let extracted = extract_symbol_instructions(asm, "hot_fn").unwrap();
        assert_eq!(
            extracted,
            "testq\t%rdx, %rdx\nje\tLBB0_1\nLBB0_1:\nvaddps\t(%rdi), %ymm0, %ymm0\nretq\n"
        );
    }

    #[test]
    fn extracts_elf_symbol_stopping_at_next_label_or_size() {
        let asm = "\
\t.text
\t.globl\tvec_add
vec_add:
.LBB0_0:
\t// comment line
\t# another comment
\tfmul.4s\tv1, v1, v0[0]
\tret
.Lfunc_end0:
\t.size\tvec_add, .Lfunc_end0-vec_add
other_fn:
\tret
";
        let extracted = extract_symbol_instructions(asm, "vec_add").unwrap();
        assert_eq!(extracted, ".LBB0_0:\nfmul.4s\tv1, v1, v0[0]\nret\n");
    }

    #[test]
    fn missing_or_empty_symbol_errors_cleanly() {
        let err = extract_symbol_instructions("_other:\n\tretq\n", "missing").unwrap_err();
        assert_eq!(
            err,
            SiliconError::SymbolNotFound {
                symbol: "missing".to_owned()
            }
        );
        let empty =
            extract_symbol_instructions("_empty:\n\t.cfi_startproc\n\t.cfi_endproc\n", "empty")
                .unwrap_err();
        assert_eq!(
            empty,
            SiliconError::SymbolEmpty {
                symbol: "empty".to_owned()
            }
        );
    }

    #[test]
    fn parses_real_llvm_23_json_shape_and_ratios() {
        let sample = r#"{
  "CodeRegions": [
    {
      "Instructions": [
        "vbroadcastss\t%xmm0, %ymm0",
        "vmulps\t(%rdi), %ymm0, %ymm0",
        "vaddps\t(%rsi), %ymm0, %ymm0",
        "vmovups\t%ymm0, (%rsi)",
        "popq\t%rbp",
        "vzeroupper",
        "retq"
      ],
      "SummaryView": {
        "BlockRThroughput": 1.5,
        "DispatchWidth": 6,
        "IPC": 1.25,
        "Instructions": 700,
        "Iterations": 100,
        "TotalCycles": 560,
        "TotaluOps": 900,
        "uOpsPerCycle": 1.607
      }
    }
  ],
  "TargetInfo": { "CPUName": "skylake" }
}"#;
        let metrics =
            parse_llvm_mca_json(sample, "x86_64-apple-darwin", "skylake", "axpy_f32_8").unwrap();
        assert_eq!(metrics.instructions, 700);
        assert_eq!(metrics.total_uops, 900.0);
        assert_eq!(metrics.block_rthroughput, 1.5);
        assert_eq!(metrics.ipc, 1.25);
        assert!((metrics.simd_instruction_ratio - (4.0 / 7.0)).abs() < 1e-9);
        assert!((metrics.branch_instruction_ratio - (1.0 / 7.0)).abs() < 1e-9);
        assert!(
            metrics
                .raw_summary_lines
                .iter()
                .any(|l| l == "llvm_cpu_name=skylake")
        );
    }

    #[test]
    fn classifies_aarch64_neon_and_branches() {
        assert!(is_simd_instruction(
            "ldp\tq1, q2, [x0]",
            "aarch64-apple-darwin"
        ));
        assert!(is_simd_instruction(
            "fmul.4s\tv1, v1, v0[0]",
            "aarch64-apple-darwin"
        ));
        assert!(is_simd_instruction(
            "fadd.4s\tv1, v1, v3",
            "aarch64-apple-darwin"
        ));
        assert!(is_simd_instruction(
            "stp\tq1, q0, [x1]",
            "aarch64-apple-darwin"
        ));
        assert!(!is_simd_instruction(
            "add\tx0, x0, #1",
            "aarch64-apple-darwin"
        ));
        assert!(is_branch_instruction("b.ne\tLBB0_7"));
        assert!(is_branch_instruction("cbz\tx2, LBB0_6"));
        assert!(is_branch_instruction("ret"));
        assert!(!is_simd_instruction(
            "vmulss\t(%rdi), %xmm0, %xmm1",
            "x86_64-apple-darwin"
        ));
    }
}

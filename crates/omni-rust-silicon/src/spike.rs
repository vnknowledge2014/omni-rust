//! Isolated release micro-spike harness measuring latency percentiles, allocations, and optional MCA.

use std::fs;
use std::path::{Path, PathBuf};

use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::schema::{McaMetricsV1, MicroSpikeComparisonV1, MicroSpikeVariantResultV1};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use serde::Deserialize;

use crate::SiliconError;
use crate::mca::{McaRequest, analyze_symbol_mca, detect_host_triple, resolve_rustup_toolchain};

const HARNESS_BUILD_TIMEOUT_MS: u64 = 180_000;
const HARNESS_RUN_TIMEOUT_MS: u64 = 60_000;

/// Specification for an empirical side-by-side comparison of two Rust implementation variants.
///
/// Each variant snippet is placed in its own module (`mod variant_a` / `mod variant_b`) with
/// `use super::*;` in scope and must define:
/// - `pub const TYPE_SIZE_BYTES: usize`
/// - `pub fn run_once() -> u64`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicroSpikeSpec {
    /// Human-readable benchmark name recorded in the comparison report.
    pub benchmark_name: String,
    /// Shared Rust type definitions compiled alongside both variants.
    pub shared_types_src: String,
    /// Label for variant A.
    pub variant_a_name: String,
    /// Source body for variant A.
    pub variant_a_src: String,
    /// Label for variant B.
    pub variant_b_name: String,
    /// Source body for variant B.
    pub variant_b_src: String,
    /// Number of unmeasured warmup calls before timing/allocation capture.
    pub warmup_iters: u32,
    /// Number of sampled calls measured for percentiles and allocation counts.
    pub sample_iters: u32,
    /// Optional `#[no_mangle]` symbol exported by each variant for host `llvm-mca` analysis.
    pub mca_symbol: Option<String>,
}

#[derive(Debug, Deserialize)]
struct HarnessOutput {
    variant_a: RawVariantOutput,
    variant_b: RawVariantOutput,
}

#[derive(Debug, Deserialize)]
struct RawVariantOutput {
    alloc_count: u64,
    alloc_bytes: u64,
    type_size_bytes: usize,
    p50_ns: u64,
    p95_ns: u64,
    p99_ns: u64,
}

/// Runs an isolated `--release` micro-spike harness instrumented with `omni-rust-alloc-gate`'s
/// `CountingAllocator`, collects exact latency percentiles and allocation totals for both variants,
/// optionally executes host `llvm-mca` analysis, and returns a grounded [`MicroSpikeComparisonV1`].
pub fn run_micro_spike(spec: &MicroSpikeSpec) -> Result<MicroSpikeComparisonV1, SiliconError> {
    validate_spec(spec)?;

    let alloc_gate_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("omni-rust-alloc-gate")
        .canonicalize()
        .map_err(|err| SiliconError::Io {
            path: Some(env!("CARGO_MANIFEST_DIR").to_owned()),
            message: format!("failed to locate omni-rust-alloc-gate crate: {err}"),
        })?;

    let temp = tempfile::tempdir().map_err(|err| SiliconError::Io {
        path: None,
        message: err.to_string(),
    })?;
    let src_dir = temp.path().join("src");
    fs::create_dir_all(&src_dir).map_err(|err| SiliconError::Io {
        path: Some(src_dir.display().to_string()),
        message: err.to_string(),
    })?;

    let cargo_toml = format!(
        "[package]\nname = \"omni-rust-silicon-spike-harness\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nomni-rust-alloc-gate = {{ path = \"{}\" }}\n\n[workspace]\n",
        toml_escape_path(&alloc_gate_dir)
    );
    let main_rs = render_harness_main(spec);

    let toml_path = temp.path().join("Cargo.toml");
    let main_path = src_dir.join("main.rs");
    fs::write(&toml_path, cargo_toml.as_bytes()).map_err(|err| SiliconError::Io {
        path: Some(toml_path.display().to_string()),
        message: err.to_string(),
    })?;
    fs::write(&main_path, main_rs.as_bytes()).map_err(|err| SiliconError::Io {
        path: Some(main_path.display().to_string()),
        message: err.to_string(),
    })?;

    let toolchain = resolve_rustup_toolchain(temp.path())?;
    let runner = OsProcessRunner::new();
    let cache_dir = resolve_spike_target_dir();

    let mut build_spec = CommandSpec::new(
        toolchain.cargo_path.to_string_lossy().into_owned(),
        ["build", "--release", "--offline"],
    );
    build_spec.cwd = Some(temp.path().to_path_buf());
    build_spec.timeout_ms = HARNESS_BUILD_TIMEOUT_MS;
    build_spec.env_set.push((
        "CARGO_TARGET_DIR".to_owned(),
        cache_dir.display().to_string(),
    ));
    build_spec
        .env_set
        .push(("CARGO_TERM_COLOR".to_owned(), "never".to_owned()));
    for (k, v) in &toolchain.env_overrides {
        build_spec.env_set.push((k.clone(), v.clone()));
    }

    let build_out = runner
        .run(&build_spec)
        .map_err(|err| SiliconError::CommandFailed {
            program: toolchain.cargo_path.display().to_string(),
            exit_code: None,
            timed_out: false,
            stderr: err.to_string(),
        })?;
    if !build_out.success() {
        return Err(SiliconError::CommandFailed {
            program: toolchain.cargo_path.display().to_string(),
            exit_code: build_out.exit_code,
            timed_out: build_out.timed_out,
            stderr: non_empty_err(&build_out.stderr_lossy(), &build_out.stdout_lossy()),
        });
    }

    let exe_name = if cfg!(windows) {
        "omni-rust-silicon-spike-harness.exe"
    } else {
        "omni-rust-silicon-spike-harness"
    };
    let bin_path = cache_dir.join("release").join(exe_name);
    let mut run_spec = CommandSpec::new(
        bin_path.to_string_lossy().into_owned(),
        Vec::<String>::new(),
    );
    run_spec.timeout_ms = HARNESS_RUN_TIMEOUT_MS;

    let run_out = runner
        .run(&run_spec)
        .map_err(|err| SiliconError::CommandFailed {
            program: bin_path.display().to_string(),
            exit_code: None,
            timed_out: false,
            stderr: err.to_string(),
        })?;
    if !run_out.success() {
        return Err(SiliconError::CommandFailed {
            program: bin_path.display().to_string(),
            exit_code: run_out.exit_code,
            timed_out: run_out.timed_out,
            stderr: non_empty_err(&run_out.stderr_lossy(), &run_out.stdout_lossy()),
        });
    }

    let parsed: HarnessOutput =
        serde_json::from_str(run_out.stdout_lossy().trim()).map_err(|err| {
            SiliconError::ParseOutput {
                kind: "micro-spike harness JSON",
                message: err.to_string(),
            }
        })?;

    let (mca_a, mca_b) = match spec.mca_symbol.as_deref() {
        Some(symbol) if !symbol.trim().is_empty() => {
            let host = HardwareProfile::detect();
            let host_triple = detect_host_triple(&runner, &toolchain)?;
            let src_a = format!("{}\n{}\n", spec.shared_types_src, spec.variant_a_src);
            let src_b = format!("{}\n{}\n", spec.shared_types_src, spec.variant_b_src);
            let ma = analyze_symbol_mca(&McaRequest {
                source: src_a,
                symbol: symbol.to_owned(),
                target_triple: host_triple.clone(),
                mcpu: host.host_mcpu_hint.clone(),
                target_features: None,
                iterations: 100,
            })?;
            let mb = analyze_symbol_mca(&McaRequest {
                source: src_b,
                symbol: symbol.to_owned(),
                target_triple: host_triple,
                mcpu: host.host_mcpu_hint,
                target_features: None,
                iterations: 100,
            })?;
            (Some(ma), Some(mb))
        }
        _ => (None, None),
    };

    let variant_a = build_variant_result(&spec.variant_a_name, parsed.variant_a, mca_a);
    let variant_b = build_variant_result(&spec.variant_b_name, parsed.variant_b, mca_b);

    Ok(assemble_comparison(
        &spec.benchmark_name,
        variant_a,
        variant_b,
    ))
}

fn validate_spec(spec: &MicroSpikeSpec) -> Result<(), SiliconError> {
    if spec.benchmark_name.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "benchmark_name must not be empty".to_owned(),
        });
    }
    if spec.variant_a_name.trim().is_empty() || spec.variant_b_name.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "variant names must not be empty".to_owned(),
        });
    }
    if spec.variant_a_src.trim().is_empty() || spec.variant_b_src.trim().is_empty() {
        return Err(SiliconError::InvalidRequest {
            reason: "variant source snippets must not be empty".to_owned(),
        });
    }
    if spec.sample_iters == 0 {
        return Err(SiliconError::InvalidRequest {
            reason: "sample_iters must be greater than zero".to_owned(),
        });
    }
    Ok(())
}

fn resolve_spike_target_dir() -> PathBuf {
    let raw_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let workspace_root = raw_root.canonicalize().unwrap_or(raw_root);
    if let Some(raw) = std::env::var_os("CARGO_TARGET_DIR") {
        let p = PathBuf::from(raw);
        let abs = if p.is_absolute() {
            p
        } else {
            workspace_root.join(&p)
        };
        return abs.join("silicon-spike-cache");
    }
    workspace_root.join("target").join("silicon-spike-cache")
}

fn toml_escape_path(path: &Path) -> String {
    path.display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn render_harness_main(spec: &MicroSpikeSpec) -> String {
    format!(
        r#"use std::hint::black_box;
use std::time::Instant;

use omni_rust_alloc_gate::{{CountingAllocator, measure_allocs}};

#[global_allocator]
static ALLOC: CountingAllocator = CountingAllocator;

{shared}

#[allow(dead_code)]
mod variant_a {{
    use super::*;
{var_a}
}}

#[allow(dead_code)]
mod variant_b {{
    use super::*;
{var_b}
}}

struct Measured {{
    alloc_count: u64,
    alloc_bytes: u64,
    type_size_bytes: usize,
    p50_ns: u64,
    p95_ns: u64,
    p99_ns: u64,
}}

fn percentile(sorted: &[u64], num: usize, den: usize) -> u64 {{
    if sorted.is_empty() {{
        return 0;
    }}
    let idx = ((sorted.len() - 1) * num) / den;
    sorted[idx]
}}

fn measure_variant(
    warmup_iters: u32,
    sample_iters: u32,
    type_size_bytes: usize,
    f: fn() -> u64,
) -> Measured {{
    let mut guard = 0u64;
    for _ in 0..warmup_iters {{
        guard ^= black_box(f());
    }}
    black_box(guard);

    let (alloc_guard, alloc_stats) = measure_allocs(|| {{
        let mut acc = 0u64;
        for _ in 0..sample_iters {{
            acc ^= black_box(f());
        }}
        acc
    }});
    black_box(alloc_guard);

    let mut samples = Vec::with_capacity(sample_iters as usize);
    let mut time_guard = 0u64;
    for _ in 0..sample_iters {{
        let t0 = Instant::now();
        time_guard ^= black_box(f());
        let elapsed = u64::try_from(t0.elapsed().as_nanos()).unwrap_or(u64::MAX);
        samples.push(elapsed);
    }}
    black_box(time_guard);
    samples.sort_unstable();

    Measured {{
        alloc_count: alloc_stats.alloc_count,
        alloc_bytes: alloc_stats.alloc_bytes,
        type_size_bytes,
        p50_ns: percentile(&samples, 50, 100),
        p95_ns: percentile(&samples, 95, 100),
        p99_ns: percentile(&samples, 99, 100),
    }}
}}

fn main() {{
    let a = measure_variant({warmup}, {samples}, variant_a::TYPE_SIZE_BYTES, variant_a::run_once);
    let b = measure_variant({warmup}, {samples}, variant_b::TYPE_SIZE_BYTES, variant_b::run_once);
    println!(
        "{{{{ \"variant_a\": {{{{ \"alloc_count\": {{}}, \"alloc_bytes\": {{}}, \"type_size_bytes\": {{}}, \"p50_ns\": {{}}, \"p95_ns\": {{}}, \"p99_ns\": {{}} }}}}, \"variant_b\": {{{{ \"alloc_count\": {{}}, \"alloc_bytes\": {{}}, \"type_size_bytes\": {{}}, \"p50_ns\": {{}}, \"p95_ns\": {{}}, \"p99_ns\": {{}} }}}} }}}}",
        a.alloc_count, a.alloc_bytes, a.type_size_bytes, a.p50_ns, a.p95_ns, a.p99_ns,
        b.alloc_count, b.alloc_bytes, b.type_size_bytes, b.p50_ns, b.p95_ns, b.p99_ns,
    );
}}
"#,
        shared = spec.shared_types_src,
        var_a = spec.variant_a_src,
        var_b = spec.variant_b_src,
        warmup = spec.warmup_iters,
        samples = spec.sample_iters,
    )
}

fn build_variant_result(
    name: &str,
    raw: RawVariantOutput,
    mca: Option<McaMetricsV1>,
) -> MicroSpikeVariantResultV1 {
    MicroSpikeVariantResultV1 {
        name: name.to_owned(),
        alloc_count: raw.alloc_count,
        alloc_bytes: raw.alloc_bytes,
        type_size_bytes: raw.type_size_bytes,
        p50_ns: raw.p50_ns,
        p95_ns: raw.p95_ns,
        p99_ns: raw.p99_ns,
        mca,
    }
}

fn assemble_comparison(
    benchmark_name: &str,
    variant_a: MicroSpikeVariantResultV1,
    variant_b: MicroSpikeVariantResultV1,
) -> MicroSpikeComparisonV1 {
    let a_key = (
        variant_a.p50_ns,
        variant_a.p95_ns,
        variant_a.alloc_count,
        variant_a.type_size_bytes,
    );
    let b_key = (
        variant_b.p50_ns,
        variant_b.p95_ns,
        variant_b.alloc_count,
        variant_b.type_size_bytes,
    );

    let (winner, loser) = if b_key < a_key {
        (&variant_b, &variant_a)
    } else {
        (&variant_a, &variant_b)
    };

    let speedup_ratio = if winner.p50_ns == 0 && loser.p50_ns == 0 {
        1.0
    } else if winner.p50_ns == 0 {
        loser.p50_ns as f64
    } else {
        (loser.p50_ns as f64 / winner.p50_ns as f64).max(1.0)
    };

    let zero_alloc_advantage = winner.alloc_count == 0 && loser.alloc_count > 0;
    let mca_note = match (winner.mca.as_ref(), loser.mca.as_ref()) {
        (Some(wm), Some(lm)) => format!(
            "; host llvm-mca rthroughput winner={:.2} vs loser={:.2} (IPC {:.2} vs {:.2})",
            wm.block_rthroughput, lm.block_rthroughput, wm.ipc, lm.ipc
        ),
        _ => String::new(),
    };
    let rationale = format!(
        "{} beat {} with p50={}ns (p95={}ns, p99={}ns) vs p50={}ns (p95={}ns, p99={}ns) ({:.2}x faster); allocs {} ({}B) vs {} ({}B); type_size {}B vs {}B{}{}",
        winner.name,
        loser.name,
        winner.p50_ns,
        winner.p95_ns,
        winner.p99_ns,
        loser.p50_ns,
        loser.p95_ns,
        loser.p99_ns,
        speedup_ratio,
        winner.alloc_count,
        winner.alloc_bytes,
        loser.alloc_count,
        loser.alloc_bytes,
        winner.type_size_bytes,
        loser.type_size_bytes,
        if zero_alloc_advantage {
            " [zero-alloc advantage]"
        } else {
            ""
        },
        mca_note,
    );

    MicroSpikeComparisonV1 {
        benchmark_name: benchmark_name.to_owned(),
        winner: winner.name.clone(),
        speedup_ratio,
        zero_alloc_advantage,
        variant_a,
        variant_b,
        rationale,
    }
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
    fn selects_faster_zero_alloc_variant_and_formats_rationale() {
        let a = MicroSpikeVariantResultV1 {
            name: "alloc_aos_vec".to_owned(),
            alloc_count: 1000,
            alloc_bytes: 64_000,
            type_size_bytes: 64,
            p50_ns: 24_000,
            p95_ns: 30_000,
            p99_ns: 35_000,
            mca: None,
        };
        let b = MicroSpikeVariantResultV1 {
            name: "zero_alloc_soa_static".to_owned(),
            alloc_count: 0,
            alloc_bytes: 0,
            type_size_bytes: 32,
            p50_ns: 3_000,
            p95_ns: 3_500,
            p99_ns: 4_000,
            mca: None,
        };
        let cmp = assemble_comparison("aos_vs_soa", a, b);
        assert_eq!(cmp.winner, "zero_alloc_soa_static");
        assert!(cmp.zero_alloc_advantage);
        assert!((cmp.speedup_ratio - 8.0).abs() < 1e-9);
        assert!(cmp.rationale.contains("8.00x faster"));
        assert!(cmp.rationale.contains("[zero-alloc advantage]"));
    }

    #[test]
    fn validates_empty_spec_fields() {
        let spec = MicroSpikeSpec {
            benchmark_name: "bench".to_owned(),
            shared_types_src: String::new(),
            variant_a_name: "a".to_owned(),
            variant_a_src: "pub const TYPE_SIZE_BYTES: usize = 8; pub fn run_once() -> u64 { 1 }"
                .to_owned(),
            variant_b_name: "b".to_owned(),
            variant_b_src: "pub const TYPE_SIZE_BYTES: usize = 8; pub fn run_once() -> u64 { 2 }"
                .to_owned(),
            warmup_iters: 1,
            sample_iters: 0,
            mca_symbol: None,
        };
        assert!(matches!(
            validate_spec(&spec),
            Err(SiliconError::InvalidRequest { .. })
        ));
    }
}

//! Gate G5 / H5 live integration audit: multi-arch `llvm-mca` + empirical Micro-Spike Arena.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;

use omni_rust_silicon::{MicroSpikeSpec, inspect_multi_arch, run_micro_spike};
use serde::Serialize;

#[derive(Serialize)]
struct G5Evidence<'a> {
    gate: &'static str,
    status: &'static str,
    multi_arch_symbol: &'static str,
    silicon_report: &'a omni_rust_core::schema::SiliconReportV1,
    micro_spike: &'a omni_rust_core::schema::MicroSpikeComparisonV1,
}

#[test]
fn g5_multi_arch_llvm_mca_and_micro_spike_audit() {
    // Part 1: Live cross-architecture llvm-mca modeling (x86_64 skylake + aarch64 apple-m3).
    let simd_source = r#"
#[no_mangle]
pub fn axpy_f32_8(a: f32, x: &[f32; 8], y: &mut [f32; 8]) {
    for i in 0..8 {
        y[i] = a * x[i] + y[i];
    }
}
"#;
    let silicon_report = inspect_multi_arch(
        simd_source,
        "axpy_f32_8",
        &[
            ("x86_64-apple-darwin", "skylake"),
            ("aarch64-apple-darwin", "apple-m3"),
        ],
    )
    .expect("inspect_multi_arch must succeed on skylake and apple-m3");

    assert_eq!(silicon_report.target_reports.len(), 2);
    for report in &silicon_report.target_reports {
        assert!(
            report.instructions > 0,
            "{}/{} expected instructions > 0",
            report.target_triple,
            report.mcpu
        );
        assert!(
            report.total_uops > 0.0,
            "{}/{} expected total_uops > 0.0",
            report.target_triple,
            report.mcpu
        );
        assert!(
            report.block_rthroughput > 0.0,
            "{}/{} expected block_rthroughput > 0.0",
            report.target_triple,
            report.mcpu
        );
        assert!(
            report.ipc > 0.0,
            "{}/{} expected ipc > 0.0",
            report.target_triple,
            report.mcpu
        );
        assert!(
            report.simd_instruction_ratio > 0.0,
            "{}/{} expected simd_instruction_ratio > 0.0, got {} ({:?})",
            report.target_triple,
            report.mcpu,
            report.simd_instruction_ratio,
            report.raw_summary_lines
        );
    }

    // Part 2: Live release Micro-Spike comparing heap-alloc AoS dyn dispatch vs zero-alloc SoA enum dispatch.
    let spike_spec = MicroSpikeSpec {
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
    pub const fn new() -> Self {
        let mut lhs = [0u64; N];
        let mut rhs = [0u64; N];
        let mut ops = [StaticOp::Add; N];
        let mut i = 0;
        while i < N {
            lhs[i] = (i as u64).wrapping_mul(17).wrapping_add(3);
            rhs[i] = (i as u64).wrapping_mul(31).wrapping_add(7);
            ops[i] = if i & 1 == 0 {
                StaticOp::Add
            } else {
                StaticOp::Mul
            };
            i += 1;
        }
        Self { lhs, rhs, ops }
    }
}
"#
        .to_owned(),
        variant_a_name: "alloc_aos_vec".to_owned(),
        variant_a_src: r#"
use std::hint::black_box;

pub const TYPE_SIZE_BYTES: usize = std::mem::size_of::<Box<dyn Op>>() + std::mem::size_of::<AddOp>();

pub fn run_once() -> u64 {
    let mut nodes: Vec<Box<dyn Op>> = Vec::with_capacity(N);
    let mut inputs: Vec<u64> = Vec::with_capacity(N);
    for i in 0..N {
        let x = (i as u64).wrapping_mul(17).wrapping_add(3);
        let k = (i as u64).wrapping_mul(31).wrapping_add(7);
        inputs.push(x);
        if i & 1 == 0 {
            nodes.push(Box::new(AddOp { k, _pad: [i as u64; 3] }));
        } else {
            nodes.push(Box::new(MulOp { k, _pad: [i as u64; 3] }));
        }
    }
    let nodes = black_box(nodes);
    let inputs = black_box(inputs);
    let mut acc = 0u64;
    for (node, &x) in nodes.iter().zip(inputs.iter()) {
        acc = acc.wrapping_add(node.eval(x));
    }
    acc
}
"#
        .to_owned(),
        variant_b_name: "zero_alloc_soa_static".to_owned(),
        variant_b_src: r#"
use std::hint::black_box;

pub const TYPE_SIZE_BYTES: usize = std::mem::size_of::<u64>() + std::mem::size_of::<StaticOp>();

static BATCH: SoaBatch = SoaBatch::new();

pub fn run_once() -> u64 {
    let batch = black_box(&BATCH);
    let mut acc = 0u64;
    for i in 0..N {
        let x = batch.lhs[i];
        let k = batch.rhs[i];
        let val = match batch.ops[i] {
            StaticOp::Add => x.wrapping_add(k),
            StaticOp::Mul => x.wrapping_mul(k | 1),
        };
        acc = acc.wrapping_add(val);
    }
    acc
}
"#
        .to_owned(),
        warmup_iters: 32,
        sample_iters: 256,
        mca_symbol: None,
    };

    let comparison = run_micro_spike(&spike_spec).expect("run_micro_spike must succeed");

    assert_eq!(
        comparison.variant_b.alloc_count, 0,
        "variant_b must perform zero heap allocations"
    );
    assert!(
        comparison.variant_a.alloc_count > 0,
        "variant_a must perform heap allocations"
    );
    assert!(
        comparison.zero_alloc_advantage,
        "comparison must record zero_alloc_advantage == true"
    );
    assert!(
        comparison.variant_b.p50_ns < comparison.variant_a.p50_ns,
        "expected variant_b p50 ({}ns) < variant_a p50 ({}ns)",
        comparison.variant_b.p50_ns,
        comparison.variant_a.p50_ns
    );
    assert!(
        comparison.speedup_ratio > 1.0,
        "expected speedup_ratio > 1.0, got {}",
        comparison.speedup_ratio
    );
    assert_eq!(comparison.winner, "zero_alloc_soa_static");

    let evidence = G5Evidence {
        gate: "G5",
        status: "PASS",
        multi_arch_symbol: "axpy_f32_8",
        silicon_report: &silicon_report,
        micro_spike: &comparison,
    };
    let evidence_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("audit")
        .join("evidence")
        .join("g5_silicon_mca_spike.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).expect("create evidence directory");
    }
    let mut json = serde_json::to_string_pretty(&evidence).expect("serialize G5 evidence JSON");
    json.push('\n');
    fs::write(&evidence_path, json).expect("write g5_silicon_mca_spike.json");
}

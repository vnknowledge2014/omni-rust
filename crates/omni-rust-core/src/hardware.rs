//! Host hardware detection and cross-architecture target CPU catalog.

use serde::Serialize;

use crate::schema::{HardwareProfileV1, SimdTier};

/// Static profile describing a target CPU for cross-architecture analysis (`llvm-mca`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TargetCpuProfile {
    /// Stable catalog identifier (e.g., `"x86_64-skylake"`).
    pub id: &'static str,
    /// LLVM target triple.
    pub target_triple: &'static str,
    /// LLVM `-mcpu` selector.
    pub mcpu: &'static str,
    /// Expected SIMD capability tier.
    pub simd_tier: SimdTier,
    /// L1 cache-line size in bytes.
    pub cache_line_bytes: usize,
    /// Short description of the microarchitecture.
    pub description: &'static str,
}

/// Built-in cross-architecture target CPU catalog for silicon micro-modeling.
pub const TARGET_CPU_CATALOG: &[TargetCpuProfile] = &[
    TargetCpuProfile {
        id: "x86_64-skylake",
        target_triple: "x86_64-apple-darwin",
        mcpu: "skylake",
        simd_tier: SimdTier::Avx2,
        cache_line_bytes: 64,
        description: "Intel Skylake / Coffee Lake x86-64 with AVX2 + FMA.",
    },
    TargetCpuProfile {
        id: "x86_64-znver4",
        target_triple: "x86_64-unknown-linux-gnu",
        mcpu: "znver4",
        simd_tier: SimdTier::Avx512Vnni,
        cache_line_bytes: 64,
        description: "AMD Zen 4 x86-64 with AVX-512 and VNNI.",
    },
    TargetCpuProfile {
        id: "aarch64-apple-m3",
        target_triple: "aarch64-apple-darwin",
        mcpu: "apple-m3",
        simd_tier: SimdTier::NeonDotProd,
        cache_line_bytes: 128,
        description: "Apple Silicon M3 AArch64 with NEON dot-product and 128B cache lines.",
    },
    TargetCpuProfile {
        id: "aarch64-neoverse-v2",
        target_triple: "aarch64-unknown-linux-gnu",
        mcpu: "neoverse-v2",
        simd_tier: SimdTier::NeonDotProd,
        cache_line_bytes: 64,
        description: "ARM Neoverse V2 server core with NEON dot-product / SVE2.",
    },
    TargetCpuProfile {
        id: "riscv64-rvv",
        target_triple: "riscv64gc-unknown-linux-gnu",
        mcpu: "generic-rv64",
        simd_tier: SimdTier::Scalar,
        cache_line_bytes: 64,
        description: "RISC-V 64-bit GC baseline profile (RVV vector target placeholder).",
    },
    TargetCpuProfile {
        id: "wasm32-simd128",
        target_triple: "wasm32-unknown-unknown",
        mcpu: "generic",
        simd_tier: SimdTier::Scalar,
        cache_line_bytes: 64,
        description: "WebAssembly 32-bit portable target (128-bit SIMD optional).",
    },
];

/// Entry point for deterministic host hardware capability detection.
#[derive(Debug, Clone, Copy, Default)]
pub struct HardwareProfile;

impl HardwareProfile {
    /// Detects the host CPU SIMD tier, core count, cache-line hint, OS, and architecture.
    #[must_use]
    pub fn detect() -> HardwareProfileV1 {
        let host_arch = std::env::consts::ARCH.to_owned();
        let host_os = std::env::consts::OS.to_owned();
        let logical_cores = std::thread::available_parallelism()
            .map(std::num::NonZeroUsize::get)
            .unwrap_or(1);
        let simd_tier = detect_simd_tier();
        let cache_line_bytes = detect_cache_line_bytes(&host_arch, &host_os);
        let host_mcpu_hint = suggest_mcpu_hint(&host_arch, &host_os, simd_tier).to_owned();

        HardwareProfileV1 {
            simd_tier,
            logical_cores,
            cache_line_bytes,
            host_arch,
            host_os,
            host_mcpu_hint,
        }
    }

    /// Returns the built-in target CPU profile catalog.
    #[must_use]
    pub fn catalog() -> &'static [TargetCpuProfile] {
        TARGET_CPU_CATALOG
    }

    /// Looks up a target CPU profile by its catalog `id`.
    #[must_use]
    pub fn find_target_profile(id: &str) -> Option<&'static TargetCpuProfile> {
        TARGET_CPU_CATALOG.iter().find(|entry| entry.id == id)
    }
}

fn detect_simd_tier() -> SimdTier {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            return SimdTier::Avx2;
        }
        SimdTier::Scalar
    }
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("dotprod") {
            return SimdTier::NeonDotProd;
        }
        if std::arch::is_aarch64_feature_detected!("neon") {
            return SimdTier::Neon;
        }
        SimdTier::Scalar
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        SimdTier::Scalar
    }
}

fn detect_cache_line_bytes(arch: &str, os: &str) -> usize {
    if arch == "aarch64" && os == "macos" {
        128
    } else {
        64
    }
}

fn suggest_mcpu_hint(arch: &str, os: &str, simd_tier: SimdTier) -> &'static str {
    match (arch, os, simd_tier) {
        ("x86_64", _, SimdTier::Avx512Vnni) => "znver4",
        ("x86_64", _, SimdTier::Avx2) => "skylake",
        ("x86_64", _, _) => "x86-64",
        ("aarch64", "macos", _) => "apple-m3",
        ("aarch64", _, SimdTier::NeonDotProd) => "neoverse-v2",
        ("aarch64", _, _) => "generic",
        _ => "generic",
    }
}

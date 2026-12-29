//! Canonical v1 wire and artifact schemas for Omni-Rust.
//!
//! All types in this module are pure data structures with deterministic
//! `serde` serialization and zero I/O dependencies.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current canonical schema version emitted in versioned reports and ADRs.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Error returned when parsing a [`RustVersion`] string fails.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("invalid Rust version '{input}': {reason}")]
pub struct ParseRustVersionError {
    /// Raw input string that failed to parse.
    pub input: String,
    /// Human-readable reason for rejection.
    pub reason: &'static str,
}

/// Semantic Rust compiler version (`major.minor.patch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RustVersion {
    /// Major version component (typically `1`).
    pub major: u32,
    /// Minor version component (e.g., `88`).
    pub minor: u32,
    /// Patch version component (e.g., `0`).
    pub patch: u32,
}

impl RustVersion {
    /// Constructs a new [`RustVersion`].
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for RustVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl FromStr for RustVersion {
    type Err = ParseRustVersionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        let without_v = trimmed.strip_prefix('v').unwrap_or(trimmed);
        // Strip optional prerelease (`-nightly`, `-beta.1`) or build metadata (`+...`).
        let core = without_v.split(['-', '+']).next().unwrap_or(without_v);
        if core.is_empty() {
            return Err(ParseRustVersionError {
                input: s.to_owned(),
                reason: "empty version string",
            });
        }
        let mut parts = core.split('.');
        let parse_part = |raw: &str| {
            if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                return Err(ParseRustVersionError {
                    input: s.to_owned(),
                    reason: "version components must be ASCII unsigned integers",
                });
            }
            raw.parse::<u32>().map_err(|_| ParseRustVersionError {
                input: s.to_owned(),
                reason: "version component overflows u32",
            })
        };

        let major = parts
            .next()
            .ok_or_else(|| ParseRustVersionError {
                input: s.to_owned(),
                reason: "missing major version",
            })
            .and_then(parse_part)?;
        let minor = parts
            .next()
            .ok_or_else(|| ParseRustVersionError {
                input: s.to_owned(),
                reason: "missing minor version",
            })
            .and_then(parse_part)?;
        let patch = match parts.next() {
            Some(p) => parse_part(p)?,
            None => 0,
        };
        if parts.next().is_some() {
            return Err(ParseRustVersionError {
                input: s.to_owned(),
                reason: "expected major.minor or major.minor.patch",
            });
        }
        Ok(Self::new(major, minor, patch))
    }
}

/// Error returned when parsing a Rust [`Edition`] string fails.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("invalid Rust edition '{0}': expected 2015, 2018, 2021, or 2024")]
pub struct ParseEditionError(pub String);

/// Rust language edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Edition {
    /// Rust 2015 edition.
    #[serde(rename = "2015")]
    E2015,
    /// Rust 2018 edition.
    #[serde(rename = "2018")]
    E2018,
    /// Rust 2021 edition.
    #[serde(rename = "2021")]
    E2021,
    /// Rust 2024 edition.
    #[serde(rename = "2024")]
    E2024,
}

impl Edition {
    /// Returns the canonical numeric string representation (`"2015"`, `"2018"`, `"2021"`, `"2024"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::E2015 => "2015",
            Self::E2018 => "2018",
            Self::E2021 => "2021",
            Self::E2024 => "2024",
        }
    }

    /// Returns the minimum `rustc` version that stabilized this edition.
    #[must_use]
    pub const fn min_rustc(self) -> RustVersion {
        match self {
            Self::E2015 => RustVersion::new(1, 0, 0),
            Self::E2018 => RustVersion::new(1, 31, 0),
            Self::E2021 => RustVersion::new(1, 56, 0),
            Self::E2024 => RustVersion::new(1, 85, 0),
        }
    }
}

impl fmt::Display for Edition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Edition {
    type Err = ParseEditionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "2015" => Ok(Self::E2015),
            "2018" => Ok(Self::E2018),
            "2021" => Ok(Self::E2021),
            "2024" => Ok(Self::E2024),
            other => Err(ParseEditionError(other.to_owned())),
        }
    }
}

/// Source span attached to a compiler diagnostic or borrow loan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticSpanV1 {
    /// Source file path reported by the compiler.
    pub file: String,
    /// 1-based starting line number.
    pub line_start: usize,
    /// 1-based ending line number.
    pub line_end: usize,
    /// 1-based starting column number.
    pub col_start: usize,
    /// 1-based ending column number.
    pub col_end: usize,
    /// Optional inline diagnostic label for this span.
    pub label: Option<String>,
    /// Whether this span is the primary diagnostic location.
    pub is_primary: bool,
    /// Optional source line text corresponding to the span.
    pub text: Option<String>,
}

/// Normalized compiler diagnostic parsed from `rustc --error-format=json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompilerDiagnosticV1 {
    /// Optional compiler error code (e.g., `Some("E0502")`).
    pub code: Option<String>,
    /// Severity level (`"error"`, `"warning"`, `"note"`, `"help"`, etc.).
    pub level: String,
    /// Primary diagnostic message text.
    pub message: String,
    /// Spans associated with this diagnostic.
    pub spans: Vec<DiagnosticSpanV1>,
    /// Optional pre-rendered diagnostic output from `rustc`.
    pub rendered: Option<String>,
}

/// Classification of an ownership or borrow event in a loan graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoanKind {
    /// Immutable / shared borrow (`&T`).
    SharedBorrow,
    /// Mutable / exclusive borrow (`&mut T`).
    MutBorrow,
    /// Ownership move out of a binding.
    Move,
    /// Borrowed value escapes its allowed lifetime scope.
    LifetimeEscape,
    /// Value dropped while still borrowed or otherwise conflicted.
    DropConflict,
}

/// Individual borrow, move, or drop event within a [`BorrowLoanGraphV1`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoanEntryV1 {
    /// Name of the binding involved in the loan event.
    pub binding: String,
    /// Kind of borrow/move/drop operation.
    pub kind: LoanKind,
    /// Optional source span for this event.
    pub span: Option<DiagnosticSpanV1>,
    /// Human-readable explanation of the event role.
    pub note: String,
}

/// Structured loan-conflict graph extracted from a borrow-checker diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BorrowLoanGraphV1 {
    /// Rust compiler error code (e.g., `"E0502"`).
    pub error_code: String,
    /// Primary binding implicated in the conflict, when identifiable.
    pub primary_binding: Option<String>,
    /// Diagnostic headline message.
    pub message: String,
    /// Ordered loan, move, and lifetime events contributing to the conflict.
    pub loans: Vec<LoanEntryV1>,
    /// Span where the conflicting use or borrow occurs.
    pub conflict_span: Option<DiagnosticSpanV1>,
    /// Span where the referenced value is dropped, if applicable.
    pub drop_span: Option<DiagnosticSpanV1>,
    /// Concise summary of the borrow conflict.
    pub summary: String,
}

/// Structural strategy for repairing a borrow-checker error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RepairStrategy {
    /// Reorder statements or add an inner block so the loan ends earlier.
    ScopeNarrowing,
    /// Borrow disjoint struct fields or split slices instead of borrowing `&mut self`.
    SplitFieldBorrow,
    /// Return an owned value or use `mem::take` / `mem::replace` / `Option::take`.
    ReturnOwnedOrTake,
    /// Replace self-referential or cyclic borrows with arena/index handles.
    ArenaOrIndexHandle,
    /// Use `std::borrow::Cow` to borrow read-only paths and allocate only on mutation.
    CowBorrow,
    /// Last-resort `.clone()` fallback carrying an explicit idiom penalty.
    CloneFallback,
}

/// Ranked repair candidate proposed for a [`BorrowLoanGraphV1`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BorrowRepairCandidateV1 {
    /// Repair strategy category.
    pub strategy: RepairStrategy,
    /// 1-based rank among candidates (lower is preferred).
    pub rank: u8,
    /// Relative idiomatic cost score (lower is better; `CloneFallback` is penalized).
    pub idiom_cost: u8,
    /// `true` when this candidate incurs a non-idiomatic fallback penalty (e.g., `.clone()`).
    pub idiom_penalty: bool,
    /// Short human-readable title for the repair.
    pub title: String,
    /// Explanation of why this repair resolves the loan conflict.
    pub rationale: String,
    /// Optional synthesized patched source snippet.
    pub patched_source: Option<String>,
    /// Verification result after speculative compilation, if run.
    pub compiles_verified: Option<bool>,
}

/// Result of querying a typed hole or cursor position via LSP (`rust-analyzer`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedHoleResultV1 {
    /// File path queried.
    pub file: String,
    /// 1-based line number queried.
    pub line: usize,
    /// 1-based column number queried.
    pub col: usize,
    /// Expected type inferred at the cursor or hole, if available.
    pub expected_type: Option<String>,
    /// Markdown hover payload returned by LSP, if available.
    pub hover_markdown: Option<String>,
    /// Candidate completion labels at the queried location.
    pub completions: Vec<String>,
    /// Active architectural ring label, if classified.
    pub active_ring: Option<String>,
}

/// Single candidate outcome from speculative parallel compilation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeculativeCandidateV1 {
    /// Unique identifier for this candidate patch.
    pub id: String,
    /// Human-readable description of the candidate.
    pub description: String,
    /// Full patched source tested.
    pub patch_source: String,
    /// Number of compiler errors observed.
    pub error_count: usize,
    /// Number of compiler warnings observed.
    pub warning_count: usize,
    /// Wall-clock compilation time in milliseconds.
    pub compile_ms: u64,
    /// Compiler diagnostics emitted for this candidate.
    pub diagnostics: Vec<CompilerDiagnosticV1>,
    /// Whether the patch carries a `.clone()` idiom penalty.
    pub clone_penalty: bool,
    /// `true` if compilation succeeded with zero errors.
    pub passed: bool,
}

/// Aggregated report comparing speculative repair candidates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeculativePatchReportV1 {
    /// Identifier of the winning candidate, if any passed.
    pub winner_id: Option<String>,
    /// All evaluated candidates in deterministic order.
    pub candidates: Vec<SpeculativeCandidateV1>,
}

/// Compact summary of a single function extracted from textual or JSON MIR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirFunctionSummaryV1 {
    /// Fully qualified or local function name.
    pub name: String,
    /// Count of basic blocks (`bbN`).
    pub basic_blocks: usize,
    /// Count of control-flow branches (`switchInt` / `goto`).
    pub branches: usize,
    /// Count of `StorageLive` statements.
    pub storage_live_count: usize,
    /// Count of `StorageDead` statements.
    pub storage_dead_count: usize,
    /// Count of `drop(...)` terminator edges.
    pub drop_edges: usize,
    /// Callee symbols invoked by this function.
    pub calls: Vec<String>,
    /// Heap allocation call sites detected in MIR.
    pub alloc_sites: Vec<String>,
    /// Whether `unsafe` operations or blocks were observed.
    pub has_unsafe: bool,
}

/// Layout metrics for a single struct or enum field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldLayoutV1 {
    /// Field name.
    pub name: String,
    /// Declared Rust type name.
    pub type_name: String,
    /// Byte offset from the start of the enclosing type.
    pub offset_bytes: usize,
    /// Field size in bytes.
    pub size_bytes: usize,
    /// Field alignment requirement in bytes.
    pub align_bytes: usize,
}

/// Aggregate memory layout report for a Rust type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeLayoutReportV1 {
    /// Name of the inspected type.
    pub type_name: String,
    /// Total size of the type in bytes including trailing padding.
    pub total_size_bytes: usize,
    /// Alignment requirement in bytes.
    pub align_bytes: usize,
    /// Total internal and trailing padding bytes.
    pub padding_bytes: usize,
    /// Ordered field layouts.
    pub fields: Vec<FieldLayoutV1>,
    /// Measurement method used (e.g., `"rustc_print_type_sizes"` or `"estimated"`).
    pub method: String,
}

/// Axis 1: whether future extensions add operations or types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExtensionAxis {
    /// Closed set of variants with many operations (favors enums + match).
    FixedVariantsManyOps,
    /// Open set of types with a fixed operation contract (favors traits).
    OpenTypesFixedOps,
}

/// Axis 2: shape of object ownership relationships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OwnershipGraph {
    /// Acyclic single-owner tree or directed acyclic graph.
    TreeOrDag,
    /// Cycles or pervasive shared cross-links (favors arenas/indices).
    CyclicOrSharedGraph,
}

/// Axis 3: execution temperature and allocation sensitivity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hotness {
    /// Infrequent setup, control-plane, or CLI path.
    ColdPath,
    /// Throughput-, latency-, or cache-sensitive inner loop.
    HotPath,
}

/// Axis 4: concurrent data sharing pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SharingPattern {
    /// Pure ownership transformation with no shared mutable state.
    PureTransform,
    /// Infrequent updates with many concurrent readers.
    ReadMostly,
    /// Multiple concurrent writers mutating shared state.
    MultiWriter,
}

/// Axis 5: trust level of incoming data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrustBoundary {
    /// Untrusted external bytes/network/user input requiring boundary validation.
    UntrustedExternal,
    /// Already-validated internal domain types.
    ValidatedInternal,
}

/// Axis 6: dominant runtime bottleneck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExecutionMode {
    /// Compute-bound workload sensitive to IPC, SIMD, and cache layout.
    CpuBound,
    /// I/O-bound workload dominated by waits and concurrency.
    IoBound,
    /// Deterministic bounded-latency real-time workload.
    HardRealTime,
}

/// Axis 7: protocol/state lifecycle complexity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LifecycleComplexity {
    /// Static transition ordering representable in types.
    CompileTimeOrder,
    /// Dynamic runtime events driven by external protocol messages.
    RuntimeProtocolEvents,
}

/// Axis 8: source of repetitive boilerplate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RepetitionCost {
    /// Shared behavioral contract abstractable via traits/generics.
    BehaviorAbstraction,
    /// Repetitive syntax, codecs, or schema plumbing suited for macros/codegen.
    SyntaxOrSchemaBoilerplate,
}

/// 8-axis typed architectural constraint vector driving paradigm routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConstraintVector8 {
    /// Axis 1: variant vs operation extensibility.
    pub extension_axis: ExtensionAxis,
    /// Axis 2: acyclic vs cyclic ownership graph.
    pub ownership_graph: OwnershipGraph,
    /// Axis 3: cold vs hot execution path.
    pub hotness: Hotness,
    /// Axis 4: sharing and writer concurrency pattern.
    pub sharing_pattern: SharingPattern,
    /// Axis 5: external untrusted vs validated internal input.
    pub trust_boundary: TrustBoundary,
    /// Axis 6: CPU, I/O, or hard real-time execution mode.
    pub execution_mode: ExecutionMode,
    /// Axis 7: compile-time vs runtime lifecycle ordering.
    pub lifecycle: LifecycleComplexity,
    /// Axis 8: behavioral vs syntactic repetition.
    pub repetition: RepetitionCost,
}

/// Rust architectural paradigm recommended by the ADR router.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Paradigm {
    /// Closed enums with exhaustive pattern matching.
    AlgebraicDataTypes,
    /// Trait-based static or dynamic polymorphism.
    TraitPolymorphism,
    /// Acyclic single-owner tree/DAG ownership.
    OwnedTree,
    /// Arena storage addressed by typed integer indices.
    ArenaIndexGraph,
    /// Data-oriented flat contiguous layouts (SoA / packed buffers).
    DataOrientedDod,
    /// Zero-copy slices and `Cow` borrowing on hot paths.
    ZeroCopyBorrowing,
    /// Pure immutable transformation pipelines.
    PureFunctionalTransform,
    /// Read-mostly sharing (`Arc`, snapshots, minimal lock scope).
    ReadMostlySharing,
    /// Single-writer actor/channel message passing for multi-writer state.
    ActorMessagePassing,
    /// Compile-time typestate transitions via zero-sized marker types.
    TypestateProtocol,
    /// Parse-don't-validate newtypes at trust boundaries.
    ParseDontValidate,
    /// Non-blocking async I/O event loop.
    AsyncEventLoop,
    /// Bounded-latency deterministic execution without hot-path allocations.
    DeterminismRealTime,
    /// Declarative or derive macros for syntactic boilerplate.
    DeclarativeMacros,
    /// Hexagonal ports-and-adapters ring isolation.
    HexagonalPortsAdapters,
}

/// Data-structure and algorithm recommendation entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DsaRecommendation {
    /// Problem or access pattern being addressed.
    pub problem: String,
    /// Data structure or pattern to avoid.
    pub avoid: String,
    /// Preferred Rust data structure or algorithm.
    pub prefer: String,
    /// Architectural and performance rationale.
    pub rationale: String,
}

/// Composed synergy chain combining compatible paradigms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynergyChain {
    /// Stable identifier for the synergy chain.
    pub id: u8,
    /// Human-readable chain name.
    pub name: String,
    /// Ordered stages in the chain.
    pub stages: Vec<String>,
    /// Explanation of why these stages reinforce one another.
    pub why_it_synergizes: String,
}

/// Detected anti-synergy between incompatible architectural choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntiSynergyViolation {
    /// Stable identifier for the anti-synergy rule.
    pub id: u8,
    /// Conflicting pair description.
    pub pair: String,
    /// Failure mode or performance/safety danger.
    pub danger: String,
    /// Recommended remediation.
    pub fix: String,
}

/// Candidate evaluation row in an ADR falsification matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FalsificationEntry {
    /// Candidate architecture name.
    pub candidate_name: String,
    /// Borrow-checker stress score (lower or higher per rubric; 0..=100).
    pub borrow_stress_score: u8,
    /// Cache/allocation discipline score (0..=100).
    pub cache_alloc_score: u8,
    /// Security and trust-boundary score (0..=100).
    pub security_score: u8,
    /// Testability and verification score (0..=100).
    pub verification_score: u8,
    /// Whether this candidate was falsified and rejected.
    pub rejected: bool,
    /// Optional reason why this candidate was rejected.
    pub rejection_reason: Option<String>,
}

/// Full architectural decision record produced by the paradigm router.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrDecisionV1 {
    /// Schema version string (typically [`SCHEMA_VERSION`]).
    pub schema_version: String,
    /// Input 8-axis constraint vector.
    pub constraints: ConstraintVector8,
    /// Target minimum supported Rust version.
    pub msrv: RustVersion,
    /// Target Rust edition.
    pub edition: Edition,
    /// Primary recommended paradigms.
    pub primary_paradigms: Vec<Paradigm>,
    /// Complementary secondary paradigms.
    pub secondary_paradigms: Vec<Paradigm>,
    /// Data-structure and algorithm recommendations.
    pub dsa_recommendations: Vec<DsaRecommendation>,
    /// Applicable synergy chains.
    pub synergy_chains: Vec<SynergyChain>,
    /// Anti-synergy warnings triggered by the constraint set.
    pub anti_synergy_warnings: Vec<AntiSynergyViolation>,
    /// Comparative falsification matrix over candidate designs.
    pub falsification_matrix: Vec<FalsificationEntry>,
    /// Workspace ring-placement guidance lines.
    pub workspace_ring_guidance: Vec<String>,
    /// Minimum recommended verification tier.
    pub recommended_verifier_tier: VerificationTier,
}

/// Severity level for architectural lint findings (`OR001`–`OR010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LintSeverity {
    /// Hard architectural violation.
    Error,
    /// Likely architectural defect or smell.
    Warn,
    /// Advisory observation.
    Info,
}

/// Single design-as-lint finding emitted by `omni-rust-architect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchLintFindingV1 {
    /// Stable rule identifier (e.g., `"OR001"`).
    pub rule_id: String,
    /// Finding severity.
    pub severity: LintSeverity,
    /// Source file path.
    pub file: String,
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub col: usize,
    /// Human-readable violation message.
    pub message: String,
    /// Concrete remediation guidance.
    pub remediation: String,
    /// Whether this finding was explicitly suppressed via an annotation.
    pub suppressed: bool,
}

/// Instruction-level throughput and mix metrics parsed from `llvm-mca -json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McaMetricsV1 {
    /// Target triple (e.g., `"x86_64-apple-darwin"`).
    pub target_triple: String,
    /// Microarchitecture CPU name (e.g., `"skylake"`, `"apple-m3"`).
    pub mcpu: String,
    /// Analyzed function or block symbol name.
    pub symbol: String,
    /// Instruction count in the analyzed region.
    pub instructions: usize,
    /// Total micro-operations dispatched.
    pub total_uops: f64,
    /// Reciprocal block throughput (cycles per iteration).
    pub block_rthroughput: f64,
    /// Instructions per cycle (IPC).
    pub ipc: f64,
    /// Fraction of instructions classified as SIMD/vector (`0.0..=1.0`).
    pub simd_instruction_ratio: f64,
    /// Fraction of instructions classified as branches (`0.0..=1.0`).
    pub branch_instruction_ratio: f64,
    /// Concise raw summary lines retained for auditability.
    pub raw_summary_lines: Vec<String>,
}

/// Detected SIMD capability tier for the host or target CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SimdTier {
    /// Scalar baseline with no detected SIMD extension.
    Scalar,
    /// AArch64 NEON baseline SIMD.
    Neon,
    /// AArch64 NEON with dot-product extensions.
    NeonDotProd,
    /// x86-64 AVX2 256-bit SIMD.
    Avx2,
    /// x86-64 AVX-512 with VNNI extensions.
    Avx512Vnni,
}

/// Host hardware capabilities detected deterministically at runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareProfileV1 {
    /// Highest SIMD tier detected on the host.
    pub simd_tier: SimdTier,
    /// Number of logical CPU cores available.
    pub logical_cores: usize,
    /// L1 cache-line size in bytes (typically `64` on x86-64, `128` on Apple Silicon).
    pub cache_line_bytes: usize,
    /// Rust `std::env::consts::ARCH` value.
    pub host_arch: String,
    /// Rust `std::env::consts::OS` value.
    pub host_os: String,
    /// Suggested `-mcpu` flag for `llvm-mca` / LLVM codegen.
    pub host_mcpu_hint: String,
}

/// Combined host hardware profile and cross-target `llvm-mca` reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiliconReportV1 {
    /// Host machine hardware profile.
    pub host: HardwareProfileV1,
    /// Per-target `llvm-mca` metrics.
    pub target_reports: Vec<McaMetricsV1>,
}

/// Measured allocation, size, latency, and optional MCA metrics for one spike variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicroSpikeVariantResultV1 {
    /// Variant name (e.g., `"zero_copy_slice"`).
    pub name: String,
    /// Heap allocation count measured during the benchmark window.
    pub alloc_count: u64,
    /// Total heap bytes allocated during the benchmark window.
    pub alloc_bytes: u64,
    /// `size_of` of the primary data representation in bytes.
    pub type_size_bytes: usize,
    /// 50th percentile latency in nanoseconds.
    pub p50_ns: u64,
    /// 95th percentile latency in nanoseconds.
    pub p95_ns: u64,
    /// 99th percentile latency in nanoseconds.
    pub p99_ns: u64,
    /// Optional `llvm-mca` microarchitectural metrics for this variant.
    pub mca: Option<McaMetricsV1>,
}

/// Side-by-side empirical comparison of two micro-spike variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicroSpikeComparisonV1 {
    /// Name of the benchmark comparison.
    pub benchmark_name: String,
    /// Name of the winning variant.
    pub winner: String,
    /// Speedup ratio of the winner relative to the loser (`>= 1.0` when valid).
    pub speedup_ratio: f64,
    /// `true` when the winner performed zero heap allocations while the other allocated.
    pub zero_alloc_advantage: bool,
    /// Results for variant A.
    pub variant_a: MicroSpikeVariantResultV1,
    /// Results for variant B.
    pub variant_b: MicroSpikeVariantResultV1,
    /// Concise empirical rationale for picking the winner.
    pub rationale: String,
}

/// Progressive verification ladder tier (`L0` fast static to `L3` formal/exhaustive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VerificationTier {
    /// Tier 0: formatting, lints, typecheck, and architectural rules.
    L0,
    /// Tier 1: unit, integration, and property-based tests.
    L1,
    /// Tier 2: deterministic simulation, allocation gates, and silicon micro-spikes.
    L2,
    /// Tier 3: Miri, Kani, mutation testing, and differential parity oracles.
    L3,
}

/// Availability status of an external compiler or verification tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCapabilityStatus {
    /// Tool is installed and runnable.
    Available {
        /// Resolved executable path.
        path: String,
        /// Parsed version string, if reported.
        version: Option<String>,
    },
    /// Tool is absent from the system.
    Missing {
        /// Suggested installation command or guidance.
        install_hint: String,
    },
    /// Tool requires a nightly toolchain not currently available.
    RequiresNightly {
        /// Explanation of why nightly is required.
        reason: String,
    },
    /// Tool is unsupported on the current platform or target.
    Unsupported {
        /// Explanation of why the tool is unsupported.
        reason: String,
    },
}

/// Execution outcome of an individual verification check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TierCheckStatus {
    /// Check executed and met its pass criterion.
    Passed,
    /// Check executed and failed.
    Failed,
    /// Check could not execute because an optional external tool is missing.
    SkippedToolMissing,
}

/// Outcome record for a single verification check within a ladder tier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierCheckResultV1 {
    /// Verification tier owning this check.
    pub tier: VerificationTier,
    /// Stable check identifier/name.
    pub check_name: String,
    /// Pass/fail/skipped status.
    pub status: TierCheckStatus,
    /// Concise summary of the result.
    pub summary: String,
    /// Elapsed runtime in milliseconds.
    pub duration_ms: u64,
    /// Structured evidence payload for audit logs and receipts.
    pub details: serde_json::Value,
}

/// Cryptographic proof block embedded in a [`VerificationReceiptV1`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptProofV1 {
    /// Proof type identifier (e.g., `"DataIntegrityProof"`).
    #[serde(rename = "type")]
    pub proof_type: String,
    /// Cryptosuite identifier (e.g., `"ed25519-blake3-jcs-2026"`).
    pub cryptosuite: String,
    /// Proof purpose (e.g., `"assertionMethod"`).
    #[serde(rename = "proofPurpose")]
    pub proof_purpose: String,
    /// Verification method URI or key fingerprint.
    #[serde(rename = "verificationMethod")]
    pub verification_method: String,
    /// Lowercase hex-encoded BLAKE3 digest of the canonical payload.
    #[serde(rename = "blake3Digest")]
    pub blake3_digest: String,
    /// Lowercase hex-encoded Ed25519 signature over the canonical digest bytes.
    #[serde(rename = "proofValue")]
    pub proof_value: String,
}

/// W3C Verifiable Credential v2.0-shaped signed verification receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReceiptV1 {
    /// JSON-LD context URIs.
    #[serde(rename = "@context")]
    pub context: Vec<String>,
    /// Credential type array.
    #[serde(rename = "type")]
    pub vc_type: Vec<String>,
    /// Unique credential identifier (e.g., `"urn:uuid:..."` or `"urn:omni-rust:receipt:..."`).
    pub id: String,
    /// Issuer DID or identifier.
    pub issuer: String,
    /// RFC 3339 issuance timestamp.
    #[serde(rename = "issuanceDate")]
    pub issuance_date: String,
    /// Structured verification claims signed by `proof`.
    #[serde(rename = "credentialSubject")]
    pub credential_subject: serde_json::Value,
    /// Cryptographic integrity proof.
    pub proof: ReceiptProofV1,
}

/// Draft upstream Rust bug/issue report prepared strictly for human review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpstreamDraftV1 {
    /// Unique draft identifier.
    pub id: String,
    /// Report kind (e.g., `"ice"`, `"diagnostics"`, `"miscompile"`).
    pub kind: String,
    /// Proposed issue title.
    pub title: String,
    /// Concise summary of the reproduction and findings.
    pub summary: String,
    /// Automated submission policy flag — MUST always be `false`.
    pub auto_submit_allowed: bool,
    /// Reference to the upstream project AI/automation disclosure policy.
    pub ai_policy_reference: String,
    /// Whether explicit human sign-off is required before submission.
    pub human_signoff_required: bool,
    /// Optional regressed commit SHA from bisection.
    pub bisect_commit: Option<String>,
    /// Optional `rustc` version string reproducing the bug.
    pub rustc_version: Option<String>,
    /// Line count of the original failing file.
    pub original_lines: usize,
    /// Line count after delta reduction.
    pub reduced_lines: usize,
    /// Path to the reduced MCVE file.
    pub mcve_path: String,
    /// Path to the generated markdown report.
    pub report_path: String,
    /// RFC 3339 creation timestamp.
    pub created_at: String,
}

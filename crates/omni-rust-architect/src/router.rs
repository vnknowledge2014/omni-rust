//! Deterministic 8-axis architectural paradigm, DSA, synergy, and falsification router.

use omni_rust_core::schema::{
    AdrDecisionV1, AntiSynergyViolation, ConstraintVector8, DsaRecommendation, Edition,
    ExecutionMode, ExtensionAxis, FalsificationEntry, Hotness, LifecycleComplexity, OwnershipGraph,
    Paradigm, RepetitionCost, RustVersion, SCHEMA_VERSION, SharingPattern, SynergyChain,
    TrustBoundary, VerificationTier,
};
use omni_rust_core::version_catalog::{FeatureCompatStatus, available_for, check_feature_compat};

/// Evaluates all 8 axes of `constraints` for target `(msrv, edition)` and emits a
/// deterministic [`AdrDecisionV1`] including paradigms, cache-aware DSA choices,
/// golden synergy chains, lethal anti-synergy warnings, a 2-candidate falsification
/// matrix, 4-ring workspace guidance, and recommended verification tier.
#[must_use]
pub fn evaluate(
    constraints: &ConstraintVector8,
    msrv: RustVersion,
    edition: Edition,
) -> AdrDecisionV1 {
    let (primary_paradigms, secondary_paradigms) = select_paradigms(constraints);
    let dsa_recommendations = build_dsa_recommendations(constraints);
    let synergy_chains = detect_synergy_chains(constraints);
    let anti_synergy_warnings = detect_anti_synergies(constraints);
    let falsification_matrix = build_falsification_matrix(constraints, &anti_synergy_warnings);
    let workspace_ring_guidance = build_workspace_ring_guidance(constraints, msrv, edition);
    let recommended_verifier_tier = recommend_verification_tier(constraints);

    AdrDecisionV1 {
        schema_version: SCHEMA_VERSION.to_owned(),
        constraints: *constraints,
        msrv,
        edition,
        primary_paradigms,
        secondary_paradigms,
        dsa_recommendations,
        synergy_chains,
        anti_synergy_warnings,
        falsification_matrix,
        workspace_ring_guidance,
        recommended_verifier_tier,
    }
}

fn push_unique(target: &mut Vec<Paradigm>, paradigm: Paradigm) {
    if !target.contains(&paradigm) {
        target.push(paradigm);
    }
}

fn select_paradigms(c: &ConstraintVector8) -> (Vec<Paradigm>, Vec<Paradigm>) {
    let mut primary = Vec::new();
    let mut secondary = Vec::new();

    // Axis 1: variant vs operation extensibility.
    match c.extension_axis {
        ExtensionAxis::FixedVariantsManyOps => {
            push_unique(&mut primary, Paradigm::AlgebraicDataTypes)
        }
        ExtensionAxis::OpenTypesFixedOps => push_unique(&mut primary, Paradigm::TraitPolymorphism),
    }

    // Axis 2: ownership graph shape.
    match c.ownership_graph {
        OwnershipGraph::TreeOrDag => push_unique(&mut secondary, Paradigm::OwnedTree),
        OwnershipGraph::CyclicOrSharedGraph => push_unique(&mut primary, Paradigm::ArenaIndexGraph),
    }

    // Axis 3: execution temperature.
    match c.hotness {
        Hotness::HotPath => {
            push_unique(&mut primary, Paradigm::DataOrientedDod);
            push_unique(&mut secondary, Paradigm::ZeroCopyBorrowing);
        }
        Hotness::ColdPath => push_unique(&mut secondary, Paradigm::PureFunctionalTransform),
    }

    // Axis 4: sharing and writer concurrency pattern.
    match c.sharing_pattern {
        SharingPattern::PureTransform => {
            push_unique(&mut secondary, Paradigm::PureFunctionalTransform)
        }
        SharingPattern::ReadMostly => push_unique(&mut secondary, Paradigm::ReadMostlySharing),
        SharingPattern::MultiWriter => push_unique(&mut primary, Paradigm::ActorMessagePassing),
    }

    // Axis 5: trust boundary.
    match c.trust_boundary {
        TrustBoundary::UntrustedExternal => {
            push_unique(&mut primary, Paradigm::ParseDontValidate);
            push_unique(&mut secondary, Paradigm::HexagonalPortsAdapters);
        }
        TrustBoundary::ValidatedInternal => {
            push_unique(&mut secondary, Paradigm::HexagonalPortsAdapters);
        }
    }

    // Axis 6: dominant execution mode.
    match c.execution_mode {
        ExecutionMode::CpuBound => push_unique(&mut primary, Paradigm::DataOrientedDod),
        ExecutionMode::IoBound => push_unique(&mut primary, Paradigm::AsyncEventLoop),
        ExecutionMode::HardRealTime => push_unique(&mut primary, Paradigm::DeterminismRealTime),
    }

    // Axis 7: lifecycle ordering.
    match c.lifecycle {
        LifecycleComplexity::CompileTimeOrder => {
            push_unique(&mut primary, Paradigm::TypestateProtocol);
        }
        LifecycleComplexity::RuntimeProtocolEvents => {
            push_unique(&mut secondary, Paradigm::AlgebraicDataTypes);
        }
    }

    // Axis 8: repetition source.
    match c.repetition {
        RepetitionCost::BehaviorAbstraction => {
            push_unique(&mut secondary, Paradigm::TraitPolymorphism);
        }
        RepetitionCost::SyntaxOrSchemaBoilerplate => {
            push_unique(&mut secondary, Paradigm::DeclarativeMacros);
        }
    }

    secondary.retain(|p| !primary.contains(p));
    (primary, secondary)
}

fn build_dsa_recommendations(c: &ConstraintVector8) -> Vec<DsaRecommendation> {
    let mut recs = Vec::new();

    match c.ownership_graph {
        OwnershipGraph::CyclicOrSharedGraph => {
            recs.push(DsaRecommendation {
                problem: "Graph, parent-child, or cyclic cross-links".to_owned(),
                avoid: "Rc<RefCell<Node>> / Arc<Mutex<Node>> pointer graphs".to_owned(),
                prefer: "SlotMap / flat Vec<Node> arena with typed u32 indices".to_owned(),
                rationale: "Eliminates borrow cycles, Rc refcount traffic, and pointer chasing across cache lines.".to_owned(),
            });
        }
        OwnershipGraph::TreeOrDag => {
            recs.push(DsaRecommendation {
                problem: "Sequential or acyclic collections".to_owned(),
                avoid: "std::collections::LinkedList<T>".to_owned(),
                prefer: "Vec<T> or VecDeque<T> (contiguous ring buffer)".to_owned(),
                rationale: "Contiguous memory avoids per-node heap allocation and exploits hardware prefetchers.".to_owned(),
            });
        }
    }

    if c.hotness == Hotness::HotPath || c.execution_mode == ExecutionMode::CpuBound {
        recs.push(DsaRecommendation {
            problem: "Hot-path record iteration and SIMD filtering".to_owned(),
            avoid: "Box<dyn Trait> slices and interleaved structs (u8, u64, u8, u64)".to_owned(),
            prefer: "Struct-of-Arrays (SoA) / alignment-packed structs sorted largest-to-smallest".to_owned(),
            rationale: "Maximizes L1 cache density, minimizes padding waste, and preserves LLVM auto-vectorization.".to_owned(),
        });
        recs.push(DsaRecommendation {
            problem: "Read-only string/byte parsing in tight loops".to_owned(),
            avoid: "Repeated String::from / .clone() ownership duplication".to_owned(),
            prefer: "&[u8] / &str slices or Cow<'a, str> with zero-alloc checks".to_owned(),
            rationale:
                "Keeps hot-loop heap allocation count at zero and trims allocator contention."
                    .to_owned(),
        });
    }

    if c.sharing_pattern == SharingPattern::MultiWriter
        || c.execution_mode == ExecutionMode::IoBound
    {
        recs.push(DsaRecommendation {
            problem: "Producer-consumer queues and actor mailboxes".to_owned(),
            avoid: "Unbounded channels (unbounded_channel / std::sync::mpsc::channel)".to_owned(),
            prefer: "Bounded channels (tokio::sync::mpsc::channel(cap) / sync_channel(cap))".to_owned(),
            rationale: "Enforces explicit backpressure so burst traffic cannot trigger unbounded OOM growth.".to_owned(),
        });
    }

    if c.execution_mode == ExecutionMode::HardRealTime {
        recs.push(DsaRecommendation {
            problem: "Bounded-latency queues and state storage".to_owned(),
            avoid: "Dynamic heap growth inside the real-time tick loop".to_owned(),
            prefer: "Pre-allocated fixed-capacity ring buffers and stack arrays".to_owned(),
            rationale:
                "Guarantees deterministic worst-case execution time with zero allocator jitter."
                    .to_owned(),
        });
    }

    if c.extension_axis == ExtensionAxis::FixedVariantsManyOps
        || c.lifecycle == LifecycleComplexity::RuntimeProtocolEvents
    {
        recs.push(DsaRecommendation {
            problem: "Closed variant ASTs and protocol state machines".to_owned(),
            avoid: "Unboxed large enum variants alongside small unit variants".to_owned(),
            prefer: "Box<LargePayload> on rare bulky variants or indexed arena payload handles".to_owned(),
            rationale: "Prevents a single oversized variant from inflating every enum value on the stack and in Vec<E>.".to_owned(),
        });
    }

    if c.trust_boundary == TrustBoundary::UntrustedExternal {
        recs.push(DsaRecommendation {
            problem: "Boundary validation of raw external strings and integers".to_owned(),
            avoid: "Passing raw String, i64, or &[u8] through core domain functions".to_owned(),
            prefer: "Validated newtypes (NonEmptyStr, Port, BoundedId) constructed via TryFrom"
                .to_owned(),
            rationale:
                "Makes invalid states unrepresentable once input crosses Ring 3 into Ring 0/1."
                    .to_owned(),
        });
    }

    recs
}

fn detect_synergy_chains(c: &ConstraintVector8) -> Vec<SynergyChain> {
    let mut chains = Vec::new();

    // Chain 1: Security / Zero-Bug
    if c.trust_boundary == TrustBoundary::UntrustedExternal
        || c.lifecycle == LifecycleComplexity::CompileTimeOrder
        || c.extension_axis == ExtensionAxis::FixedVariantsManyOps
    {
        chains.push(SynergyChain {
            id: 1,
            name: "Security / Zero-Bug Chain".to_owned(),
            stages: vec![
                "Parse-Don't-Validate Newtypes".to_owned(),
                "Typestate Protocol".to_owned(),
                "Exhaustive ADT Match".to_owned(),
                "Hexagonal Ports & Adapters".to_owned(),
                "Fail-Closed Signed Receipts".to_owned(),
            ],
            why_it_synergizes: "External bytes are validated once at the boundary into unforgeable types; illegal transitions and unhandled variants fail at compile time rather than in production.".to_owned(),
        });
    }

    // Chain 2: Mechanical Sympathy / DOD
    if c.hotness == Hotness::HotPath
        || c.execution_mode == ExecutionMode::CpuBound
        || c.execution_mode == ExecutionMode::HardRealTime
        || c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph
    {
        chains.push(SynergyChain {
            id: 2,
            name: "Mechanical Sympathy / DOD Chain".to_owned(),
            stages: vec![
                "Arena & Typed Index Graph".to_owned(),
                "Flat SoA / Contiguous Vec Buffers".to_owned(),
                "Zero-Copy Slices / Cow".to_owned(),
                "Largest-to-Smallest Field Packing".to_owned(),
                "Alloc Gate + llvm-mca Verification".to_owned(),
            ],
            why_it_synergizes: "Removing pointer indirection simultaneously resolves Rust borrow conflicts, keeps working sets inside L1/L2 cache, and unlocks predictable SIMD throughput.".to_owned(),
        });
    }

    // Chain 3: Distributed / Sans-IO
    if c.execution_mode == ExecutionMode::IoBound
        || c.sharing_pattern == SharingPattern::MultiWriter
        || c.lifecycle == LifecycleComplexity::RuntimeProtocolEvents
    {
        chains.push(SynergyChain {
            id: 3,
            name: "Distributed / Sans-IO Chain".to_owned(),
            stages: vec![
                "Pure Deterministic State Machine Core".to_owned(),
                "Bounded Channel Actor".to_owned(),
                "Async Event Loop Shell".to_owned(),
                "Clock/Net/Fs Trait Ports".to_owned(),
                "Deterministic Simulation Testing (DST)".to_owned(),
            ],
            why_it_synergizes: "Isolating I/O behind ports keeps protocol transitions pure and synchronous so thousands of crash/reorder/partition seeds replay bit-identically.".to_owned(),
        });
    }

    // Chain 4: Mega-Repo / Clean-Meta
    if c.repetition == RepetitionCost::SyntaxOrSchemaBoilerplate
        || c.extension_axis == ExtensionAxis::OpenTypesFixedOps
        || c.sharing_pattern == SharingPattern::ReadMostly
    {
        chains.push(SynergyChain {
            id: 4,
            name: "Mega-Repo / Clean-Meta Chain".to_owned(),
            stages: vec![
                "Minimal Trait Contracts".to_owned(),
                "Declarative macro_rules! / Derive Ladder".to_owned(),
                "4-Ring Workspace Layering".to_owned(),
                "MSRV-Aware Version Catalog".to_owned(),
                "Design-as-Lints (OR001-OR010)".to_owned(),
            ],
            why_it_synergizes: "Clear trait boundaries and restrained declarative macros keep compile times fast while workspace ring lints prevent dependency rot across dozens of crates.".to_owned(),
        });
    }

    // Chain 5: Legacy Migration
    if c.trust_boundary == TrustBoundary::UntrustedExternal
        && (c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph
            || c.execution_mode == ExecutionMode::HardRealTime
            || c.execution_mode == ExecutionMode::CpuBound
            || c.repetition == RepetitionCost::SyntaxOrSchemaBoilerplate)
    {
        chains.push(SynergyChain {
            id: 5,
            name: "Legacy Migration Chain".to_owned(),
            stages: vec![
                "Isolated FFI Quarantine Crate".to_owned(),
                "Differential Parity Oracle".to_owned(),
                "Parse-Don't-Validate Safe Facade".to_owned(),
                "Zero-Alloc Rust Core Port".to_owned(),
                "Strangler-Fig Cutover".to_owned(),
            ],
            why_it_synergizes: "Contains raw legacy pointers inside one audited quarantine crate while proving byte-exact behavioral equivalence against the legacy oracle before retiring C/C++.".to_owned(),
        });
    }

    chains
}

fn detect_anti_synergies(c: &ConstraintVector8) -> Vec<AntiSynergyViolation> {
    let mut warnings = Vec::new();

    // Anti-Synergy 1: OOP pointer graph × HotPath/SIMD
    if c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph
        && (c.hotness == Hotness::HotPath
            || c.execution_mode == ExecutionMode::CpuBound
            || c.execution_mode == ExecutionMode::HardRealTime)
    {
        warnings.push(AntiSynergyViolation {
            id: 1,
            pair: "OOP pointer graph (Rc<RefCell<dyn Trait>>) x HotPath/SIMD".to_owned(),
            danger: "Pointer chasing thrashes L1/L2 caches, inhibits auto-vectorization, and converts compile-time ownership checks into hot-loop RefCell panics.".to_owned(),
            fix: "Replace object pointer graphs with flat Vec/SoA arenas addressed by typed integer indices (OR002, OR004).".to_owned(),
        });
    }

    // Anti-Synergy 2: Async × Blocking / std::sync::Mutex
    if c.execution_mode == ExecutionMode::IoBound
        && (c.sharing_pattern == SharingPattern::MultiWriter
            || c.sharing_pattern == SharingPattern::ReadMostly)
    {
        warnings.push(AntiSynergyViolation {
            id: 2,
            pair: "Async runtime x Blocking calls / std::sync::Mutex".to_owned(),
            danger: "Blocking syscalls or std::sync::Mutex guards held across .await starve executor threads, spike tail latency, and can deadlock the runtime.".to_owned(),
            fix: "Use a single-writer bounded-channel actor or async-aware locks/snapshots; isolate blocking I/O in spawn_blocking (OR001, OR003).".to_owned(),
        });
    }

    // Anti-Synergy 3: Heavy proc-macro × Verifier/Agent loop
    if c.repetition == RepetitionCost::SyntaxOrSchemaBoilerplate
        && (c.trust_boundary == TrustBoundary::UntrustedExternal
            || c.execution_mode == ExecutionMode::HardRealTime
            || c.hotness == Hotness::HotPath)
    {
        warnings.push(AntiSynergyViolation {
            id: 3,
            pair: "Heavy proc-macro x Verifier / Agent repair loop".to_owned(),
            danger: "Opaque proc-macro expansions inflate compile latency, hide source spans from borrow-repair tools, and complicate security auditing.".to_owned(),
            fix: "Prefer traits/generics -> macro_rules! -> build.rs codegen; escalate to proc-macros only when syntactic parsing cannot be avoided.".to_owned(),
        });
    }

    // Anti-Synergy 4: Deep recursive FP × HotPath
    if c.hotness == Hotness::HotPath
        && c.sharing_pattern == SharingPattern::PureTransform
        && (c.extension_axis == ExtensionAxis::FixedVariantsManyOps
            || c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph)
    {
        warnings.push(AntiSynergyViolation {
            id: 4,
            pair: "Deep recursive FP x HotPath".to_owned(),
            danger: "Recursive Box<Expr> traversal and persistent immutable cloning trigger stack-overflow risk, allocator churn, and poor spatial locality.".to_owned(),
            fix: "Keep cold APIs pure while lowering hot passes to iterative worklists, flat arena buffers, and slice borrows (&mut [T]).".to_owned(),
        });
    }

    // Anti-Synergy 5: Scattered unsafe × Untrusted multi-agent code
    if c.trust_boundary == TrustBoundary::UntrustedExternal
        && (c.execution_mode == ExecutionMode::HardRealTime
            || c.hotness == Hotness::HotPath
            || c.sharing_pattern == SharingPattern::MultiWriter
            || c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph)
    {
        warnings.push(AntiSynergyViolation {
            id: 5,
            pair: "Scattered unsafe x Untrusted external / multi-agent code".to_owned(),
            danger: "Unconfined unsafe blocks parsing external bytes turn local invariant mistakes across agent-authored patches into memory corruption or UB.".to_owned(),
            fix: "Enforce #![forbid(unsafe_code)] in Rings 0-2 and confine any unavoidable unsafe to a dedicated quarantine crate gated by Miri/Kani (OR005).".to_owned(),
        });
    }

    warnings
}

fn build_falsification_matrix(
    c: &ConstraintVector8,
    anti_synergies: &[AntiSynergyViolation],
) -> Vec<FalsificationEntry> {
    let recommended_name = if c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph
        || c.hotness == Hotness::HotPath
        || c.execution_mode == ExecutionMode::HardRealTime
    {
        "Arena/SoA Flat Core + Typed Boundaries"
    } else if c.execution_mode == ExecutionMode::IoBound
        || c.sharing_pattern == SharingPattern::MultiWriter
    {
        "Sans-IO Pure Core + Bounded Actor Shell"
    } else {
        "ADT + Typestate + Hexagonal Ports"
    };

    let rival_name = if c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph {
        "OOP Pointer Graph (Rc<RefCell<dyn Trait>>)"
    } else if c.execution_mode == ExecutionMode::IoBound
        && c.sharing_pattern == SharingPattern::MultiWriter
    {
        "Shared Arc<Mutex<State>> Across Async .await"
    } else if c.hotness == Hotness::HotPath && c.sharing_pattern == SharingPattern::PureTransform {
        "Heap-Cloned Recursive Box<Enum> Pipeline"
    } else {
        "Unlayered Monolith with Ambient I/O and .clone() Fallbacks"
    };

    let rec_borrow_stress: u8 = match (c.ownership_graph, c.hotness) {
        (OwnershipGraph::CyclicOrSharedGraph, Hotness::HotPath) => 22,
        (OwnershipGraph::CyclicOrSharedGraph, Hotness::ColdPath) => 18,
        (OwnershipGraph::TreeOrDag, Hotness::HotPath) => 16,
        (OwnershipGraph::TreeOrDag, Hotness::ColdPath) => 12,
    };
    let rec_cache_alloc: u8 = match (c.hotness, c.execution_mode) {
        (Hotness::HotPath, ExecutionMode::HardRealTime) => 96,
        (Hotness::HotPath, ExecutionMode::CpuBound) => 94,
        (Hotness::HotPath, ExecutionMode::IoBound) => 88,
        (Hotness::ColdPath, ExecutionMode::CpuBound) => 84,
        (Hotness::ColdPath, ExecutionMode::HardRealTime) => 90,
        (Hotness::ColdPath, ExecutionMode::IoBound) => 80,
    };
    let rec_security: u8 = match c.trust_boundary {
        TrustBoundary::UntrustedExternal => 94,
        TrustBoundary::ValidatedInternal => 88,
    };
    let rec_verification: u8 = match c.execution_mode {
        ExecutionMode::HardRealTime => 95,
        ExecutionMode::IoBound => 92,
        ExecutionMode::CpuBound => 89,
    };

    let anti_penalty = u8::try_from(anti_synergies.len().saturating_mul(6)).unwrap_or(30);
    let base_borrow: u8 = match c.ownership_graph {
        OwnershipGraph::CyclicOrSharedGraph => 86,
        OwnershipGraph::TreeOrDag => 68,
    };
    let rival_borrow_stress = base_borrow.saturating_add(anti_penalty / 3).min(98);
    let base_cache: u8 = match c.hotness {
        Hotness::HotPath => 28,
        Hotness::ColdPath => 46,
    };
    let rival_cache_alloc = base_cache.saturating_sub(anti_penalty / 2).max(10);
    let base_security: u8 = match c.trust_boundary {
        TrustBoundary::UntrustedExternal => 38,
        TrustBoundary::ValidatedInternal => 56,
    };
    let rival_security = base_security.saturating_sub(anti_penalty / 2).max(15);
    let base_verify: u8 = match c.execution_mode {
        ExecutionMode::IoBound => 34,
        ExecutionMode::HardRealTime => 26,
        ExecutionMode::CpuBound => 42,
    };
    let rival_verification = base_verify.saturating_sub(anti_penalty / 3).max(12);

    let rec_total = u16::from(100u8.saturating_sub(rec_borrow_stress))
        + u16::from(rec_cache_alloc)
        + u16::from(rec_security)
        + u16::from(rec_verification);
    let rival_total = u16::from(100u8.saturating_sub(rival_borrow_stress))
        + u16::from(rival_cache_alloc)
        + u16::from(rival_security)
        + u16::from(rival_verification);

    let rejection_reason = format!(
        "Falsified by rubric (composite {rival_total}/400 vs {rec_total}/400; lower borrow_stress is better: {rival_borrow_stress} vs {rec_borrow_stress}, cache_alloc: {rival_cache_alloc} vs {rec_cache_alloc}, security: {rival_security} vs {rec_security}, verification: {rival_verification} vs {rec_verification}; {} anti-synergy warning(s) triggered).",
        anti_synergies.len()
    );

    vec![
        FalsificationEntry {
            candidate_name: recommended_name.to_owned(),
            borrow_stress_score: rec_borrow_stress,
            cache_alloc_score: rec_cache_alloc,
            security_score: rec_security,
            verification_score: rec_verification,
            rejected: false,
            rejection_reason: None,
        },
        FalsificationEntry {
            candidate_name: rival_name.to_owned(),
            borrow_stress_score: rival_borrow_stress,
            cache_alloc_score: rival_cache_alloc,
            security_score: rival_security,
            verification_score: rival_verification,
            rejected: true,
            rejection_reason: Some(rejection_reason),
        },
    ]
}

fn build_workspace_ring_guidance(
    c: &ConstraintVector8,
    msrv: RustVersion,
    edition: Edition,
) -> Vec<String> {
    let mut lines = vec![
        "Ring 0 (*-core): pure domain schemas, invariants, Parse-Don't-Validate newtypes; zero ambient I/O (OR007) and zero async/HTTP deps (OR009).".to_owned(),
        "Ring 1 (*-ports): ClockPort, FsPort, ProcessPort, RngPort trait contracts; no concrete OS or network runtimes.".to_owned(),
        "Ring 2 (domain/architect/verifier): deterministic engines, routers, linters, DST simulation harnesses; #![forbid(unsafe_code)] (OR005).".to_owned(),
        "Ring 3 (*-adapter / *-cli): Tokio/OS/FFI wiring, bounded channels (OR003), and strict quarantine crates for any unavoidable unsafe.".to_owned(),
    ];

    if c.execution_mode == ExecutionMode::IoBound {
        lines.push(
            "Async shell rule: keep protocol logic synchronous inside Ring 0/2 and drive I/O exclusively from Ring 3 (OR001).".to_owned(),
        );
    }

    if c.trust_boundary == TrustBoundary::UntrustedExternal {
        lines.push(
            "Trust boundary rule: parse raw bytes into validated newtypes at Ring 3 entry before crossing into Ring 0.".to_owned(),
        );
    }

    // Version-catalog-filtered feature guidance for (msrv, edition).
    let avail_count = available_for(msrv, edition).len();
    lines.push(format!(
        "Baseline compatibility: Rust {msrv} / Edition {edition} unlocks {avail_count} cataloged feature(s)."
    ));

    if check_feature_compat("lazy_lock", msrv, edition) == FeatureCompatStatus::Available {
        lines.push(
            "Feature [std]: use std::sync::LazyLock instead of lazy_static! or once_cell."
                .to_owned(),
        );
    } else if check_feature_compat("once_lock", msrv, edition) == FeatureCompatStatus::Available {
        lines.push("Feature [std]: std::sync::OnceLock is available; keep once_cell only if Lazy is needed (LazyLock requires 1.80+).".to_owned());
    } else {
        lines.push("Feature [compat]: MSRV < 1.70 lacks OnceLock/LazyLock; use once_cell behind a narrow wrapper.".to_owned());
    }

    if check_feature_compat("expect_lint_attr", msrv, edition) == FeatureCompatStatus::Available {
        lines.push("Feature [lint]: prefer #[expect(lint)] over #[allow(lint)] for self-expiring suppressions.".to_owned());
    } else {
        lines.push("Feature [compat]: #[expect(lint)] requires Rust 1.81+; keep targeted #[allow(lint)] with justification comments.".to_owned());
    }

    if check_feature_compat("async_fn_in_trait", msrv, edition) == FeatureCompatStatus::Available {
        lines.push("Feature [lang]: native async fn in traits (AFIT) supports zero-alloc static dispatch without #[async_trait].".to_owned());
    } else if c.execution_mode == ExecutionMode::IoBound {
        lines.push("Feature [compat]: AFIT requires Rust 1.75+; use explicit Future-returning traits or #[async_trait].".to_owned());
    }

    if check_feature_compat("let_chains", msrv, edition) == FeatureCompatStatus::Available {
        lines.push(
            "Feature [lang]: let chains (&&) are available to flatten nested if-let checks."
                .to_owned(),
        );
    }

    if check_feature_compat("unsafe_no_mangle", msrv, edition) == FeatureCompatStatus::Available {
        lines.push("Feature [E2024]: use unsafe extern blocks, #[unsafe(no_mangle)], and resolver = \"3\" for MSRV-aware deps.".to_owned());
    }

    lines
}

fn recommend_verification_tier(c: &ConstraintVector8) -> VerificationTier {
    if c.execution_mode == ExecutionMode::HardRealTime
        || (c.trust_boundary == TrustBoundary::UntrustedExternal
            && (c.hotness == Hotness::HotPath
                || c.sharing_pattern == SharingPattern::MultiWriter
                || c.ownership_graph == OwnershipGraph::CyclicOrSharedGraph))
    {
        VerificationTier::L3
    } else if c.hotness == Hotness::HotPath
        || c.sharing_pattern == SharingPattern::MultiWriter
        || c.trust_boundary == TrustBoundary::UntrustedExternal
        || c.lifecycle == LifecycleComplexity::RuntimeProtocolEvents
    {
        VerificationTier::L2
    } else if c.execution_mode == ExecutionMode::IoBound
        || c.execution_mode == ExecutionMode::CpuBound
        || c.sharing_pattern == SharingPattern::ReadMostly
        || c.lifecycle == LifecycleComplexity::CompileTimeOrder
    {
        VerificationTier::L1
    } else {
        VerificationTier::L0
    }
}

//! Machine-queryable, version-tagged architectural playbook registry.

use omni_rust_core::schema::{Edition, RustVersion};
use omni_rust_core::version_catalog::{FeatureCompatStatus, check_feature_compat};
use serde::{Deserialize, Serialize};

/// Single version-tagged architectural playbook entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookEntry {
    /// Stable playbook identifier / topic slug.
    pub topic: String,
    /// Human-readable title.
    pub title: String,
    /// Minimum `rustc` version for which this playbook applies.
    pub min_rustc: RustVersion,
    /// Optional minimum Rust edition.
    pub min_edition: Option<Edition>,
    /// Concise architectural summary.
    pub summary: String,
    /// Actionable rules and heuristics.
    pub rules: Vec<String>,
    /// Anti-patterns explicitly prohibited by this playbook.
    pub anti_patterns: Vec<String>,
    /// Related feature IDs from `omni_rust_core::version_catalog`.
    pub feature_ids: Vec<String>,
    /// Resolved compatibility notes for a queried `(msrv, edition)` baseline.
    pub version_notes: Vec<String>,
}

fn svec(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// Returns all 10 built-in architectural playbooks in deterministic order.
#[must_use]
pub fn all_playbooks() -> Vec<PlaybookEntry> {
    vec![
        PlaybookEntry {
            topic: "oop-to-rust".to_owned(),
            title: "OOP to Idiomatic Rust Translation".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Map class hierarchies, mutable object graphs, and inheritance onto ADTs, traits, and flat arena ownership.".to_owned(),
            rules: svec(&[
                "Replace closed inheritance trees with enums + exhaustive match (FixedVariantsManyOps).",
                "Replace open interfaces with small cohesive traits (OpenTypesFixedOps).",
                "Replace parent/child raw pointers or Rc<RefCell<Node>> graphs with Vec/SlotMap arenas + typed u32 indices.",
                "Separate data fields from state transitions using typestate markers where ordering is static.",
            ]),
            anti_patterns: svec(&[
                "Translating Java/C++ getter-setter graphs verbatim into Arc<Mutex<dyn Trait>>.",
                "Modeling cyclic ownership with Weak<RefCell<_>> on hot loops.",
            ]),
            feature_ids: svec(&["async_fn_in_trait", "on_unimplemented_attr", "expect_lint_attr"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "fp-to-rust".to_owned(),
            title: "Functional Programming to Idiomatic Rust".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Keep domain cores pure and algebraic while respecting stack depth, ownership moves, and zero-alloc hot paths.".to_owned(),
            rules: svec(&[
                "Use Result/Option combinators and Parse-Don't-Validate newtypes instead of thrown exceptions.",
                "Use pure synchronous reducers inside Ring 0 (*-core) driven by explicit event enums.",
                "Convert deep recursive AST transforms to iterative worklists/arenas on hot paths.",
                "Prefer borrowing iterators and Cow<'a, T> over persistent structural cloning.",
            ]),
            anti_patterns: svec(&[
                "Deeply nested Box<Expr> recursion over untrusted input depth without explicit stack caps.",
                "Cloning entire collections on every transformation step in hot loops.",
            ]),
            feature_ids: svec(&["is_some_and", "let_chains", "use_precise_capturing"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "dod-hardware".to_owned(),
            title: "Data-Oriented Design & Mechanical Sympathy".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Align memory layout, allocation budgets, and branching with CPU cache lines and SIMD pipelines.".to_owned(),
            rules: svec(&[
                "Store hot collections in contiguous Vec<T> or Struct-of-Arrays (SoA) buffers.",
                "Order struct fields from largest alignment to smallest to minimize padding waste (OR010).",
                "Box rare oversized enum variants so common variants remain cache-compact (OR010).",
                "Gate hot paths with omni-rust-alloc-gate zero-alloc assertions and llvm-mca throughput checks.",
            ]),
            anti_patterns: svec(&[
                "LinkedList traversal or Vec<Box<dyn Trait>> inside SIMD/throughput loops (OR002, OR004).",
                "Interleaved struct fields like (u8, u64, u8, u64) creating avoidable alignment holes.",
            ]),
            feature_ids: svec(&["inline_const", "unsigned_is_multiple_of"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "metaprogramming-ladder".to_owned(),
            title: "The Rust Metaprogramming Ladder".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Escalate abstraction strictly bottom-up to preserve fast compile times, clear borrow spans, and agent debuggability.".to_owned(),
            rules: svec(&[
                "Rung 1: plain functions, enums, and generic traits with zero macro expansion.",
                "Rung 2: declarative macro_rules! for repetitive token/impl plumbing.",
                "Rung 3: build.rs deterministic code generation for external schemas.",
                "Rung 4: minimal derive proc-macro only when syntax inspection cannot be done declaratively.",
            ]),
            anti_patterns: svec(&[
                "Writing custom attribute proc-macros that obscure E0502/E0499 borrow spans during repair loops.",
                "Using lazy_static! when std::sync::LazyLock (1.80+) is available.",
            ]),
            feature_ids: svec(&["lazy_lock", "once_lock", "on_unimplemented_attr", "inline_const"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "cache-aware-dsa".to_owned(),
            title: "Cache-Aware Data Structures & Algorithms".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Choose Rust collections for cache locality, bounded memory, and predictable tail latency rather than textbook Big-O alone.".to_owned(),
            rules: svec(&[
                "Prefer Vec/VecDeque over LinkedList for sequences and queues (OR002).",
                "Prefer bounded channels (sync_channel, tokio::sync::mpsc::channel(cap)) for backpressure (OR003).",
                "Prefer flat open-addressed maps or sorted slices with binary search for small read-mostly tables.",
                "Represent graphs as CSR/adjacency offset slices or arena Vecs with u32 handles.",
            ]),
            anti_patterns: svec(&[
                "Unbounded channels feeding slow consumers under burst load (OR003).",
                "Excessive .clone() in inner loops instead of borrows, indices, or Cow (OR004).",
            ]),
            feature_ids: svec(&["once_lock", "lazy_lock", "unsigned_is_multiple_of"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "four-ring-workspace".to_owned(),
            title: "4-Ring Hexagonal Workspace Architecture".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Enforce strict inward dependency flow across Ring 0 (*-core), Ring 1 (*-ports), Ring 2 (engines), and Ring 3 (*-adapter/*-cli).".to_owned(),
            rules: svec(&[
                "Ring 0 (*-core): pure schemas/logic, zero std::fs/net/process/SystemTime::now (OR007), zero Tokio/HTTP deps (OR009).",
                "Ring 1 (*-ports): ClockPort, FsPort, ProcessPort, RngPort trait boundaries only.",
                "Ring 2 (domain engines/linters/DST): deterministic orchestration with #![forbid(unsafe_code)] (OR005).",
                "Ring 3 (*-adapter / *-cli): concrete runtimes, bounded backpressure, and isolated unsafe quarantine crates.",
            ]),
            anti_patterns: svec(&[
                "Adding tokio, reqwest, axum, tonic, or *-adapter to a *-core Cargo.toml (OR009).",
                "Scattering unsafe blocks outside quarantine crates or omni-rust-alloc-gate (OR005).",
            ]),
            feature_ids: svec(&["cargo_resolver_v3", "file_lock", "unsafe_extern_blocks"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "synergy-chains".to_owned(),
            title: "Five Golden Rust Synergy Chains".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Compose mutually reinforcing paradigms so safety, cache efficiency, and testability multiply together.".to_owned(),
            rules: svec(&[
                "1. Security/Zero-Bug: Parse-Don't-Validate -> Typestate -> Exhaustive ADT -> Ports -> Signed Receipts.",
                "2. Mechanical Sympathy/DOD: Arena Indices -> Flat SoA -> Zero-Copy Slices -> Packed Structs -> Alloc/MCA Gate.",
                "3. Distributed/Sans-IO: Pure State Core -> Bounded Actor -> Async Shell -> Explicit Ports -> DST.",
                "4. Mega-Repo/Clean-Meta: Traits -> macro_rules! -> 4-Ring Layering -> Version Catalog -> OR001-OR010.",
                "5. Legacy Migration: FFI Quarantine -> Parity Oracle -> Validated Facade -> Zero-Alloc Port -> Cutover.",
            ]),
            anti_patterns: svec(&[
                "Mixing paradigms arbitrarily without verifying constraint compatibility via omni-rust arch.",
            ]),
            feature_ids: svec(&["edition_2024_rpit", "async_closures", "unsafe_no_mangle"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "anti-synergies".to_owned(),
            title: "Five Lethal Anti-Synergies".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Detect and eliminate incompatible architectural pairings before writing production code.".to_owned(),
            rules: svec(&[
                "1. OOP pointer graph x HotPath/SIMD -> replace with flat arenas and typed indices.",
                "2. Async x Blocking/std Mutex -> isolate blocking work and replace shared locks with bounded actors.",
                "3. Heavy proc-macro x Verifier/Agent loop -> drop down the metaprogramming ladder.",
                "4. Deep recursive FP x HotPath -> lower hot passes to iterative worklists and slice borrows.",
                "5. Scattered unsafe x Untrusted multi-agent -> enforce #![forbid(unsafe_code)] outside quarantine crates.",
            ]),
            anti_patterns: svec(&[
                "Suppressing OR001-OR010 globally instead of resolving the underlying anti-synergy.",
            ]),
            feature_ids: svec(&["expect_lint_attr", "unsafe_extern_blocks", "unsafe_no_mangle"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "migration-rea-rust-anything".to_owned(),
            title: "Legacy Migration (Strangler-Fig & Differential Parity)".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Port legacy C/C++/Python/Go modules into safe, zero-alloc Rust backed by quarantine crates and parity oracles.".to_owned(),
            rules: svec(&[
                "Wrap foreign ABIs inside a single *-quarantine crate using explicit unsafe extern blocks (E2024).",
                "Build a differential parity oracle comparing legacy and Rust outputs across randomized seeds and edge cases.",
                "Validate foreign buffers immediately into bounded Rust newtypes before crossing into Ring 0.",
                "Retire FFI symbols incrementally after DST, alloc-gate, and Miri/Kani checks pass.",
            ]),
            anti_patterns: svec(&[
                "Big-bang rewrites without an executable differential parity oracle.",
                "Leaking raw pointers or #[no_mangle] globals outside the quarantine boundary.",
            ]),
            feature_ids: svec(&["c_str_literals", "unsafe_extern_blocks", "unsafe_no_mangle", "naked_functions"]),
            version_notes: Vec::new(),
        },
        PlaybookEntry {
            topic: "upstream-ai-policy-2026".to_owned(),
            title: "Upstream Rust AI & Automation Disclosure Policy (2026)".to_owned(),
            min_rustc: RustVersion::new(1, 70, 0),
            min_edition: None,
            summary: "Draft minimal, verified upstream Rust bug reports strictly for human review — never auto-submit.".to_owned(),
            rules: svec(&[
                "Keep auto_submit_allowed = false and human_signoff_required = true on every UpstreamDraftV1.",
                "Delta-reduce every ICE or miscompile to a minimal self-contained MCVE before drafting.",
                "Attach exact rustc version, edition, flags, bisect commit (when found), and AI-assistance disclosure.",
                "Require a human engineer to reproduce, understand, verify, and personally submit any issue or PR.",
            ]),
            anti_patterns: svec(&[
                "Unattended automated filing of AI-generated GitHub issues or PRs against rust-lang/rust.",
                "Submitting unreduced multi-crate dumps without reproducing on the latest nightly.",
            ]),
            feature_ids: svec(&["rustc_public_mir", "cargo_resolver_v3"]),
            version_notes: Vec::new(),
        },
    ]
}

/// Looks up playbooks matching `topic` (case-insensitive exact/substring match; empty or `"all"`
/// returns all entries) filtered by `(msrv, edition)` and annotated with live compatibility
/// verdicts from `omni_rust_core::version_catalog`.
#[must_use]
pub fn lookup_playbook(topic: &str, msrv: RustVersion, edition: Edition) -> Vec<PlaybookEntry> {
    let needle = topic.trim().to_ascii_lowercase();
    all_playbooks()
        .into_iter()
        .filter(|entry| {
            entry.min_rustc <= msrv && entry.min_edition.is_none_or(|required| required <= edition)
        })
        .filter(|entry| {
            needle.is_empty()
                || needle == "all"
                || entry.topic.to_ascii_lowercase() == needle
                || entry.topic.to_ascii_lowercase().contains(&needle)
                || entry.title.to_ascii_lowercase().contains(&needle)
        })
        .map(|mut entry| {
            entry.version_notes = entry
                .feature_ids
                .iter()
                .map(|fid| match check_feature_compat(fid, msrv, edition) {
                    FeatureCompatStatus::Available => {
                        format!("{fid}: available on Rust {msrv} / Edition {edition}")
                    }
                    FeatureCompatStatus::NeedsNewerRustc { required, current } => {
                        format!("{fid}: needs rustc >= {required} (current {current})")
                    }
                    FeatureCompatStatus::NeedsEdition { required, current } => {
                        format!("{fid}: needs Edition {required} (current {current})")
                    }
                    FeatureCompatStatus::NeedsBoth {
                        required_rustc,
                        required_edition,
                        ..
                    } => {
                        format!(
                            "{fid}: needs rustc >= {required_rustc} and Edition {required_edition}"
                        )
                    }
                    FeatureCompatStatus::UnknownFeature => format!("{fid}: unknown catalog id"),
                })
                .collect();
            entry
        })
        .collect()
}

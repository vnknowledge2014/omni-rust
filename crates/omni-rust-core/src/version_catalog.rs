//! Version-tagged Rust feature catalog (1.70 through 1.100+, Editions 2018/2021/2024).

use serde::Serialize;

use crate::schema::{Edition, RustVersion};

/// High-level category for a version-tagged Rust feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum FeatureCategory {
    /// Standard library API.
    Std,
    /// Core language syntax or semantics.
    Language,
    /// Compiler lint or attribute feature.
    Lint,
    /// Edition 2024 breaking or ergonomic change.
    Edition2024,
    /// Compiler/tooling interface.
    Tooling,
}

/// Entry describing a stabilized or version-gated Rust feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RustFeatureEntry {
    /// Stable feature identifier.
    pub id: &'static str,
    /// Human-readable feature name.
    pub name: &'static str,
    /// Category classification.
    pub category: FeatureCategory,
    /// Minimum `rustc` version introducing the feature.
    pub since: RustVersion,
    /// Optional minimum edition required for the syntax/behavior.
    pub edition_required: Option<Edition>,
    /// Legacy crate or pattern superseded by this feature.
    pub replaces: &'static str,
    /// Concise guidance summary.
    pub summary: &'static str,
    /// Whether the feature still requires nightly flags on standard toolchains.
    pub requires_nightly: bool,
}

/// Compatibility verdict for a feature under a target MSRV and edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FeatureCompatStatus {
    /// Supported under the requested compiler version and edition.
    Available,
    /// Compiler version is older than required.
    NeedsNewerRustc {
        /// Minimum compiler version required.
        required: RustVersion,
        /// Target compiler version checked.
        current: RustVersion,
    },
    /// Edition is older than required.
    NeedsEdition {
        /// Minimum edition required.
        required: Edition,
        /// Target edition checked.
        current: Edition,
    },
    /// Both compiler version and edition are older than required.
    NeedsBoth {
        /// Minimum compiler version required.
        required_rustc: RustVersion,
        /// Target compiler version checked.
        current_rustc: RustVersion,
        /// Minimum edition required.
        required_edition: Edition,
        /// Target edition checked.
        current_edition: Edition,
    },
    /// Feature identifier was not found in the catalog.
    UnknownFeature,
}

/// Actionable upgrade recipe between two Rust compiler/edition baselines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MigrationRecipe {
    /// Stable recipe identifier.
    pub id: &'static str,
    /// Short title describing the migration.
    pub title: &'static str,
    /// Legacy pattern to replace.
    pub from_pattern: &'static str,
    /// Idiomatic replacement pattern.
    pub to_pattern: &'static str,
    /// Minimum `rustc` version required for the replacement.
    pub min_rustc: RustVersion,
    /// Optional minimum edition required for the replacement.
    pub edition_required: Option<Edition>,
    /// Rationale for adopting the migration.
    pub rationale: &'static str,
}

/// Built-in catalog of Rust features from 1.70 through 1.100+.
pub const RUST_FEATURES: &[RustFeatureEntry] = &[
    RustFeatureEntry {
        id: "once_lock",
        name: "std::sync::OnceLock",
        category: FeatureCategory::Std,
        since: RustVersion::new(1, 70, 0),
        edition_required: None,
        replaces: "once_cell::sync::OnceCell",
        summary: "Thread-safe single-assignment cell in std without external crates.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "is_some_and",
        name: "Option::is_some_and",
        category: FeatureCategory::Std,
        since: RustVersion::new(1, 70, 0),
        edition_required: None,
        replaces: "opt.map_or(false, pred)",
        summary: "Concise predicate check over Option values.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "async_fn_in_trait",
        name: "async fn in traits (AFIT)",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 75, 0),
        edition_required: None,
        replaces: "#[async_trait] for static dispatch",
        summary: "Zero-allocation static-dispatch async methods in traits.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "c_str_literals",
        name: "C-string literals (c\"...\")",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 77, 0),
        edition_required: None,
        replaces: "CStr::from_bytes_with_nul",
        summary: "Compile-time validated NUL-terminated &'static CStr literals.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "on_unimplemented_attr",
        name: "#[diagnostic::on_unimplemented]",
        category: FeatureCategory::Lint,
        since: RustVersion::new(1, 78, 0),
        edition_required: None,
        replaces: "generic trait bound error messages",
        summary: "Custom actionable compiler diagnostics when a trait bound fails.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "inline_const",
        name: "inline const expressions",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 79, 0),
        edition_required: None,
        replaces: "associated const workarounds",
        summary: "Evaluate const { ... } blocks inline with generic parameters.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "lazy_lock",
        name: "std::sync::LazyLock",
        category: FeatureCategory::Std,
        since: RustVersion::new(1, 80, 0),
        edition_required: None,
        replaces: "lazy_static! / once_cell::sync::Lazy",
        summary: "Lazy thread-safe static initialization in std.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "expect_lint_attr",
        name: "#[expect(lint)] attribute",
        category: FeatureCategory::Lint,
        since: RustVersion::new(1, 81, 0),
        edition_required: None,
        replaces: "#[allow(lint)] for temporary suppressions",
        summary: "Self-expiring lint suppression that warns once the lint stops firing.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "use_precise_capturing",
        name: "RPIT use<..> precise capturing",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 82, 0),
        edition_required: None,
        replaces: "Captures<'a> dummy trait trick",
        summary: "Explicitly control which generic/lifetime params impl Trait captures.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "edition_2024_rpit",
        name: "Edition 2024 RPIT lifetime capture",
        category: FeatureCategory::Edition2024,
        since: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        replaces: "implicit RPIT ignoring lifetime params",
        summary: "impl Trait return types capture all in-scope lifetimes unless narrowed with use<>.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "unsafe_extern_blocks",
        name: "unsafe extern blocks",
        category: FeatureCategory::Edition2024,
        since: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        replaces: "unannotated extern \"C\" blocks",
        summary: "Requires unsafe extern and explicit safe/unsafe annotations on foreign items.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "unsafe_no_mangle",
        name: "#[unsafe(no_mangle)] attribute",
        category: FeatureCategory::Edition2024,
        since: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        replaces: "#[no_mangle], #[export_name], #[link_section]",
        summary: "Makes symbol-collision-prone linker attributes explicitly unsafe.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "cargo_resolver_v3",
        name: "Cargo resolver = \"3\" (MSRV-aware)",
        category: FeatureCategory::Edition2024,
        since: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        replaces: "manual version pinning for MSRV compliance",
        summary: "Prefers dependency versions compatible with workspace rust-version.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "async_closures",
        name: "async || closures",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 85, 0),
        edition_required: None,
        replaces: "FnMut returning boxed futures",
        summary: "Lending async closures via AsyncFn/AsyncFnMut/AsyncFnOnce traits.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "unsigned_is_multiple_of",
        name: "unsigned::is_multiple_of",
        category: FeatureCategory::Std,
        since: RustVersion::new(1, 87, 0),
        edition_required: None,
        replaces: "x % n == 0 with divide-by-zero panic risk",
        summary: "Safe divisibility check returning false/true without panicking on zero.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "let_chains",
        name: "let chains in if/while",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 88, 0),
        edition_required: Some(Edition::E2024),
        replaces: "deeply nested if let pyramids",
        summary: "Combine multiple let patterns and boolean expressions with &&.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "naked_functions",
        name: "#[unsafe(naked)] functions",
        category: FeatureCategory::Language,
        since: RustVersion::new(1, 88, 0),
        edition_required: None,
        replaces: "nightly naked_functions feature",
        summary: "Stabilized ABI-free assembly functions with naked_asm!.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "file_lock",
        name: "std::fs::File::lock / try_lock",
        category: FeatureCategory::Std,
        since: RustVersion::new(1, 89, 0),
        edition_required: None,
        replaces: "external advisory lock crates for basic locks",
        summary: "Cross-platform advisory file locking directly in std.",
        requires_nightly: false,
    },
    RustFeatureEntry {
        id: "rustc_public_mir",
        name: "rustc_public MIR API (1.90+)",
        category: FeatureCategory::Tooling,
        since: RustVersion::new(1, 90, 0),
        edition_required: None,
        replaces: "fragile internal rustc_middle AST/MIR scraping",
        summary: "Structured public compiler MIR interface for static analyzers (nightly/toolchain-gated).",
        requires_nightly: true,
    },
];

/// Built-in migration recipes for upgrading Rust codebases across versions and editions.
pub const MIGRATION_RECIPES: &[MigrationRecipe] = &[
    MigrationRecipe {
        id: "once-cell-to-std-oncelock",
        title: "Replace once_cell::OnceCell with std::sync::OnceLock",
        from_pattern: "once_cell::sync::OnceCell<T>",
        to_pattern: "std::sync::OnceLock<T>",
        min_rustc: RustVersion::new(1, 70, 0),
        edition_required: None,
        rationale: "Drops an external dependency once MSRV >= 1.70.",
    },
    MigrationRecipe {
        id: "lazy-static-to-lazylock",
        title: "Replace lazy_static! with std::sync::LazyLock",
        from_pattern: "lazy_static! { static ref X: T = ...; }",
        to_pattern: "static X: std::sync::LazyLock<T> = std::sync::LazyLock::new(|| ...);",
        min_rustc: RustVersion::new(1, 80, 0),
        edition_required: None,
        rationale: "Eliminates macro indirection and external crates using std.",
    },
    MigrationRecipe {
        id: "allow-to-expect-lint",
        title: "Prefer #[expect(lint)] over #[allow(lint)]",
        from_pattern: "#[allow(clippy::...)]",
        to_pattern: "#[expect(clippy::...)]",
        min_rustc: RustVersion::new(1, 81, 0),
        edition_required: None,
        rationale: "Automatically flags stale suppressions after refactors.",
    },
    MigrationRecipe {
        id: "extern-to-unsafe-extern",
        title: "Wrap extern blocks in unsafe extern",
        from_pattern: "extern \"C\" { fn foo(); }",
        to_pattern: "unsafe extern \"C\" { safe fn foo(); }",
        min_rustc: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        rationale: "Required by Rust Edition 2024 to audit FFI trust boundaries.",
    },
    MigrationRecipe {
        id: "no-mangle-to-unsafe-attr",
        title: "Use #[unsafe(no_mangle)] for exported linker symbols",
        from_pattern: "#[no_mangle]",
        to_pattern: "#[unsafe(no_mangle)]",
        min_rustc: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        rationale: "Required by Rust Edition 2024 to mark global symbol collision hazards.",
    },
    MigrationRecipe {
        id: "rpit-precise-capturing",
        title: "Specify use<..> on RPIT return types where lifetimes should not be captured",
        from_pattern: "fn f<'a, 'b>(a: &'a str, b: &'b str) -> impl Iterator<Item = &'a str>",
        to_pattern: "fn f<'a, 'b>(a: &'a str, b: &'b str) -> impl Iterator<Item = &'a str> + use<'a>",
        min_rustc: RustVersion::new(1, 85, 0),
        edition_required: Some(Edition::E2024),
        rationale: "Preserves decoupled borrow lifetimes under Edition 2024 RPIT capture rules.",
    },
    MigrationRecipe {
        id: "modulo-to-is-multiple-of",
        title: "Use is_multiple_of instead of modulo equality checks",
        from_pattern: "n % k == 0",
        to_pattern: "n.is_multiple_of(k)",
        min_rustc: RustVersion::new(1, 87, 0),
        edition_required: None,
        rationale: "Self-documenting intent without division-by-zero panic semantics.",
    },
    MigrationRecipe {
        id: "nested-if-let-to-let-chains",
        title: "Flatten nested if-let checks with let chains",
        from_pattern: "if let Some(a) = x { if let Some(b) = y { ... } }",
        to_pattern: "if let Some(a) = x && let Some(b) = y { ... }",
        min_rustc: RustVersion::new(1, 88, 0),
        edition_required: Some(Edition::E2024),
        rationale: "Reduces indentation depth and clarifies compound preconditions.",
    },
];

/// Returns all entries in the built-in Rust feature catalog.
#[must_use]
pub fn all_features() -> &'static [RustFeatureEntry] {
    RUST_FEATURES
}

/// Returns all catalog features available for the given `version` and `edition`.
#[must_use]
pub fn available_for(version: RustVersion, edition: Edition) -> Vec<&'static RustFeatureEntry> {
    RUST_FEATURES
        .iter()
        .filter(|entry| {
            entry.since <= version
                && entry
                    .edition_required
                    .is_none_or(|required| required <= edition)
        })
        .collect()
}

/// Checks whether `feature_id` is compatible with the target `version` and `edition`.
#[must_use]
pub fn check_feature_compat(
    feature_id: &str,
    version: RustVersion,
    edition: Edition,
) -> FeatureCompatStatus {
    let Some(entry) = RUST_FEATURES.iter().find(|item| item.id == feature_id) else {
        return FeatureCompatStatus::UnknownFeature;
    };
    let rustc_ok = version >= entry.since;
    let edition_ok = entry
        .edition_required
        .is_none_or(|required| edition >= required);

    match (rustc_ok, edition_ok, entry.edition_required) {
        (true, true, _) => FeatureCompatStatus::Available,
        (false, true, _) => FeatureCompatStatus::NeedsNewerRustc {
            required: entry.since,
            current: version,
        },
        (true, false, Some(required_edition)) => FeatureCompatStatus::NeedsEdition {
            required: required_edition,
            current: edition,
        },
        (false, false, Some(required_edition)) => FeatureCompatStatus::NeedsBoth {
            required_rustc: entry.since,
            current_rustc: version,
            required_edition,
            current_edition: edition,
        },
        (true, false, None) | (false, false, None) => FeatureCompatStatus::NeedsNewerRustc {
            required: entry.since,
            current: version,
        },
    }
}

/// Returns migration recipes newly unlocked when upgrading from `from_version` to `(to_version, to_edition)`.
#[must_use]
pub fn migration_recipes(
    from_version: RustVersion,
    to_version: RustVersion,
    to_edition: Edition,
) -> Vec<&'static MigrationRecipe> {
    MIGRATION_RECIPES
        .iter()
        .filter(|recipe| {
            recipe.min_rustc > from_version
                && recipe.min_rustc <= to_version
                && recipe
                    .edition_required
                    .is_none_or(|required| required <= to_edition)
        })
        .collect()
}

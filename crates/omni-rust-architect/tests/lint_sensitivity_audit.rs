//! Gate G3 / H3 sensitivity audit for Design-as-Lints (`OR001`–`OR010`),
//! 8-axis ADR router tests, playbook queries, and suppression semantics.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::PathBuf;

use omni_rust_architect::{
    all_playbooks, evaluate, lint_cargo_toml, lint_source, lint_workspace, lookup_playbook,
    summarize_findings,
};
use omni_rust_core::schema::{
    ConstraintVector8, Edition, ExecutionMode, ExtensionAxis, Hotness, LifecycleComplexity,
    OwnershipGraph, RepetitionCost, RustVersion, SharingPattern, TrustBoundary, VerificationTier,
};
use serde::Serialize;

enum FixtureKind {
    Rust {
        file: &'static str,
        crate_name: &'static str,
        msrv: RustVersion,
        edition: Edition,
        src: &'static str,
    },
    CargoToml {
        file: &'static str,
        crate_name: &'static str,
        src: &'static str,
    },
}

struct RuleFixturePair {
    rule_id: &'static str,
    description: &'static str,
    defect: FixtureKind,
    clean: FixtureKind,
}

#[derive(Serialize)]
struct RuleAuditResult {
    rule_id: &'static str,
    description: &'static str,
    defect_detected: bool,
    defect_finding_count: usize,
    clean_false_positive: bool,
    clean_finding_count: usize,
}

#[derive(Serialize)]
struct G3EvidenceReport {
    gate: &'static str,
    total_rules: usize,
    true_positives: usize,
    false_positives: usize,
    tpr: f64,
    fpr: f64,
    suppression_verified: bool,
    router_profiles_verified: usize,
    playbooks_count: usize,
    workspace_dogfood_active_errors: usize,
    workspace_dogfood_active_warns: usize,
    rules: Vec<RuleAuditResult>,
}

fn run_fixture(kind: &FixtureKind) -> Vec<omni_rust_core::schema::ArchLintFindingV1> {
    match kind {
        FixtureKind::Rust {
            file,
            crate_name,
            msrv,
            edition,
            src,
        } => lint_source(file, src, crate_name, *msrv, *edition),
        FixtureKind::CargoToml {
            file,
            crate_name,
            src,
        } => lint_cargo_toml(file, src, crate_name),
    }
}

fn build_fixtures() -> Vec<RuleFixturePair> {
    let r188 = RustVersion::new(1, 88, 0);
    let r175 = RustVersion::new(1, 75, 0);
    vec![
        RuleFixturePair {
            rule_id: "OR001",
            description: "Blocking call or synchronous Mutex::lock inside async context",
            defect: FixtureKind::Rust {
                file: "crates/app/src/net.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::sync::Mutex;
pub async fn handle(mu: &Mutex<u32>) -> u32 {
    let _data = std::fs::read_to_string("cfg.toml");
    std::thread::sleep(std::time::Duration::from_millis(5));
    let guard = mu.lock();
    if let Ok(g) = guard { *g } else { 0 }
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/net.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub async fn handle(mu: &tokio::sync::Mutex<u32>) -> u32 {
    let _ = tokio::task::spawn_blocking(|| std::fs::read_to_string("cfg.toml")).await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let guard = mu.lock().await;
    *guard
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR002",
            description: "LinkedList usage in types, paths, or imports",
            defect: FixtureKind::Rust {
                file: "crates/app/src/queue.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::collections::LinkedList;
pub fn make_queue() -> LinkedList<u32> {
    LinkedList::new()
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/queue.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::collections::VecDeque;
pub fn make_queue() -> VecDeque<u32> {
    VecDeque::with_capacity(16)
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR003",
            description: "Unbounded channel constructors lacking backpressure",
            defect: FixtureKind::Rust {
                file: "crates/app/src/bus.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub fn start_bus() {
    let (_tx1, _rx1) = tokio::sync::mpsc::unbounded_channel::<u32>();
    let (_tx2, _rx2) = crossbeam_channel::unbounded::<u32>();
    let (_tx3, _rx3) = std::sync::mpsc::channel::<u32>();
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/bus.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub fn start_bus() {
    let (_tx1, _rx1) = tokio::sync::mpsc::channel::<u32>(64);
    let (_tx2, _rx2) = std::sync::mpsc::sync_channel::<u32>(64);
    let (_tx3, _rx3) = crossbeam_channel::bounded::<u32>(64);
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR004",
            description: "Excessive .clone() or Rc<RefCell<_>> / Arc<Mutex<_>> in hot paths",
            defect: FixtureKind::Rust {
                file: "crates/app/src/pipeline.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::cell::RefCell;
use std::rc::Rc;

// omni-rust:hot-path
pub fn step_hot(s: &String, _cache: Rc<RefCell<u32>>) -> usize {
    let a = s.clone();
    let b = s.clone();
    let c = s.clone();
    a.len() + b.len() + c.len()
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/pipeline.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::sync::{Arc, Mutex};

// Cold configuration setup is not flagged.
pub fn init_config(s: &String, _state: Arc<Mutex<u32>>) -> usize {
    let a = s.clone();
    let b = s.clone();
    let c = s.clone();
    a.len() + b.len() + c.len()
}

// omni-rust:hot-path
pub fn step_hot(s: &str) -> usize {
    s.len()
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR005",
            description: "unsafe block/fn/impl outside declared quarantine crates",
            defect: FixtureKind::Rust {
                file: "crates/app/src/raw.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub unsafe fn touch(ptr: *const u8) -> u8 {
    unsafe { *ptr }
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/ffi-quarantine/src/raw.rs",
                crate_name: "ffi-quarantine",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub unsafe fn touch(ptr: *const u8) -> u8 {
    unsafe { *ptr }
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR006",
            description: ".unwrap()/.expect()/panic!() in non-test production code",
            defect: FixtureKind::Rust {
                file: "crates/app/src/parse.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub fn parse_port(raw: &str) -> u16 {
    let v = raw.parse::<u16>().unwrap();
    if v == 0 {
        panic!("zero port");
    }
    raw.parse::<u16>().expect("valid port")
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/parse.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub fn parse_port(raw: &str) -> Result<u16, String> {
    let v = raw.parse::<u16>().map_err(|e| e.to_string())?;
    if v == 0 {
        return Err("zero port".to_owned());
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        let p = parse_port("8080").unwrap();
        assert_eq!(p, 8080);
    }
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR007",
            description: "Direct ambient I/O or SystemTime::now inside *-core crates",
            defect: FixtureKind::Rust {
                file: "crates/demo-core/src/engine.rs",
                crate_name: "demo-core",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::time::SystemTime;
pub fn stamp() -> Result<String, std::io::Error> {
    let _now = SystemTime::now();
    std::fs::read_to_string("state.json")
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/demo-core/src/engine.rs",
                crate_name: "demo-core",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub trait Clock { fn now_ns(&self) -> u64; }
pub fn stamp(clock: &dyn Clock, payload: &str) -> (u64, usize) {
    (clock.now_ns(), payload.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_fixture() {
        let _ = std::fs::metadata(".");
    }
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR008",
            description: "MSRV/Edition feature incompatibility via version catalog",
            defect: FixtureKind::Rust {
                file: "crates/app/src/compat.rs",
                crate_name: "app",
                msrv: r175,
                edition: Edition::E2021,
                src: r#"
use std::sync::LazyLock;

static TABLE: LazyLock<u32> = LazyLock::new(|| 42);

#[expect(dead_code)]
#[unsafe(no_mangle)]
pub fn check(a: Option<u32>, b: Option<u32>) -> u32 {
    if let Some(x) = a && let Some(y) = b {
        x + y + *TABLE
    } else {
        0
    }
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/compat.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
use std::sync::LazyLock;

static TABLE: LazyLock<u32> = LazyLock::new(|| 42);

#[expect(dead_code)]
#[unsafe(no_mangle)]
pub fn check(a: Option<u32>, b: Option<u32>) -> u32 {
    if let Some(x) = a && let Some(y) = b {
        x + y + *TABLE
    } else {
        0
    }
}
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR009",
            description: "4-Ring layering violation in *-core Cargo.toml",
            defect: FixtureKind::CargoToml {
                file: "crates/demo-core/Cargo.toml",
                crate_name: "demo-core",
                src: r#"
[package]
name = "demo-core"
version = "0.1.0"

[dependencies]
tokio = "1"
reqwest = "0.12"
demo-adapter = { path = "../demo-adapter" }
"#,
            },
            clean: FixtureKind::CargoToml {
                file: "crates/demo-core/Cargo.toml",
                crate_name: "demo-core",
                src: r#"
[package]
name = "demo-core"
version = "0.1.0"

[dependencies]
serde = "1"
thiserror = "2"

[dev-dependencies]
tokio = "1"
"#,
            },
        },
        RuleFixturePair {
            rule_id: "OR010",
            description: "Large unboxed enum variant or wasted struct alignment padding",
            defect: FixtureKind::Rust {
                file: "crates/app/src/layout.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub enum Packet {
    Ping,
    Blob([u8; 512]),
}

#[repr(C)]
pub struct PaddedRecord {
    pub a: u8,
    pub b: u64,
    pub c: u8,
    pub d: u64,
}
"#,
            },
            clean: FixtureKind::Rust {
                file: "crates/app/src/layout.rs",
                crate_name: "app",
                msrv: r188,
                edition: Edition::E2024,
                src: r#"
pub enum Packet {
    Ping,
    Blob(Box<[u8; 512]>),
}

#[repr(C)]
pub struct PackedRecord {
    pub b: u64,
    pub d: u64,
    pub a: u8,
    pub c: u8,
}
"#,
            },
        },
    ]
}

#[test]
fn gate_g3_lint_sensitivity_10_tp_0_fp() {
    let fixtures = build_fixtures();
    assert_eq!(fixtures.len(), 10);

    let mut true_positives = 0usize;
    let mut false_positives = 0usize;
    let mut results = Vec::with_capacity(fixtures.len());

    for pair in &fixtures {
        let defect_findings = run_fixture(&pair.defect);
        let defect_hits = defect_findings
            .iter()
            .filter(|f| f.rule_id == pair.rule_id && !f.suppressed)
            .count();
        let defect_detected = defect_hits > 0;
        if defect_detected {
            true_positives += 1;
        }

        let clean_findings = run_fixture(&pair.clean);
        let clean_hits = clean_findings.iter().filter(|f| !f.suppressed).count();
        let clean_false_positive = clean_hits > 0;
        if clean_false_positive {
            false_positives += 1;
        }

        assert!(
            defect_detected,
            "rule {} failed to detect planted defect; findings={defect_findings:?}",
            pair.rule_id
        );
        assert!(
            !clean_false_positive,
            "rule {} produced false positive(s) on clean counterpart; findings={clean_findings:?}",
            pair.rule_id
        );

        results.push(RuleAuditResult {
            rule_id: pair.rule_id,
            description: pair.description,
            defect_detected,
            defect_finding_count: defect_hits,
            clean_false_positive,
            clean_finding_count: clean_hits,
        });
    }

    // Verify `// omni-rust:allow(OR003)` suppression (inline and preceding-line).
    let suppressed_src = r#"
pub fn bus() {
    // omni-rust:allow(OR003) -- bounded upstream by semaphore
    let (_tx1, _rx1) = tokio::sync::mpsc::unbounded_channel::<u8>();
    let (_tx2, _rx2) = crossbeam_channel::unbounded::<u8>(); // omni-rust:allow(OR003)
}
"#;
    let sup_findings = lint_source(
        "crates/app/src/bus.rs",
        suppressed_src,
        "app",
        RustVersion::new(1, 88, 0),
        Edition::E2024,
    );
    let sup_summary = summarize_findings(&sup_findings);
    assert_eq!(sup_summary.active_warns, 0);
    assert_eq!(sup_summary.suppressed_count, 2);
    assert!(
        sup_findings
            .iter()
            .all(|f| f.suppressed && f.rule_id == "OR003")
    );

    // Verify router across multiple constraint profiles.
    let dod_hot = ConstraintVector8 {
        extension_axis: ExtensionAxis::FixedVariantsManyOps,
        ownership_graph: OwnershipGraph::CyclicOrSharedGraph,
        hotness: Hotness::HotPath,
        sharing_pattern: SharingPattern::PureTransform,
        trust_boundary: TrustBoundary::UntrustedExternal,
        execution_mode: ExecutionMode::CpuBound,
        lifecycle: LifecycleComplexity::CompileTimeOrder,
        repetition: RepetitionCost::SyntaxOrSchemaBoilerplate,
    };
    let adr_dod = evaluate(&dod_hot, RustVersion::new(1, 88, 0), Edition::E2024);
    assert_eq!(adr_dod.recommended_verifier_tier, VerificationTier::L3);
    assert!(adr_dod.synergy_chains.iter().any(|s| s.id == 1));
    assert!(adr_dod.synergy_chains.iter().any(|s| s.id == 2));
    assert!(adr_dod.synergy_chains.iter().any(|s| s.id == 4));
    assert!(adr_dod.synergy_chains.iter().any(|s| s.id == 5));
    // Anti-synergies 1, 3, 4, 5 all apply to this hostile constraint vector.
    for expected_id in [1u8, 3, 4, 5] {
        assert!(
            adr_dod
                .anti_synergy_warnings
                .iter()
                .any(|a| a.id == expected_id),
            "expected anti-synergy #{expected_id}"
        );
    }
    assert_eq!(adr_dod.falsification_matrix.len(), 2);
    assert!(!adr_dod.falsification_matrix[0].rejected);
    assert!(adr_dod.falsification_matrix[1].rejected);
    assert!(adr_dod.falsification_matrix[1].rejection_reason.is_some());
    assert!(
        adr_dod
            .workspace_ring_guidance
            .iter()
            .any(|l| l.contains("LazyLock"))
    );

    let async_multi = ConstraintVector8 {
        extension_axis: ExtensionAxis::OpenTypesFixedOps,
        ownership_graph: OwnershipGraph::TreeOrDag,
        hotness: Hotness::ColdPath,
        sharing_pattern: SharingPattern::MultiWriter,
        trust_boundary: TrustBoundary::ValidatedInternal,
        execution_mode: ExecutionMode::IoBound,
        lifecycle: LifecycleComplexity::RuntimeProtocolEvents,
        repetition: RepetitionCost::BehaviorAbstraction,
    };
    let adr_async = evaluate(&async_multi, RustVersion::new(1, 74, 0), Edition::E2021);
    assert_eq!(adr_async.recommended_verifier_tier, VerificationTier::L2);
    assert!(adr_async.synergy_chains.iter().any(|s| s.id == 3));
    assert!(adr_async.anti_synergy_warnings.iter().any(|a| a.id == 2));
    assert_eq!(adr_async.falsification_matrix.len(), 2);
    assert!(
        adr_async
            .workspace_ring_guidance
            .iter()
            .any(|l| l.contains("AFIT requires Rust 1.75+"))
    );
    assert!(
        !adr_async
            .workspace_ring_guidance
            .iter()
            .any(|l| l.contains("let chains (&&) are available"))
    );

    let hard_rt = ConstraintVector8 {
        extension_axis: ExtensionAxis::FixedVariantsManyOps,
        ownership_graph: OwnershipGraph::TreeOrDag,
        hotness: Hotness::HotPath,
        sharing_pattern: SharingPattern::ReadMostly,
        trust_boundary: TrustBoundary::ValidatedInternal,
        execution_mode: ExecutionMode::HardRealTime,
        lifecycle: LifecycleComplexity::CompileTimeOrder,
        repetition: RepetitionCost::BehaviorAbstraction,
    };
    let adr_rt = evaluate(&hard_rt, RustVersion::new(1, 88, 0), Edition::E2024);
    assert_eq!(adr_rt.recommended_verifier_tier, VerificationTier::L3);
    assert!(adr_rt.anti_synergy_warnings.is_empty());

    // Verify all 10 playbooks are queryable and version-annotated.
    let playbooks = all_playbooks();
    assert_eq!(playbooks.len(), 10);
    for topic in [
        "oop-to-rust",
        "fp-to-rust",
        "dod-hardware",
        "metaprogramming-ladder",
        "cache-aware-dsa",
        "four-ring-workspace",
        "synergy-chains",
        "anti-synergies",
        "migration-rea-rust-anything",
        "upstream-ai-policy-2026",
    ] {
        let hits = lookup_playbook(topic, RustVersion::new(1, 88, 0), Edition::E2024);
        assert_eq!(hits.len(), 1, "expected 1 playbook for topic '{topic}'");
        assert!(!hits[0].version_notes.is_empty());
    }

    // Dogfood lint_workspace over this repository (omni-rust-architect + omni-rust-core + omni-rust-ports).
    let ws_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .to_path_buf();
    let ws_findings = lint_workspace(&ws_root).expect("lint_workspace should succeed");
    let omni_rust_arch_findings: Vec<_> = ws_findings
        .iter()
        .filter(|f| f.file.starts_with("crates/omni-rust-architect/"))
        .cloned()
        .collect();
    let dogfood_summary = summarize_findings(&omni_rust_arch_findings);
    assert_eq!(
        dogfood_summary.active_errors, 0,
        "omni-rust-architect must pass its own linter with 0 errors: {omni_rust_arch_findings:?}"
    );
    assert_eq!(
        dogfood_summary.active_warns, 0,
        "omni-rust-architect must pass its own linter with 0 warns: {omni_rust_arch_findings:?}"
    );

    let report = G3EvidenceReport {
        gate: "G3_H3_lint_sensitivity",
        total_rules: fixtures.len(),
        true_positives,
        false_positives,
        tpr: true_positives as f64 / fixtures.len() as f64,
        fpr: false_positives as f64 / fixtures.len() as f64,
        suppression_verified: true,
        router_profiles_verified: 3,
        playbooks_count: playbooks.len(),
        workspace_dogfood_active_errors: dogfood_summary.active_errors,
        workspace_dogfood_active_warns: dogfood_summary.active_warns,
        rules: results,
    };

    let evidence_path = ws_root.join("docs/audit/evidence/g3_lint_sensitivity.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).expect("create evidence dir");
    }
    let json = serde_json::to_string_pretty(&report).expect("serialize G3 evidence");
    fs::write(&evidence_path, format!("{json}\n")).expect("write G3 evidence");
}

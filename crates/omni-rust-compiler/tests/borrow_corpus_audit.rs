//! Gate G2 / H2 integration audit:
//! - 12 real distinct Rust borrow/lifetime errors compiled via `omni-rust-up`-resolved `rustc`
//! - 12/12 parsed into `BorrowLoanGraphV1` + non-`.clone()` repair ranked ahead of `CloneFallback`
//! - Speculative overlay evaluation (`structural` beats `.clone()`, original workspace untouched)
//! - Live `rustc --emit=mir` inspection for branch + heap allocation
//! - Live `size_of`/`align_of`/`offset_of!` layout probe (padded 24B/14B vs packed 16B/6B)
//! - Reverse-BFS `plan_impact` against the real `omni-rust` workspace
//! - CAL ring graceful degradation (Ring 3 -> Ring 2 -> Ring 1)

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use omni_rust_borrow::{extract_borrow_loan_graphs, parse_rustc_json_diagnostics, rank_repairs};
use omni_rust_compiler::cal::{ActiveCalRing, inspect_mir_file, select_cal_ring};
use omni_rust_compiler::impact::plan_impact;
use omni_rust_compiler::layout::inspect_type_layouts;
use omni_rust_compiler::speculate::{PatchProposal, speculate_patches};
use omni_rust_core::schema::{Edition, RepairStrategy};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::resolve_for_workspace;
use serde_json::{Value, json};

struct BorrowCase {
    id: &'static str,
    expected_code: &'static str,
    source: &'static str,
}

const BORROW_CASES: &[BorrowCase] = &[
    BorrowCase {
        id: "e0382_string_move",
        expected_code: "E0382",
        source: r#"
fn consume(s: String) -> usize { s.len() }
pub fn case_fn() -> usize {
    let s = String::from("hello");
    let _ = consume(s);
    s.len()
}
"#,
    },
    BorrowCase {
        id: "e0382_vec_into_iter",
        expected_code: "E0382",
        source: r#"
pub fn case_fn() -> usize {
    let items = vec![1_i32, 2, 3];
    let mut sum = 0;
    for x in items {
        sum += x;
    }
    sum as usize + items.len()
}
"#,
    },
    BorrowCase {
        id: "e0499_double_mut_scalar",
        expected_code: "E0499",
        source: r#"
pub fn case_fn(x: &mut i32) -> i32 {
    let a = &mut *x;
    let b = &mut *x;
    *a += 1;
    *b += 2;
    *a + *b
}
"#,
    },
    BorrowCase {
        id: "e0499_double_mut_vec",
        expected_code: "E0499",
        source: r#"
pub fn case_fn(v: &mut Vec<i32>) {
    let r1 = &mut *v;
    let r2 = &mut *v;
    r1.push(1);
    r2.push(2);
    r1.push(3);
}
"#,
    },
    BorrowCase {
        id: "e0502_shared_then_mut_vec",
        expected_code: "E0502",
        source: r#"
pub fn case_fn(data: &mut Vec<i32>) -> i32 {
    let first = &data[0];
    data.push(42);
    *first
}
"#,
    },
    BorrowCase {
        id: "e0502_shared_then_mut_struct",
        expected_code: "E0502",
        source: r#"
pub struct State { pub count: u32 }
impl State { pub fn inc(&mut self) { self.count += 1; } }
pub fn case_fn(state: &mut State) -> u32 {
    let snap = &*state;
    state.inc();
    snap.count
}
"#,
    },
    BorrowCase {
        id: "e0505_move_while_borrowed",
        expected_code: "E0505",
        source: r#"
pub fn case_fn() -> usize {
    let buf = String::from("abc");
    let r = &buf;
    let moved = buf;
    moved.len() + r.len()
}
"#,
    },
    BorrowCase {
        id: "e0506_assign_while_borrowed",
        expected_code: "E0506",
        source: r#"
pub fn case_fn() -> i32 {
    let mut x = 1_i32;
    let r = &x;
    x = 2;
    *r
}
"#,
    },
    BorrowCase {
        id: "e0507_move_out_of_shared_ref",
        expected_code: "E0507",
        source: r#"
pub struct Holder { pub name: String }
pub fn case_fn(h: &Holder) -> String {
    h.name
}
"#,
    },
    BorrowCase {
        id: "e0515_return_local_ref",
        expected_code: "E0515",
        source: r#"
pub fn case_fn<'a>() -> &'a String {
    let local = String::from("temp");
    &local
}
"#,
    },
    BorrowCase {
        id: "e0597_short_lived_borrow",
        expected_code: "E0597",
        source: r#"
pub fn case_fn() -> usize {
    let r: &String;
    {
        let local = String::from("short");
        r = &local;
    }
    r.len()
}
"#,
    },
    BorrowCase {
        id: "e0106_missing_lifetime",
        expected_code: "E0106",
        source: r#"
pub fn case_fn(a: &str, b: &str) -> &str {
    if a.len() >= b.len() { a } else { b }
}
"#,
    },
];

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn merge_evidence(key: &str, value: Value) {
    let ws = workspace_root();
    let evidence_path = ws.join("docs/audit/evidence/g2_borrow_lsp.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }

    let lock_path = std::env::temp_dir().join("omni-rust_g2_evidence.lock");
    let deadline = Instant::now() + Duration::from_secs(15);
    let _lock_file = loop {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(file) => break file,
            Err(_) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(err) => panic!(
                "failed acquiring evidence lock {}: {err}",
                lock_path.display()
            ),
        }
    };
    struct LockGuard(PathBuf);
    impl Drop for LockGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = LockGuard(lock_path);

    let mut root_obj = fs::read_to_string(&evidence_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    root_obj.insert("gate".to_owned(), json!("G2/H2"));
    root_obj.insert(key.to_owned(), value);

    let tmp_path = evidence_path.with_extension(format!("json.tmp.{}", std::process::id()));
    let serialized = serde_json::to_string_pretty(&Value::Object(root_obj)).unwrap();
    fs::write(&tmp_path, serialized).unwrap();
    fs::rename(&tmp_path, &evidence_path).unwrap();
}

#[test]
fn gate_g2_borrow_corpus_speculate_mir_layout_impact_and_cal() {
    let ws = workspace_root();
    let resolved = resolve_for_workspace(&ws, None).unwrap();
    let runner = OsProcessRunner::new();
    let tmp = tempfile::tempdir().unwrap();

    // 1. 12 real distinct borrow/lifetime error cases via resolved rustc.
    let mut case_results = Vec::new();
    let mut parsed_count = 0usize;
    let mut structural_ahead_count = 0usize;

    for case in BORROW_CASES {
        let src_path = tmp.path().join(format!("{}.rs", case.id));
        let out_path = tmp.path().join(format!("{}.rlib", case.id));
        fs::write(&src_path, case.source).unwrap();

        let mut spec = CommandSpec::new(
            resolved.rustc_path.to_string_lossy().into_owned(),
            [
                "--edition".to_owned(),
                "2021".to_owned(),
                "--crate-type=lib".to_owned(),
                "--error-format=json".to_owned(),
                "-o".to_owned(),
                out_path.display().to_string(),
                src_path.display().to_string(),
            ],
        );
        spec.env_set = resolved
            .env_overrides
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        spec.timeout_ms = 30_000;
        let out = runner.run(&spec).unwrap();
        assert!(!out.success(), "case {} unexpectedly compiled!", case.id);

        let stderr = out.stderr_lossy();
        let diags = parse_rustc_json_diagnostics(&stderr);
        let graphs = extract_borrow_loan_graphs(&diags);
        let matching_graph = graphs
            .iter()
            .find(|g| g.error_code == case.expected_code)
            .unwrap_or_else(|| {
                panic!(
                    "case {} did not produce expected {} graph (got codes: {:?})\nstderr:\n{}",
                    case.id,
                    case.expected_code,
                    graphs.iter().map(|g| &g.error_code).collect::<Vec<_>>(),
                    stderr
                )
            });

        parsed_count += 1;
        let ranked = rank_repairs(matching_graph, Some(case.source));
        assert!(
            ranked.len() >= 2,
            "case {} should yield >=2 ranked repairs",
            case.id
        );
        let clone_pos = ranked
            .iter()
            .position(|c| c.strategy == RepairStrategy::CloneFallback)
            .expect("CloneFallback must be present");
        let structural_ahead = clone_pos > 0
            && !ranked[0].idiom_penalty
            && ranked[0].idiom_cost < ranked[clone_pos].idiom_cost;
        if structural_ahead {
            structural_ahead_count += 1;
        }

        case_results.push(json!({
            "id": case.id,
            "expected_code": case.expected_code,
            "observed_code": matching_graph.error_code,
            "primary_binding": matching_graph.primary_binding,
            "loan_events": matching_graph.loans.len(),
            "top_repair_strategy": format!("{:?}", ranked[0].strategy),
            "top_repair_cost": ranked[0].idiom_cost,
            "clone_fallback_cost": ranked[clone_pos].idiom_cost,
            "structural_ranked_ahead_of_clone": structural_ahead,
            "has_synthesized_patch": ranked.iter().any(|c| c.patched_source.is_some()),
        }));
    }

    assert_eq!(parsed_count, 12);
    assert!(
        structural_ahead_count * 100 >= parsed_count * 80,
        "structural repairs must beat CloneFallback on >=80% (got {structural_ahead_count}/{parsed_count})"
    );
    assert_eq!(structural_ahead_count, 12);

    // 2. Speculative patch overlay test (bad vs .clone() vs structural repair).
    let spec_ws = tempfile::tempdir().unwrap();
    fs::create_dir_all(spec_ws.path().join("src")).unwrap();
    fs::write(
        spec_ws.path().join("Cargo.toml"),
        "[package]\nname = \"spec_demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let original_lib = r#"fn measure(s: String) -> usize {
    s.len()
}

pub fn run() -> usize {
    let text = String::from("omni-rust");
    let a = measure(text);
    a + text.len()
}
"#;
    let lib_path = spec_ws.path().join("src/lib.rs");
    fs::write(&lib_path, original_lib).unwrap();

    let proposals = vec![
        PatchProposal {
            id: "bad_patch".to_owned(),
            description: "Still moves text before reuse".to_owned(),
            rel_path: "src/lib.rs".to_owned(),
            new_content: original_lib.replace("omni-rust", "still-broken"),
        },
        PatchProposal {
            id: "clone_patch".to_owned(),
            description: "Workaround using .clone()".to_owned(),
            rel_path: "src/lib.rs".to_owned(),
            new_content: r#"fn measure(s: String) -> usize {
    s.len()
}

pub fn run() -> usize {
    let text = String::from("omni-rust");
    let a = measure(text.clone());
    a + text.len()
}
"#
            .to_owned(),
        },
        PatchProposal {
            id: "structural_patch".to_owned(),
            description: "Borrow &str instead of taking ownership".to_owned(),
            rel_path: "src/lib.rs".to_owned(),
            new_content: r#"fn measure(s: &str) -> usize {
    s.len()
}

pub fn run() -> usize {
    let text = String::from("omni-rust");
    let a = measure(&text);
    a + text.len()
}
"#
            .to_owned(),
        },
    ];

    let spec_report = speculate_patches(spec_ws.path(), &proposals, None).unwrap();
    assert_eq!(spec_report.winner_id.as_deref(), Some("structural_patch"));
    assert_eq!(
        fs::read_to_string(&lib_path).unwrap(),
        original_lib,
        "speculate_patches must leave original workspace byte-exact untouched"
    );
    assert!(
        !spec_ws.path().join("target").exists(),
        "speculate_patches must not create target/ inside original workspace"
    );

    let bad = spec_report
        .candidates
        .iter()
        .find(|c| c.id == "bad_patch")
        .unwrap();
    let cloned = spec_report
        .candidates
        .iter()
        .find(|c| c.id == "clone_patch")
        .unwrap();
    let structural = spec_report
        .candidates
        .iter()
        .find(|c| c.id == "structural_patch")
        .unwrap();
    assert!(!bad.passed && bad.error_count > 0);
    assert!(cloned.passed && cloned.clone_penalty);
    assert!(structural.passed && !structural.clone_penalty);

    // 3. Live textual MIR inspection with branch + Vec/Box heap allocation.
    let mir_rs = tmp.path().join("mir_sample.rs");
    fs::write(
        &mir_rs,
        r#"
pub fn branch_and_alloc(flag: bool, n: usize) -> usize {
    if flag {
        let b = Box::new(n);
        let mut v = Vec::with_capacity(*b);
        v.push(n);
        v.len()
    } else {
        0
    }
}
"#,
    )
    .unwrap();
    let mir_summaries = inspect_mir_file(&mir_rs, Edition::E2021, None).unwrap();
    let mir_fn = mir_summaries
        .iter()
        .find(|f| f.name == "branch_and_alloc")
        .unwrap_or_else(|| {
            panic!(
                "expected branch_and_alloc in MIR summaries, got: {:?}",
                mir_summaries.iter().map(|m| &m.name).collect::<Vec<_>>()
            )
        });
    assert!(mir_fn.basic_blocks >= 3);
    assert!(mir_fn.branches >= 1);
    assert!(mir_fn.drop_edges >= 1);
    assert!(
        !mir_fn.alloc_sites.is_empty(),
        "expected allocation marker in MIR for Box/Vec, got calls={:?}",
        mir_fn.calls
    );

    // 4. Exact layout probe: padded #[repr(C)] vs packed #[repr(C)].
    let layout_src = r#"
#[repr(C)]
pub struct Padded {
    pub a: u8,
    pub b: u64,
    pub c: u8,
}

#[repr(C)]
pub struct Packed {
    pub b: u64,
    pub a: u8,
    pub c: u8,
}
"#;
    let layouts = inspect_type_layouts(layout_src, &["Padded", "Packed"], Edition::E2021).unwrap();
    assert_eq!(layouts.len(), 2);
    let padded = &layouts[0];
    let packed = &layouts[1];
    assert_eq!(padded.type_name, "Padded");
    assert_eq!(padded.total_size_bytes, 24);
    assert_eq!(padded.align_bytes, 8);
    assert_eq!(padded.padding_bytes, 14);
    assert_eq!(padded.fields[0].offset_bytes, 0);
    assert_eq!(padded.fields[1].offset_bytes, 8);
    assert_eq!(padded.fields[2].offset_bytes, 16);

    assert_eq!(packed.type_name, "Packed");
    assert_eq!(packed.total_size_bytes, 16);
    assert_eq!(packed.align_bytes, 8);
    assert_eq!(packed.padding_bytes, 6);
    assert_eq!(packed.fields[0].offset_bytes, 0);
    assert_eq!(packed.fields[1].offset_bytes, 8);
    assert_eq!(packed.fields[2].offset_bytes, 9);

    // 5. Reverse-BFS impact plan against real omni-rust workspace.
    let impact = plan_impact(&ws, &["crates/omni-rust-borrow/src/lib.rs".to_owned()]).unwrap();
    for expected in [
        "omni-rust-borrow",
        "omni-rust-compiler",
        "omni-rust-verify",
        "omni-rust-protocol",
        "omni-rust-cli",
    ] {
        assert!(
            impact.impacted_crates.iter().any(|c| c == expected),
            "expected {expected} in impacted_crates: {:?}",
            impact.impacted_crates
        );
    }
    for skipped in [
        "omni-rust-core",
        "omni-rust-ports",
        "omni-rust-architect",
        "omni-rust-dst",
        "omni-rust-silicon",
    ] {
        assert!(
            !impact.impacted_crates.iter().any(|c| c == skipped),
            "did not expect {skipped} in impacted_crates: {:?}",
            impact.impacted_crates
        );
    }
    assert!(impact.nextest_command.starts_with("cargo nextest run "));

    // 6. CAL ring graceful degradation check.
    let (r3_to_r2, r3_r2_reason) = select_cal_ring(ActiveCalRing::Ring3PrivateShim, false, true);
    let (r3_to_r1, r3_r1_reason) = select_cal_ring(ActiveCalRing::Ring3PrivateShim, false, false);
    assert_eq!(r3_to_r2, ActiveCalRing::Ring2RustcPublicMir);
    assert!(r3_r2_reason.is_some());
    assert_eq!(r3_to_r1, ActiveCalRing::Ring1StableSurface);
    assert!(r3_r1_reason.is_some());

    merge_evidence(
        "compiler_cal_audit",
        json!({
            "toolchain_used": resolved.toolchain_name,
            "rustc_version": resolved.rustc_version_string,
            "borrow_corpus": {
                "total_cases": BORROW_CASES.len(),
                "parsed_graphs": parsed_count,
                "structural_ahead_of_clone": structural_ahead_count,
                "structural_ahead_ratio": structural_ahead_count as f64 / BORROW_CASES.len() as f64,
                "cases": case_results,
            },
            "speculate": {
                "winner_id": spec_report.winner_id,
                "original_workspace_unmodified": true,
                "candidates": spec_report.candidates.iter().map(|c| json!({
                    "id": c.id,
                    "passed": c.passed,
                    "error_count": c.error_count,
                    "warning_count": c.warning_count,
                    "clone_penalty": c.clone_penalty,
                    "compile_ms": c.compile_ms,
                })).collect::<Vec<_>>(),
            },
            "mir_inspection": mir_fn,
            "type_layouts": layouts,
            "impact_plan": impact,
            "cal_degradation": {
                "ring3_without_shim_with_public_mir": r3_to_r2.as_str(),
                "ring3_to_ring2_reason": r3_r2_reason,
                "ring3_without_shim_without_public_mir": r3_to_r1.as_str(),
                "ring3_to_ring1_reason": r3_r1_reason,
            }
        }),
    );

    // Quick sanity check that evidence file exists and is valid JSON.
    let ev = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("docs/audit/evidence/g2_borrow_lsp.json");
    let raw = fs::read_to_string(ev).unwrap();
    let _: Value = serde_json::from_str(&raw).unwrap();
}

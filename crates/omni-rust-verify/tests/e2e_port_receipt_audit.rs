//! End-to-end Gate G6 / H6 audit test for `omni-rust-verify`:
//! - Live `rust-anything 5.1.1` selftest integrity oracle (planted bugs caught, valid port passes)
//! - REA-compatible static branch extraction on reference Python module + `llvm-objdump` binary inspection
//! - Multi-function Python-vs-Rust differential parity check (clean 100% PASS, mutated boundary bug FAIL)
//! - Verification ladder `L0`-`L3` truthful capability reporting (`SkippedToolMissing` for absent tools)
//! - W3C VC v2.0 Ed25519 + BLAKE3 receipt signing, offline verification, and 1-byte tamper rejection
//! - Writes measured evidence to `docs/audit/evidence/g6_port_receipt.json`

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use omni_rust_core::schema::{TierCheckResultV1, TierCheckStatus, VerificationTier};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::resolve_for_workspace;
use omni_rust_verify::ladder::run_verification_ladder;
use omni_rust_verify::port_oracle::{
    BranchKind, extract_static_branches, run_js_or_python_parity_check,
    run_rust_anything_selftest_with_only,
};
use omni_rust_verify::receipt_builder::{
    _debug_flip_hex_byte, build_and_sign_receipt, is_receipt_tamper_error, read_receipt_counts,
    verify_receipt_offline,
};
use serde_json::{Value, json};

const PYTHON_REF_SRC: &str = r#"import json
import sys

def round_half_even_div(num, den):
    if den <= 0:
        raise ValueError("denominator must be positive")
    q, r = divmod(num, den)
    twice_r = r * 2
    if twice_r > den:
        return q + 1
    elif twice_r == den and (q % 2) == 1:
        return q + 1
    return q

def discount_bps(subtotal, tier):
    if tier == "gold" and subtotal >= 10000:
        return 1500
    elif tier == "gold":
        return 1000
    elif tier == "silver" and subtotal >= 5000:
        return 750
    elif subtotal >= 25000:
        return 500
    return 0

def compute_invoice(vec):
    qty = int(vec["qty"])
    unit_cents = int(vec["unit_cents"])
    tax_bps = int(vec["tax_bps"])
    tier = str(vec["tier"])
    if qty <= 0 or unit_cents < 0:
        raise ValueError("invalid quantity or price")
    subtotal = qty * unit_cents
    disc_bps = discount_bps(subtotal, tier)
    discount = round_half_even_div(subtotal * disc_bps, 10000)
    taxable = subtotal - discount
    tax = round_half_even_div(taxable * tax_bps, 10000)
    return {
        "discount_cents": discount,
        "subtotal_cents": subtotal,
        "tax_cents": tax,
        "tier_applied": disc_bps,
        "total_cents": taxable + tax,
    }

def main():
    payload = json.loads(sys.stdin.read())
    try:
        out = compute_invoice(payload)
        sys.stdout.write(json.dumps(out, sort_keys=True))
    except ValueError as exc:
        sys.stderr.write(str(exc))
        sys.exit(2)

if __name__ == "__main__":
    main()
"#;

fn rust_port_src(inject_bug: bool) -> String {
    let gold_cmp = if inject_bug { ">" } else { ">=" };
    let half_tie_check = if inject_bug { "false" } else { "(q % 2) == 1" };
    let template = r#"use std::io::Read;

fn round_half_even_div(num: i64, den: i64) -> Result<i64, &'static str> {
    if den <= 0 {
        return Err("denominator must be positive");
    }
    let q = num.div_euclid(den);
    let r = num.rem_euclid(den);
    let twice_r = r * 2;
    if twice_r > den {
        Ok(q + 1)
    } else if twice_r == den && __HALF_TIE__ {
        Ok(q + 1)
    } else {
        Ok(q)
    }
}

fn discount_bps(subtotal: i64, tier: &str) -> i64 {
    if tier == "gold" && subtotal __GOLD_CMP__ 10_000 {
        1500
    } else if tier == "gold" {
        1000
    } else if tier == "silver" && subtotal >= 5_000 {
        750
    } else if subtotal >= 25_000 {
        500
    } else {
        0
    }
}

fn parse_i64_field(json: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{key}\":");
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-')).unwrap_or(rest.len());
    rest[..end].parse::<i64>().ok()
}

fn parse_str_field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\":");
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let after_open = rest.strip_prefix('"')?;
    let end = after_open.find('"')?;
    Some(&after_open[..end])
}

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).expect("stdin");
    let qty = parse_i64_field(&input, "qty").expect("qty");
    let unit_cents = parse_i64_field(&input, "unit_cents").expect("unit_cents");
    let tax_bps = parse_i64_field(&input, "tax_bps").expect("tax_bps");
    let tier = parse_str_field(&input, "tier").expect("tier");

    if qty <= 0 || unit_cents < 0 {
        eprintln!("invalid quantity or price");
        std::process::exit(2);
    }
    let subtotal = qty * unit_cents;
    let disc_bps = discount_bps(subtotal, tier);
    let discount = round_half_even_div(subtotal * disc_bps, 10_000).expect("discount");
    let taxable = subtotal - discount;
    let tax = round_half_even_div(taxable * tax_bps, 10_000).expect("tax");
    let total = taxable + tax;
    print!(
        "{{\"discount_cents\":{},\"subtotal_cents\":{},\"tax_cents\":{},\"tier_applied\":{},\"total_cents\":{}}}",
        discount, subtotal, tax, disc_bps, total
    );
}
"#;
    template
        .replace("__GOLD_CMP__", gold_cmp)
        .replace("__HALF_TIE__", half_tie_check)
}

fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("workspace root two levels above omni-rust-verify")
        .to_path_buf()
}

fn compile_rust_binary(rustc_path: &Path, src: &str, out_dir: &Path, name: &str) -> PathBuf {
    let rs_path = out_dir.join(format!("{name}.rs"));
    let bin_path = out_dir.join(name);
    fs::write(&rs_path, src).expect("write rust port source");

    let runner = OsProcessRunner::new();
    let mut spec = CommandSpec::new(
        rustc_path.to_string_lossy().into_owned(),
        [
            "--edition=2021".to_owned(),
            "-O".to_owned(),
            rs_path.to_string_lossy().into_owned(),
            "-o".to_owned(),
            bin_path.to_string_lossy().into_owned(),
        ],
    );
    spec.timeout_ms = 60_000;
    let out = runner.run(&spec).expect("spawn rustc");
    assert!(
        out.success(),
        "rustc failed for {name}: exit={:?} stderr={}",
        out.exit_code,
        out.stderr_lossy()
    );
    bin_path
}

#[test]
fn g6_end_to_end_port_oracle_ladder_and_vc_receipt_audit() {
    let ws_root = workspace_root();
    let resolved = resolve_for_workspace(&ws_root, None).expect("resolve rustup toolchain");

    let tmp = tempfile::tempdir().expect("tempdir");
    let py_path = tmp.path().join("invoice_ref.py");
    fs::write(&py_path, PYTHON_REF_SRC).expect("write reference python module");

    // 1. REA-compatible static branch extraction on reference Python source.
    let py_branches = extract_static_branches(&py_path).expect("extract python branches");
    assert_eq!(py_branches.language, "python");
    assert!(
        py_branches
            .branches
            .iter()
            .any(|b| b.kind == BranchKind::If)
    );
    assert!(
        py_branches
            .branches
            .iter()
            .any(|b| b.kind == BranchKind::ElseIf)
    );
    assert!(
        py_branches
            .branches
            .iter()
            .any(|b| b.kind == BranchKind::Throw)
    );
    assert!(
        py_branches
            .branches
            .iter()
            .any(|b| b.kind == BranchKind::Catch)
    );
    assert!(
        py_branches
            .unique_boundary_suggestions
            .iter()
            .any(|s| s.contains("threshold"))
    );

    // 2. Compile clean and planted-bug mutated Rust ports via resolved rustc.
    let clean_bin = compile_rust_binary(
        &resolved.rustc_path,
        &rust_port_src(false),
        tmp.path(),
        "invoice_clean",
    );
    let mutant_bin = compile_rust_binary(
        &resolved.rustc_path,
        &rust_port_src(true),
        tmp.path(),
        "invoice_mutant",
    );

    // 3. Binary symbol inspection via omni_rust_up::find_llvm_tool("llvm-objdump").
    let bin_branches = extract_static_branches(&clean_bin).expect("inspect compiled binary");
    assert_eq!(bin_branches.language, "binary");
    let bin_summary = bin_branches.binary_summary.expect("binary summary present");
    if bin_summary.objdump_available {
        assert!(
            bin_summary.exported_symbol_count > 0,
            "llvm-objdump found but reported 0 symbols"
        );
        assert!(
            bin_summary.call_instruction_count > 0,
            "llvm-objdump found but reported 0 call instructions"
        );
    }

    // 4. Multi-function differential parity test across boundary vectors.
    let vectors: Vec<Value> = vec![
        json!({"qty": 1, "unit_cents": 10000, "tax_bps": 825, "tier": "gold"}),
        json!({"qty": 2, "unit_cents": 4999, "tax_bps": 500, "tier": "gold"}),
        json!({"qty": 1, "unit_cents": 5000, "tax_bps": 775, "tier": "silver"}),
        json!({"qty": 3, "unit_cents": 1000, "tax_bps": 833, "tier": "silver"}),
        json!({"qty": 1, "unit_cents": 25000, "tax_bps": 1000, "tier": "standard"}),
        json!({"qty": 1, "unit_cents": 100, "tax_bps": 50, "tier": "standard"}),
        json!({"qty": 0, "unit_cents": 1000, "tax_bps": 500, "tier": "gold"}),
        json!({"qty": 5, "unit_cents": 2001, "tax_bps": 625, "tier": "gold"}),
    ];

    let clean_parity =
        run_js_or_python_parity_check("python", PYTHON_REF_SRC, &clean_bin, &vectors)
            .expect("clean parity check");
    assert!(
        clean_parity.passed,
        "clean port diverged: {:?}",
        clean_parity.first_counterexample
    );
    assert_eq!(clean_parity.matched, vectors.len());
    assert_eq!(clean_parity.mismatched, 0);
    assert!((clean_parity.parity_ratio - 1.0).abs() < f64::EPSILON);

    let mutant_parity =
        run_js_or_python_parity_check("python", PYTHON_REF_SRC, &mutant_bin, &vectors)
            .expect("mutant parity check");
    assert!(!mutant_parity.passed, "mutated port MUST be rejected");
    assert!(mutant_parity.mismatched >= 1);
    assert!(mutant_parity.first_counterexample.is_some());

    // 5. Live rust-anything 5.1.1 selftest integrity oracle covering all four
    // detection classes (`diff`, `gate: literals`, `gate: held-out`, `gate: recording`)
    // plus the clean `good-port` control.
    let selftest = run_rust_anything_selftest_with_only(
        Some("python"),
        Some(&[
            "no-op-port",
            "hard-coded-table",
            "differs-outside-recording",
            "delete-cases",
            "good-port",
        ]),
    )
    .expect("run rust-anything selftest");
    assert_eq!(
        selftest.total_bugs, 4,
        "selftest must exercise 4 planted bugs"
    );
    assert!(
        selftest.passed,
        "rust-anything selftest failed: caught={}/{} gaps={} valid={:?}",
        selftest.caught_bugs, selftest.total_bugs, selftest.known_gaps, selftest.valid_port_passed
    );
    assert_eq!(selftest.caught_bugs, selftest.total_bugs);
    assert_eq!(selftest.valid_port_passed, Some(true));

    // 6. Verification ladder L0-L3 (skip recursive cargo check inside workspace test).
    let ladder = run_verification_ladder(&ws_root, VerificationTier::L3, true)
        .expect("run verification ladder");
    assert!(
        ladder
            .checks
            .iter()
            .any(|c| c.tier == VerificationTier::L0 && c.check_name == "arch_lint_or001_or010"),
        "missing L0 arch lint check"
    );
    assert!(
        ladder.checks.iter().any(|c| c.tier == VerificationTier::L2
            && c.check_name == "dst_wal_invariance"
            && c.status == TierCheckStatus::Passed),
        "L2 DST WAL check must pass"
    );
    for expected_l3 in [
        "kani_capability",
        "verus_capability",
        "mutants_capability",
        "rust_anything_capability",
    ] {
        assert!(
            ladder.checks.iter().any(|c| c.check_name == expected_l3),
            "missing L3 check {expected_l3}"
        );
    }

    // 7. Sign W3C VC v2.0 receipt with ladder + G6 oracle checks.
    let mut receipt_checks = ladder.checks.clone();
    receipt_checks.push(TierCheckResultV1 {
        tier: VerificationTier::L3,
        check_name: "rust_anything_selftest_python".to_owned(),
        status: if selftest.passed {
            TierCheckStatus::Passed
        } else {
            TierCheckStatus::Failed
        },
        summary: format!(
            "caught {}/{} planted bugs (known_gaps={}, valid_port_passed={:?})",
            selftest.caught_bugs,
            selftest.total_bugs,
            selftest.known_gaps,
            selftest.valid_port_passed
        ),
        duration_ms: selftest.duration_ms,
        details: json!({
            "toolVersion": selftest.tool_version,
            "caughtBugs": selftest.caught_bugs,
            "totalBugs": selftest.total_bugs,
            "knownGaps": selftest.known_gaps,
            "validPortPassed": selftest.valid_port_passed,
        }),
    });
    receipt_checks.push(TierCheckResultV1 {
        tier: VerificationTier::L3,
        check_name: "differential_parity_clean_vs_mutant".to_owned(),
        status: if clean_parity.passed && !mutant_parity.passed {
            TierCheckStatus::Passed
        } else {
            TierCheckStatus::Failed
        },
        summary: format!(
            "clean {}/{} matched, mutant {}/{} rejected",
            clean_parity.matched,
            clean_parity.total_cases,
            mutant_parity.mismatched,
            mutant_parity.total_cases
        ),
        duration_ms: clean_parity
            .duration_ms
            .saturating_add(mutant_parity.duration_ms),
        details: json!({
            "cleanMatched": clean_parity.matched,
            "cleanTotal": clean_parity.total_cases,
            "mutantMismatched": mutant_parity.mismatched,
            "mutantFirstCounterexample": mutant_parity.first_counterexample,
        }),
    });

    let signing_seed = [0xA6u8; 32];
    let bundle = build_and_sign_receipt(
        &ladder.workspace,
        VerificationTier::L3,
        &receipt_checks,
        signing_seed,
        "did:key:omni-rust-g6-audit",
    )
    .expect("sign W3C VC v2.0 receipt");

    // Offline verification MUST pass for both PEM and hex public keys.
    verify_receipt_offline(&bundle.receipt, &bundle.public_key_pem)
        .expect("offline PEM verification must pass");
    verify_receipt_offline(&bundle.receipt, &bundle.public_key_hex)
        .expect("offline hex verification must pass");

    // Tamper test 1: flip 1 byte inside credentialSubject's workspace JSON string.
    let mut tampered_subject = bundle.receipt.clone();
    let orig_ws = tampered_subject.credential_subject["workspace"]
        .as_str()
        .expect("workspace string")
        .to_owned();
    let mut ws_bytes = orig_ws.into_bytes();
    ws_bytes[0] ^= 0x01;
    let mutated_ws =
        String::from_utf8(ws_bytes).expect("single-byte flip remains valid ASCII UTF-8");
    tampered_subject.credential_subject["workspace"] = Value::String(mutated_ws);
    let subject_err = verify_receipt_offline(&tampered_subject, &bundle.public_key_hex)
        .expect_err("tampered credentialSubject MUST fail closed");
    assert!(
        is_receipt_tamper_error(&subject_err),
        "unexpected error: {subject_err}"
    );

    // Tamper test 2: flip 1 byte in proof.proof_value.
    let mut tampered_proof = bundle.receipt.clone();
    tampered_proof.proof.proof_value =
        _debug_flip_hex_byte(&tampered_proof.proof.proof_value, 0).expect("flip proof byte");
    let proof_err = verify_receipt_offline(&tampered_proof, &bundle.public_key_pem)
        .expect_err("tampered proofValue MUST fail closed");
    assert!(
        is_receipt_tamper_error(&proof_err),
        "unexpected error: {proof_err}"
    );

    // 8. Write real measured audit evidence to docs/audit/evidence/g6_port_receipt.json.
    let counts = read_receipt_counts(&bundle.receipt).expect("receipt counts");
    let evidence_path = ws_root
        .join("docs")
        .join("audit")
        .join("evidence")
        .join("g6_port_receipt.json");
    if let Some(parent) = evidence_path.parent() {
        fs::create_dir_all(parent).expect("create evidence directory");
    }
    let evidence = json!({
        "gate": "G6_H6_port_oracle_and_vc_receipt",
        "toolchain_used": resolved.toolchain_name,
        "rust_anything_selftest": {
            "tool_path": selftest.tool_path,
            "tool_version": selftest.tool_version,
            "lang": selftest.lang_filter,
            "passed": selftest.passed,
            "caught_bugs": selftest.caught_bugs,
            "total_bugs": selftest.total_bugs,
            "known_gaps": selftest.known_gaps,
            "valid_port_passed": selftest.valid_port_passed,
            "duration_ms": selftest.duration_ms,
            "bugs": selftest.bugs,
        },
        "static_branches": {
            "python_branch_count": py_branches.branches.len(),
            "python_boundary_suggestions": py_branches.unique_boundary_suggestions,
            "binary_objdump_available": bin_summary.objdump_available,
            "binary_objdump_path": bin_summary.objdump_path,
            "binary_exported_symbol_count": bin_summary.exported_symbol_count,
            "binary_call_instruction_count": bin_summary.call_instruction_count,
        },
        "differential_parity": {
            "clean": {
                "total_cases": clean_parity.total_cases,
                "matched": clean_parity.matched,
                "mismatched": clean_parity.mismatched,
                "parity_ratio": clean_parity.parity_ratio,
                "passed": clean_parity.passed,
                "duration_ms": clean_parity.duration_ms,
            },
            "mutant": {
                "total_cases": mutant_parity.total_cases,
                "matched": mutant_parity.matched,
                "mismatched": mutant_parity.mismatched,
                "parity_ratio": mutant_parity.parity_ratio,
                "passed": mutant_parity.passed,
                "first_counterexample": mutant_parity.first_counterexample,
                "duration_ms": mutant_parity.duration_ms,
            },
        },
        "verification_ladder": {
            "workspace": ladder.workspace,
            "requested_tier": ladder.requested_tier,
            "all_required_passed": ladder.all_required_passed,
            "total_duration_ms": ladder.total_duration_ms,
            "checks": ladder.checks,
        },
        "vc_receipt_audit": {
            "receipt_id": bundle.receipt.id,
            "issuer": bundle.receipt.issuer,
            "cryptosuite": bundle.receipt.proof.cryptosuite,
            "counts": counts,
            "offline_pem_verified": true,
            "offline_hex_verified": true,
            "tampered_subject_rejected": true,
            "tampered_subject_error": subject_err.to_string(),
            "tampered_proof_rejected": true,
            "tampered_proof_error": proof_err.to_string(),
            "public_key_hex": bundle.public_key_hex,
            "signed_receipt": bundle.receipt,
        },
    });
    let encoded = serde_json::to_string_pretty(&evidence).expect("serialize evidence JSON");
    fs::write(&evidence_path, encoded).expect("write g6_port_receipt.json");
}

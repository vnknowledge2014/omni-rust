#!/usr/bin/env bash
set -euo pipefail

# Unified scientific audit runner for Omni-Rust (G0-G7 / H1-H6).
# Uses rustup (~/.cargo/bin/cargo) to avoid Homebrew /usr/local/bin/rustc shadowing.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

MODE="fast"
for arg in "$@"; do
    case "$arg" in
        --fast)
            MODE="fast"
            ;;
        --full)
            MODE="full"
            ;;
        -h|--help)
            cat <<'EOF'
Usage: ./scripts/run_full_audit.sh [--fast|--full]

  --fast   Run G0 (check + clippy + fast workspace nextest skipping slow live
           external-subprocess binaries + forbid(unsafe_code) + non-test scan),
           validate existing G1-G7 evidence JSON invariants, run
           `gap config check gap.toml`, `gap doctor --config gap.toml`, and
           verify `self-receipt.vc.json`. (default)
  --full   Same as --fast, except runs unfiltered `cargo nextest run --workspace`
           across all 12 crates including live `rust-anything selftest`,
           `rust-analyzer`, and `llvm-mca` release Micro-Spike audits.
EOF
            exit 0
            ;;
        *)
            echo "error: unknown argument '$arg' (expected --fast, --full, or --help)" >&2
            exit 2
            ;;
    esac
done

# Preserve the caller's real PATH so G1 (`omni-rust-up::toolchain_host_audit`) faithfully
# observes host PATH shadowing (e.g. Homebrew /usr/local/bin/rustc vs rustup).
# Use rustup-resolved toolchain binaries for compilation/clippy so Homebrew rustc
# can never leak into `clippy-driver` or Cargo build steps.
ORIG_PATH="$PATH"
RUSTUP_BIN="$HOME/.cargo/bin/rustup"
if [[ -x "$RUSTUP_BIN" ]]; then
    RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
    CARGO="$("$RUSTUP_BIN" which --toolchain "$RUSTUP_TOOLCHAIN" cargo)"
    RUSTC="$("$RUSTUP_BIN" which --toolchain "$RUSTUP_TOOLCHAIN" rustc)"
else
    CARGO="$HOME/.cargo/bin/cargo"
    RUSTC="$HOME/.cargo/bin/rustc"
fi
export CARGO RUSTC
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
BUILD_PATH="$HOME/.cargo/bin:$ORIG_PATH"
GAP_BIN="$HOME/.cargo/bin/gap"
if [[ ! -x "$GAP_BIN" ]]; then
    GAP_BIN="$(command -v gap || true)"
fi

if [[ ! -x "$CARGO" ]]; then
    echo "error: rustup cargo not found at $CARGO" >&2
    exit 1
fi
if [[ ! -x "$RUSTC" ]]; then
    echo "error: rustup rustc not found at $RUSTC" >&2
    exit 1
fi
if [[ -z "$GAP_BIN" || ! -x "$GAP_BIN" ]]; then
    echo "error: gap CLI not found (expected $HOME/.cargo/bin/gap or on PATH)" >&2
    exit 1
fi

# Anchor CARGO_TARGET_DIR at workspace root so no crate-local target/ is created.
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
    if [[ "$CARGO_TARGET_DIR" != /* ]]; then
        CARGO_TARGET_DIR="$ROOT_DIR/$CARGO_TARGET_DIR"
    fi
else
    CARGO_TARGET_DIR="$ROOT_DIR/target/audit-bench"
fi
export CARGO_TARGET_DIR

EVIDENCE_DIR="$ROOT_DIR/docs/audit/evidence"
mkdir -p "$EVIDENCE_DIR"
G0_OUT="$EVIDENCE_DIR/g0_workspace.json"
TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/omni-rust-audit.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

RUSTC_VERSION="$("$RUSTC" --version)"
CARGO_VERSION="$("$CARGO" --version)"
GENERATED_AT="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"

echo "=== Omni-Rust Audit Runner (mode=$MODE) ==="
echo "root:             $ROOT_DIR"
echo "cargo:            $CARGO ($CARGO_VERSION)"
echo "rustc:            $RUSTC ($RUSTC_VERSION)"
echo "CARGO_TARGET_DIR: $CARGO_TARGET_DIR"
echo

now_ms() {
    python3 -c 'import time; print(int(time.time() * 1000))'
}

OVERALL_PASS=1

# 1. G0: cargo check --workspace --all-targets
echo "[G0.1] cargo check --workspace --all-targets"
T0="$(now_ms)"
CHECK_EXIT=0
PATH="$BUILD_PATH" "$CARGO" check --workspace --all-targets || CHECK_EXIT=$?
CHECK_MS=$(( $(now_ms) - T0 ))
if [[ "$CHECK_EXIT" -ne 0 ]]; then
    echo "FAIL: cargo check exited $CHECK_EXIT" >&2
    OVERALL_PASS=0
fi

# 2. G0: cargo clippy --workspace --all-targets -- -D warnings
echo "[G0.2] cargo clippy --workspace --all-targets -- -D warnings"
T0="$(now_ms)"
CLIPPY_EXIT=0
PATH="$BUILD_PATH" "$CARGO" clippy --workspace --all-targets -- -D warnings || CLIPPY_EXIT=$?
CLIPPY_MS=$(( $(now_ms) - T0 ))
if [[ "$CLIPPY_EXIT" -ne 0 ]]; then
    echo "FAIL: cargo clippy exited $CLIPPY_EXIT" >&2
    OVERALL_PASS=0
fi

# 3. G0: cargo nextest run --workspace (--fast excludes slow live external-subprocess binaries)
NEXTEST_LOG="$TMP_DIR/nextest.log"
FAST_FILTER='not (binary(e2e_port_receipt_audit) | binary(live_lsp_hole_audit) | binary(silicon_spike_audit))'
if [[ "$MODE" == "full" ]]; then
    NEXTEST_CMD="$CARGO nextest run --workspace"
    echo "[G0.3] nextest (full): $NEXTEST_CMD"
    T0="$(now_ms)"
    NEXTEST_EXIT=0
    PATH="$BUILD_PATH" "$CARGO" nextest run --workspace --no-run && \
        PATH="$ORIG_PATH" "$CARGO" nextest run --workspace 2>&1 | tee "$NEXTEST_LOG" || NEXTEST_EXIT=$?
    NEXTEST_MS=$(( $(now_ms) - T0 ))
else
    NEXTEST_CMD="$CARGO nextest run --workspace -E '$FAST_FILTER'"
    echo "[G0.3] nextest (fast): $NEXTEST_CMD"
    T0="$(now_ms)"
    NEXTEST_EXIT=0
    PATH="$BUILD_PATH" "$CARGO" nextest run --workspace --no-run -E "$FAST_FILTER" && \
        PATH="$ORIG_PATH" "$CARGO" nextest run --workspace -E "$FAST_FILTER" 2>&1 | tee "$NEXTEST_LOG" || NEXTEST_EXIT=$?
    NEXTEST_MS=$(( $(now_ms) - T0 ))
fi
if [[ "$NEXTEST_EXIT" -ne 0 ]]; then
    echo "FAIL: cargo nextest exited $NEXTEST_EXIT" >&2
    OVERALL_PASS=0
fi

# 4. G0: Ensure `omni-rust` binary exists for offline self-receipt verification
OMNI_RUST_BIN="$CARGO_TARGET_DIR/debug/omni-rust"
if [[ ! -x "$OMNI_RUST_BIN" ]]; then
    for candidate in \
        "$ROOT_DIR/target/debug/omni-rust" \
        "$ROOT_DIR/target/release/omni-rust" \
        "$ROOT_DIR/target/proto-cli/debug/omni-rust"; do
        if [[ -x "$candidate" ]]; then
            OMNI_RUST_BIN="$candidate"
            break
        fi
    done
fi
if [[ ! -x "$OMNI_RUST_BIN" ]]; then
    echo "[G7.0] building omni-rust binary for receipt verification"
    PATH="$BUILD_PATH" "$CARGO" build -p omni-rust-cli --bin omni-rust
    OMNI_RUST_BIN="$CARGO_TARGET_DIR/debug/omni-rust"
fi

# 5. G7: gap config check gap.toml
echo "[G7.1] gap config check gap.toml"
GAP_LOG="$TMP_DIR/gap_check.log"
GAP_EXIT=0
"$GAP_BIN" config check "$ROOT_DIR/gap.toml" 2>&1 | tee "$GAP_LOG" || GAP_EXIT=$?
if [[ "$GAP_EXIT" -ne 0 ]]; then
    echo "FAIL: gap config check exited $GAP_EXIT" >&2
    OVERALL_PASS=0
fi

# 5b. G7: gap doctor --config gap.toml
echo "[G7.1b] gap doctor --config gap.toml"
GAP_DOCTOR_LOG="$TMP_DIR/gap_doctor.log"
GAP_DOCTOR_EXIT=0
"$GAP_BIN" doctor --config "$ROOT_DIR/gap.toml" 2>&1 | tee "$GAP_DOCTOR_LOG" || GAP_DOCTOR_EXIT=$?
if [[ "$GAP_DOCTOR_EXIT" -ne 0 ]]; then
    echo "FAIL: gap doctor exited $GAP_DOCTOR_EXIT" >&2
    OVERALL_PASS=0
fi

# 6. G7: offline omni-rust receipt verify
SELF_RECEIPT="$EVIDENCE_DIR/self-receipt.vc.json"
SELF_PUBKEY="$EVIDENCE_DIR/self-pubkey.pem"
echo "[G7.2] omni-rust receipt verify self-receipt.vc.json --pubkey self-pubkey.pem"
RECEIPT_LOG="$TMP_DIR/receipt_verify.log"
RECEIPT_EXIT=0
if [[ -f "$SELF_RECEIPT" && -f "$SELF_PUBKEY" ]]; then
    "$OMNI_RUST_BIN" receipt verify "$SELF_RECEIPT" --pubkey "$SELF_PUBKEY" 2>&1 | tee "$RECEIPT_LOG" || RECEIPT_EXIT=$?
else
    echo "FAIL: missing self-receipt.vc.json or self-pubkey.pem" | tee "$RECEIPT_LOG" >&2
    RECEIPT_EXIT=1
fi
if [[ "$RECEIPT_EXIT" -ne 0 ]]; then
    echo "FAIL: omni-rust receipt verify exited $RECEIPT_EXIT" >&2
    OVERALL_PASS=0
fi

# 7. Static safety scan + G1-G7 evidence validation + g0_workspace.json emission
echo "[G0.4 / G1-G7] static safety scan & evidence JSON verification"
AUDIT_EXIT=0
python3 - "$ROOT_DIR" "$MODE" "$GENERATED_AT" "$CARGO" "$CARGO_VERSION" "$RUSTC" "$RUSTC_VERSION" \
    "$CHECK_EXIT" "$CHECK_MS" "$CLIPPY_EXIT" "$CLIPPY_MS" "$NEXTEST_EXIT" "$NEXTEST_MS" "$NEXTEST_CMD" \
    "$NEXTEST_LOG" "$GAP_BIN" "$GAP_EXIT" "$GAP_LOG" "$GAP_DOCTOR_EXIT" "$GAP_DOCTOR_LOG" "$OMNI_RUST_BIN" "$RECEIPT_EXIT" "$RECEIPT_LOG" "$G0_OUT" <<'PY' || AUDIT_EXIT=$?
import json
import pathlib
import re
import sys
import tomllib

(
    root_s,
    mode,
    generated_at,
    cargo_path,
    cargo_version,
    rustc_path,
    rustc_version,
    check_exit_s,
    check_ms_s,
    clippy_exit_s,
    clippy_ms_s,
    nextest_exit_s,
    nextest_ms_s,
    nextest_cmd,
    nextest_log_path,
    gap_bin,
    gap_exit_s,
    gap_log_path,
    gap_doctor_exit_s,
    gap_doctor_log_path,
    omni_rust_bin,
    receipt_exit_s,
    receipt_log_path,
    g0_out_path,
) = sys.argv[1:]

root = pathlib.Path(root_s)
evidence_dir = root / "docs" / "audit" / "evidence"
quarantine_crate = "omni-rust-alloc-gate"

cargo_toml = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
members = cargo_toml.get("workspace", {}).get("members", [])
crate_names = [pathlib.Path(m).name for m in members]
control_plane_crates = [c for c in crate_names if c != quarantine_crate]

def strip_comments_and_strings(src: str) -> str:
    """Replace Rust comments and string/char literals with spaces while keeping newlines."""
    out = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            while i < n and src[i] != "\n":
                out.append(" ")
                i += 1
            continue
        if c == "/" and i + 1 < n and src[i + 1] == "*":
            depth = 1
            out.append("  ")
            i += 2
            while i < n and depth > 0:
                if src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    out.append("  ")
                    i += 2
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    out.append("  ")
                    i += 2
                else:
                    out.append("\n" if src[i] == "\n" else " ")
                    i += 1
            continue
        if c == "r" or (c == "b" and i + 1 < n and src[i + 1] == "r"):
            j = i + (2 if c == "b" else 1)
            hashes = 0
            while j < n and src[j] == "#":
                hashes += 1
                j += 1
            if j < n and src[j] == '"':
                out.append(" " * (j - i + 1))
                i = j + 1
                close = '"' + ("#" * hashes)
                while i < n:
                    if src.startswith(close, i):
                        out.append(" " * len(close))
                        i += len(close)
                        break
                    out.append("\n" if src[i] == "\n" else " ")
                    i += 1
                continue
        if c == '"' or (c == "b" and i + 1 < n and src[i + 1] == '"'):
            start = i
            i += 2 if c == "b" else 1
            out.append(" " * (i - start))
            while i < n:
                if src[i] == "\\" and i + 1 < n:
                    out.append("\n" if src[i + 1] == "\n" else "  ")
                    i += 2
                elif src[i] == '"':
                    out.append(" ")
                    i += 1
                    break
                else:
                    out.append("\n" if src[i] == "\n" else " ")
                    i += 1
            continue
        if c == "'" or (c == "b" and i + 1 < n and src[i + 1] == "'"):
            j = i + (2 if c == "b" else 1)
            if j < n and src[j] == "\\":
                k = src.find("'", j + 2)
                if k != -1 and k - j <= 10 and "\n" not in src[j:k]:
                    out.append(" " * (k - i + 1))
                    i = k + 1
                    continue
            elif j + 1 < n and src[j + 1] == "'":
                out.append(" " * (j + 2 - i))
                i = j + 2
                continue
        out.append(c)
        i += 1
    return "".join(out)

def strip_cfg_test_items(code: str) -> str:
    """Blank out items annotated with #[cfg(test)] while preserving line numbers."""
    lines = code.splitlines(keepends=True)
    result = list(lines)
    idx = 0
    pat = re.compile(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]")
    while idx < len(lines):
        m = pat.search(lines[idx])
        if m:
            brace = 0
            started = False
            j = idx
            while j < len(lines):
                line = lines[j]
                segment = line[m.end():] if j == idx else line
                for ch in segment:
                    if ch == "{":
                        brace += 1
                        started = True
                    elif ch == "}":
                        brace -= 1
                result[j] = "\n" if line.endswith("\n") else ""
                if started and brace <= 0:
                    idx = j + 1
                    break
                if not started and ";" in segment and "{" not in segment:
                    if j != idx and line.strip().startswith("#["):
                        j += 1
                        continue
                    idx = j + 1
                    break
                j += 1
            else:
                idx = j
            continue
        idx += 1
    return "".join(result)

forbid_re = re.compile(r"#!\[\s*forbid\s*\(\s*unsafe_code\s*\)\s*\]")
forbid_missing = []
forbid_checked_roots = []
per_crate = {}
control_totals = {"unsafe": 0, "unwrap": 0, "expect": 0, "panic": 0}
quarantine_totals = {"unsafe": 0, "unwrap": 0, "expect": 0, "panic": 0}
offenders = []

for member in members:
    crate_dir = root / member
    crate_name = crate_dir.name
    src_dir = crate_dir / "src"
    if not src_dir.is_dir():
        forbid_missing.append(f"{member}/src (missing directory)")
        continue

    roots = []
    for candidate in (src_dir / "lib.rs", src_dir / "main.rs"):
        if candidate.is_file():
            roots.append(candidate)
    bin_dir = src_dir / "bin"
    if bin_dir.is_dir():
        roots.extend(sorted(bin_dir.glob("*.rs")))

    crate_forbid_ok = True
    if crate_name != quarantine_crate:
        if not roots:
            forbid_missing.append(f"{member}/src (no crate root found)")
            crate_forbid_ok = False
        for rfile in roots:
            rel = str(rfile.relative_to(root))
            forbid_checked_roots.append(rel)
            code = strip_comments_and_strings(rfile.read_text(encoding="utf-8"))
            if not forbid_re.search(code):
                forbid_missing.append(rel)
                crate_forbid_ok = False

    counts = {"unsafe": 0, "unwrap": 0, "expect": 0, "panic": 0}
    for rs in sorted(src_dir.rglob("*.rs")):
        raw = rs.read_text(encoding="utf-8")
        cleaned = strip_cfg_test_items(strip_comments_and_strings(raw))
        rel = str(rs.relative_to(root))
        for ln, line in enumerate(cleaned.splitlines(), 1):
            for kind, regex in (
                ("unsafe", r"\bunsafe\b"),
                ("unwrap", r"\.unwrap\s*\("),
                ("expect", r"\.expect\s*\("),
                ("panic", r"\bpanic!\s*\("),
            ):
                hits = len(re.findall(regex, line))
                if hits:
                    counts[kind] += hits
                    if crate_name != quarantine_crate:
                        offenders.append(f"{rel}:{ln}: {kind}")

    per_crate[crate_name] = {
        "is_quarantine": crate_name == quarantine_crate,
        "forbid_unsafe_code": crate_forbid_ok if crate_name != quarantine_crate else None,
        "non_test_unsafe": counts["unsafe"],
        "non_test_unwrap": counts["unwrap"],
        "non_test_expect": counts["expect"],
        "non_test_panic": counts["panic"],
    }
    target_totals = quarantine_totals if crate_name == quarantine_crate else control_totals
    for k in target_totals:
        target_totals[k] += counts[k]

# Parse nextest summary line: e.g. "Summary [  12.345s] 84 tests run: 84 passed, 0 skipped"
nextest_text = pathlib.Path(nextest_log_path).read_text(encoding="utf-8", errors="replace")
# Strip ANSI escape codes
nextest_plain = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", nextest_text)
nx_passed = None
nx_failed = None
nx_skipped = None
nx_run = None
summary_matches = re.findall(
    r"Summary\s*\[\s*([0-9.]+)s\]\s*(\d+)\s+tests?\s+run:\s*(\d+)\s+passed(?:,\s*(\d+)\s+failed)?(?:,\s*(\d+)\s+skipped)?",
    nextest_plain,
)
if summary_matches:
    _, run_s, pass_s, fail_s, skip_s = summary_matches[-1]
    nx_run = int(run_s)
    nx_passed = int(pass_s)
    nx_failed = int(fail_s) if fail_s else 0
    nx_skipped = int(skip_s) if skip_s else 0
else:
    # Handle alternate nextest order where skipped appears or failed appears differently
    m_alt = re.findall(r"Summary\s*\[[^\]]+\]\s*(\d+)\s+tests?\s+run:\s*([^\n]+)", nextest_plain)
    if m_alt:
        run_s, tail = m_alt[-1]
        nx_run = int(run_s)
        mp = re.search(r"(\d+)\s+passed", tail)
        mf = re.search(r"(\d+)\s+failed", tail)
        ms = re.search(r"(\d+)\s+skipped", tail)
        nx_passed = int(mp.group(1)) if mp else 0
        nx_failed = int(mf.group(1)) if mf else 0
        nx_skipped = int(ms.group(1)) if ms else 0

# Validate G1-G7 evidence files
def check_evidence(gate: str, filename: str, validator):
    path = evidence_dir / filename
    entry = {"file": f"docs/audit/evidence/{filename}", "present": path.is_file(), "valid_json": False, "passed": False, "note": ""}
    if not path.is_file():
        entry["note"] = "missing"
        return entry
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        entry["valid_json"] = isinstance(data, dict)
    except Exception as exc:
        entry["note"] = f"invalid JSON: {exc}"
        return entry
    if not isinstance(data, dict):
        entry["note"] = "top-level JSON is not an object"
        return entry
    ok, note = validator(data)
    entry["passed"] = bool(ok)
    entry["note"] = note
    return entry

def v_g1(d):
    ok = (
        d.get("passed") is True
        and isinstance(d.get("path_shadowing_detected"), bool)
        and bool(d.get("llvm_mca_path"))
        and d.get("delta_reducer_e0308", {}).get("preserved_failure") is True
        and d.get("delta_reducer_e0308", {}).get("reduced_lines", 999) <= 12
        and d.get("upstream_inbox", {}).get("auto_submit_forbidden") is True
        and d.get("upstream_inbox", {}).get("auto_submit_allowed_in_draft") is False
    )
    dr = d.get("delta_reducer_e0308", {})
    note = f"shadowing={d.get('path_shadowing_detected')}, ddmin={dr.get('original_lines')}->{dr.get('reduced_lines')}, targets={d.get('installed_targets_count')}"
    return ok, note

def v_g2(d):
    cal = d.get("compiler_cal_audit", {})
    bc = cal.get("borrow_corpus", {})
    sp = cal.get("speculate", {})
    lsp = d.get("lsp_typed_hole", {})
    ok = (
        bc.get("parsed_graphs") == 12
        and bc.get("structural_ahead_ratio", 0.0) >= 0.8
        and sp.get("original_workspace_unmodified") is True
        and bool(sp.get("winner_id"))
        and lsp.get("clean_shutdown_no_orphan") is True
        and lsp.get("completion_query", {}).get("completion_count", 0) > 0
    )
    note = f"borrow={bc.get('structural_ahead_of_clone')}/{bc.get('total_cases')}, winner={sp.get('winner_id')}, completions={lsp.get('completion_query', {}).get('completion_count')}"
    return ok, note

def v_g3(d):
    ok = (
        d.get("total_rules") == 10
        and d.get("true_positives") == 10
        and d.get("false_positives") == 0
        and d.get("tpr") == 1.0
        and d.get("fpr") == 0.0
    )
    note = f"tp={d.get('true_positives')}/{d.get('total_rules')}, fp={d.get('false_positives')}, suppression={d.get('suppression_verified')}"
    return ok, note

def v_g4(d):
    ok = (
        d.get("passed") is True
        and d.get("seeds_per_suite") == 500
        and d.get("buggy_skip_fsync_failures", 0) > 0
        and d.get("replay_bit_exact_match") is True
        and d.get("fixed_failures") == 0
    )
    note = f"skip_fsync={d.get('buggy_skip_fsync_failures')}/500, unordered={d.get('buggy_unordered_net_failures')}/500, fixed={d.get('fixed_failures')}/500, replay_exact={d.get('replay_bit_exact_match')}"
    return ok, note

def v_g5(d):
    reports = d.get("silicon_report", {}).get("target_reports", [])
    ms = d.get("micro_spike", {})
    va = ms.get("variant_a", {})
    vb = ms.get("variant_b", {})
    ok = (
        d.get("status") == "PASS"
        and len(reports) >= 2
        and ms.get("zero_alloc_advantage") is True
        and vb.get("alloc_count") == 0
        and va.get("alloc_count", 0) > 0
    )
    note = f"targets={len(reports)}, winner={ms.get('winner')}, speedup={ms.get('speedup_ratio', 0):.2f}x, allocs={vb.get('alloc_count')}vs{va.get('alloc_count')}"
    return ok, note

def v_g6(d):
    st = d.get("rust_anything_selftest", {})
    dp = d.get("differential_parity", {})
    vc = d.get("vc_receipt_audit", {})
    ok = (
        st.get("passed") is True
        and st.get("caught_bugs") == st.get("total_bugs")
        and st.get("total_bugs", 0) > 0
        and dp.get("clean", {}).get("passed") is True
        and dp.get("mutant", {}).get("passed") is False
        and vc.get("offline_pem_verified") is True
        and vc.get("offline_hex_verified") is True
        and vc.get("tampered_subject_rejected") is True
        and vc.get("tampered_proof_rejected") is True
    )
    note = f"selftest={st.get('caught_bugs')}/{st.get('total_bugs')}, parity_clean={dp.get('clean', {}).get('matched')}/{dp.get('clean', {}).get('total_cases')}, mutant_mismatched={dp.get('mutant', {}).get('mismatched')}, vc_tamper_rejected=true"
    return ok, note

def v_g7(d):
    ngc = d.get("ngc", {})
    mcp = d.get("mcp", {})
    ok = (
        d.get("passed") is True
        and ngc.get("describe_ok") is True
        and ngc.get("health_status") == "ok"
        and ngc.get("branches_count") == 4
        and ngc.get("uds_parent_dir_mode") == "0700"
        and ngc.get("uds_socket_mode") == "0600"
        and ngc.get("uds_roundtrip_ok") is True
        and ngc.get("uds_symlink_refused") is True
        and ngc.get("oversize_rejected") is True
        and ngc.get("upstream_submit_denied") is True
        and mcp.get("tool_count") == 6
        and mcp.get("omni_rust_architect_ok") is True
        and mcp.get("omni_rust_toolchain_ok") is True
        and mcp.get("omni_rust_upstream_submit_denied") is True
    )
    note = (
        f"ngc_branches={ngc.get('branches_count')}, uds={ngc.get('uds_parent_dir_mode')}/{ngc.get('uds_socket_mode')}, "
        f"mcp_tools={mcp.get('tool_count')} ({mcp.get('tools_list_bytes')}B/~{mcp.get('tools_list_estimated_tokens')}tok), "
        f"submit_denied={ngc.get('upstream_submit_denied') and mcp.get('omni_rust_upstream_submit_denied')}"
    )
    return ok, note

def v_vc(d):
    ok = (
        isinstance(d.get("@context"), list)
        and "VerifiableCredential" in d.get("type", [])
        and isinstance(d.get("proof"), dict)
        and bool(d.get("proof", {}).get("blake3Digest"))
        and bool(d.get("proof", {}).get("proofValue"))
    )
    return ok, f"id={d.get('id')}, cryptosuite={d.get('proof', {}).get('cryptosuite')}"

evidence = {
    "G1": check_evidence("G1", "g1_toolchain_host.json", v_g1),
    "G2": check_evidence("G2", "g2_borrow_lsp.json", v_g2),
    "G3": check_evidence("G3", "g3_lint_sensitivity.json", v_g3),
    "G4": check_evidence("G4", "g4_dst_500seeds.json", v_g4),
    "G5": check_evidence("G5", "g5_silicon_mca_spike.json", v_g5),
    "G6": check_evidence("G6", "g6_port_receipt.json", v_g6),
    "G7": check_evidence("G7", "g7_gap_mcp_dogfood.json", v_g7),
    "self_receipt": check_evidence("self_receipt", "self-receipt.vc.json", v_vc),
}
self_pubkey_present = (evidence_dir / "self-pubkey.pem").is_file()

check_exit = int(check_exit_s)
clippy_exit = int(clippy_exit_s)
nextest_exit = int(nextest_exit_s)
gap_exit = int(gap_exit_s)
gap_doctor_exit = int(gap_doctor_exit_s)
receipt_exit = int(receipt_exit_s)

g0_passed = (
    check_exit == 0
    and clippy_exit == 0
    and nextest_exit == 0
    and len(forbid_missing) == 0
    and control_totals["unsafe"] == 0
    and control_totals["unwrap"] == 0
    and control_totals["expect"] == 0
    and control_totals["panic"] == 0
)
evidence_all_passed = all(v["passed"] for v in evidence.values()) and self_pubkey_present
all_passed = g0_passed and evidence_all_passed and gap_exit == 0 and gap_doctor_exit == 0 and receipt_exit == 0

report = {
    "schema_version": "1.0.0",
    "gate": "G0_WORKSPACE_INTEGRITY",
    "generated_at": generated_at,
    "mode": mode,
    "workspace_edition": cargo_toml.get("workspace", {}).get("package", {}).get("edition"),
    "workspace_msrv": cargo_toml.get("workspace", {}).get("package", {}).get("rust-version"),
    "cargo_path": cargo_path,
    "cargo_version": cargo_version,
    "rustc_path": rustc_path,
    "rustc_version": rustc_version,
    "crates_total": len(crate_names),
    "control_plane_crates_count": len(control_plane_crates),
    "control_plane_crates": control_plane_crates,
    "quarantine_crate": quarantine_crate,
    "forbid_unsafe_checked_roots": forbid_checked_roots,
    "forbid_unsafe_missing": forbid_missing,
    "non_test_scan": {
        "control_plane_totals": control_totals,
        "quarantine_totals": quarantine_totals,
        "offenders": offenders,
        "per_crate": per_crate,
    },
    "cargo_check": {
        "command": f"{cargo_path} check --workspace --all-targets",
        "exit_code": check_exit,
        "duration_ms": int(check_ms_s),
        "passed": check_exit == 0,
    },
    "cargo_clippy": {
        "command": f"{cargo_path} clippy --workspace --all-targets -- -D warnings",
        "exit_code": clippy_exit,
        "duration_ms": int(clippy_ms_s),
        "passed": clippy_exit == 0,
    },
    "nextest": {
        "command": nextest_cmd,
        "exit_code": nextest_exit,
        "duration_ms": int(nextest_ms_s),
        "tests_run": nx_run,
        "passed_count": nx_passed,
        "failed_count": nx_failed,
        "skipped_count": nx_skipped,
        "passed": nextest_exit == 0,
    },
    "g1_to_g7_evidence": evidence,
    "self_pubkey_present": self_pubkey_present,
    "gap_config_check": {
        "command": f"{gap_bin} config check gap.toml",
        "exit_code": gap_exit,
        "passed": gap_exit == 0,
        "output": pathlib.Path(gap_log_path).read_text(encoding="utf-8", errors="replace").strip(),
    },
    "gap_doctor": {
        "command": f"{gap_bin} doctor --config gap.toml",
        "exit_code": gap_doctor_exit,
        "passed": gap_doctor_exit == 0,
        "output": pathlib.Path(gap_doctor_log_path).read_text(encoding="utf-8", errors="replace").strip(),
    },
    "self_receipt_verify": {
        "command": f"{omni_rust_bin} receipt verify docs/audit/evidence/self-receipt.vc.json --pubkey docs/audit/evidence/self-pubkey.pem",
        "exit_code": receipt_exit,
        "passed": receipt_exit == 0,
        "output": pathlib.Path(receipt_log_path).read_text(encoding="utf-8", errors="replace").strip(),
    },
    "g0_passed": g0_passed,
    "passed": all_passed,
}

pathlib.Path(g0_out_path).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

print()
print("=== Audit Summary ===")
print(f"G0 cargo check:     {'PASS' if check_exit == 0 else 'FAIL'} ({check_ms_s}ms)")
print(f"G0 cargo clippy:    {'PASS' if clippy_exit == 0 else 'FAIL'} ({clippy_ms_s}ms)")
print(f"G0 nextest ({mode}):  {'PASS' if nextest_exit == 0 else 'FAIL'} (run={nx_run}, passed={nx_passed}, failed={nx_failed}, skipped={nx_skipped}, {nextest_ms_s}ms)")
print(f"G0 forbid(unsafe):  {'PASS' if not forbid_missing else 'FAIL'} ({len(forbid_checked_roots)} crate roots checked, missing={len(forbid_missing)})")
print(f"G0 non-test scan:   unsafe={control_totals['unsafe']} unwrap={control_totals['unwrap']} expect={control_totals['expect']} panic={control_totals['panic']} (quarantine {quarantine_crate}: unsafe={quarantine_totals['unsafe']})")
if offenders:
    print("  offenders:", ", ".join(offenders))
if forbid_missing:
    print("  missing #![forbid(unsafe_code)]:", ", ".join(forbid_missing))
for gate_key in ("G1", "G2", "G3", "G4", "G5", "G6", "G7", "self_receipt"):
    ev = evidence[gate_key]
    status = "PASS" if ev["passed"] else "FAIL"
    print(f"{gate_key:12s}        {status}  ({ev['file']}: {ev['note']})")
print(f"self_pubkey:        {'PASS' if self_pubkey_present else 'FAIL'}  (docs/audit/evidence/self-pubkey.pem)")
print(f"gap config check:   {'PASS' if gap_exit == 0 else 'FAIL'}")
print(f"gap doctor:         {'PASS' if gap_doctor_exit == 0 else 'FAIL'}")
print(f"omni-rust receipt verify:  {'PASS' if receipt_exit == 0 else 'FAIL'}")
print(f"wrote:              {g0_out_path}")
print(f"OVERALL:            {'PASS' if all_passed else 'FAIL'}")

sys.exit(0 if all_passed else 1)
PY

if [[ "$AUDIT_EXIT" -ne 0 || "$OVERALL_PASS" -ne 1 ]]; then
    exit 1
fi

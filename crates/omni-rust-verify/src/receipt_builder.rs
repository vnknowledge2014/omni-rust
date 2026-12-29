//! W3C Verifiable Credential v2.0 verification receipt builder and offline verifier.
//!
//! Wraps [`omni_rust_core::receipt`] to aggregate [`TierCheckResultV1`] outcomes into a
//! BLAKE3-digested, Ed25519-signed receipt bundle with both SPKI PEM and raw hex
//! public keys for air-gapped offline verification.

use omni_rust_core::receipt::{
    ReceiptError, canonicalize_json, export_pubkey_hex, export_pubkey_pem,
    generate_keypair_from_seed, import_pubkey_pem_or_hex, sign_receipt, sign_receipt_at,
    verify_receipt,
};
use omni_rust_core::schema::{
    SCHEMA_VERSION, TierCheckResultV1, TierCheckStatus, VerificationReceiptV1, VerificationTier,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::VerifyError;

/// Aggregate counts computed across a list of [`TierCheckResultV1`] entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptSummaryCounts {
    /// Total number of recorded checks.
    pub total: usize,
    /// Number of checks with [`TierCheckStatus::Passed`].
    pub passed: usize,
    /// Number of checks with [`TierCheckStatus::Failed`].
    pub failed: usize,
    /// Number of checks with [`TierCheckStatus::SkippedToolMissing`].
    pub skipped_tool_missing: usize,
    /// Sum of individual check durations in milliseconds.
    pub total_duration_ms: u64,
}

impl ReceiptSummaryCounts {
    /// Computes aggregate check counts and total duration without panicking on overflow.
    #[must_use]
    pub fn from_checks(checks: &[TierCheckResultV1]) -> Self {
        let mut passed = 0usize;
        let mut failed = 0usize;
        let mut skipped_tool_missing = 0usize;
        let mut total_duration_ms = 0u64;

        for check in checks {
            match check.status {
                TierCheckStatus::Passed => passed += 1,
                TierCheckStatus::Failed => failed += 1,
                TierCheckStatus::SkippedToolMissing => skipped_tool_missing += 1,
            }
            total_duration_ms = total_duration_ms.saturating_add(check.duration_ms);
        }

        Self {
            total: checks.len(),
            passed,
            failed,
            skipped_tool_missing,
            total_duration_ms,
        }
    }
}

/// Signed W3C VC v2.0 receipt together with the issuer's public verification keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedReceiptBundleV1 {
    /// Signed W3C VC v2.0-shaped verification receipt.
    pub receipt: VerificationReceiptV1,
    /// RFC 7468 SPKI PEM-encoded Ed25519 public key.
    pub public_key_pem: String,
    /// 64-character lowercase hexadecimal raw Ed25519 public key.
    pub public_key_hex: String,
}

/// Aggregates `checks` into a `credentialSubject`, signs a W3C VC v2.0 receipt
/// using `Ed25519` over `BLAKE3` canonical JSON, and returns the receipt bundle.
///
/// # Errors
///
/// Returns [`VerifyError::InvalidInput`] if `workspace_name` or `issuer` is blank,
/// or [`VerifyError::Receipt`] / [`VerifyError::Json`] if serialization or signing fails.
pub fn build_and_sign_receipt(
    workspace_name: &str,
    tier: VerificationTier,
    checks: &[TierCheckResultV1],
    signing_seed: [u8; 32],
    issuer: &str,
) -> Result<SignedReceiptBundleV1, VerifyError> {
    build_and_sign_receipt_impl(workspace_name, tier, checks, signing_seed, issuer, None)
}

/// Deterministic variant of [`build_and_sign_receipt`] accepting an explicit RFC 3339
/// issuance timestamp (useful for reproducible test vectors and audits).
///
/// # Errors
///
/// Returns [`VerifyError::InvalidInput`] if `workspace_name`, `issuer`, or
/// `issuance_date` is blank, or [`VerifyError::Receipt`] / [`VerifyError::Json`]
/// if serialization or signing fails.
pub fn build_and_sign_receipt_at(
    workspace_name: &str,
    tier: VerificationTier,
    checks: &[TierCheckResultV1],
    signing_seed: [u8; 32],
    issuer: &str,
    issuance_date: &str,
) -> Result<SignedReceiptBundleV1, VerifyError> {
    if issuance_date.trim().is_empty() {
        return Err(VerifyError::InvalidInput(
            "issuance_date must not be empty".to_owned(),
        ));
    }
    build_and_sign_receipt_impl(
        workspace_name,
        tier,
        checks,
        signing_seed,
        issuer,
        Some(issuance_date.trim()),
    )
}

fn build_and_sign_receipt_impl(
    workspace_name: &str,
    tier: VerificationTier,
    checks: &[TierCheckResultV1],
    signing_seed: [u8; 32],
    issuer: &str,
    issuance_date: Option<&str>,
) -> Result<SignedReceiptBundleV1, VerifyError> {
    let ws = workspace_name.trim();
    if ws.is_empty() {
        return Err(VerifyError::InvalidInput(
            "workspace_name must not be empty".to_owned(),
        ));
    }
    let iss = issuer.trim();
    if iss.is_empty() {
        return Err(VerifyError::InvalidInput(
            "issuer must not be empty".to_owned(),
        ));
    }

    let counts = ReceiptSummaryCounts::from_checks(checks);
    let checks_json: Value = serde_json::to_value(checks)?;
    let subject = json!({
        "schemaVersion": SCHEMA_VERSION,
        "workspace": ws,
        "requestedTier": tier,
        "allRequiredPassed": counts.failed == 0,
        "counts": {
            "total": counts.total,
            "passed": counts.passed,
            "failed": counts.failed,
            "skippedToolMissing": counts.skipped_tool_missing,
        },
        "totalDurationMs": counts.total_duration_ms,
        "checks": checks_json,
    });

    let canonical_subject = canonicalize_json(&subject)?;
    let receipt_id = format!(
        "urn:omni-rust:receipt:{:016x}",
        fnv1a_64(canonical_subject.as_bytes())
    );

    let (signing_key, verifying_key) = generate_keypair_from_seed(signing_seed);
    let receipt = match issuance_date {
        Some(ts) => sign_receipt_at(&receipt_id, iss, ts, subject, &signing_key)?,
        None => sign_receipt(&receipt_id, iss, subject, &signing_key)?,
    };

    Ok(SignedReceiptBundleV1 {
        receipt,
        public_key_pem: export_pubkey_pem(&verifying_key),
        public_key_hex: export_pubkey_hex(&verifying_key),
    })
}

/// Verifies a [`VerificationReceiptV1`] offline against an Ed25519 public key
/// encoded as either RFC 7468 SPKI PEM or 64-character hexadecimal.
///
/// Fails closed on any single-byte tampering of the credential body, metadata,
/// BLAKE3 digest, or Ed25519 signature.
///
/// # Errors
///
/// Returns [`VerifyError::Receipt`] (wrapping [`ReceiptError`]) if key decoding,
/// digest matching, proof metadata verification, or strict Ed25519 verification fails.
pub fn verify_receipt_offline(
    receipt: &VerificationReceiptV1,
    pubkey_pem_or_hex: &str,
) -> Result<(), VerifyError> {
    let pubkey_bytes = import_pubkey_pem_or_hex(pubkey_pem_or_hex)?;
    verify_receipt(receipt, &pubkey_bytes).map_err(VerifyError::from)
}

/// Extracts the [`ReceiptSummaryCounts`] recorded inside a receipt's `credentialSubject`.
///
/// Returns `None` if the expected count fields are absent or malformed.
#[must_use]
pub fn read_receipt_counts(receipt: &VerificationReceiptV1) -> Option<ReceiptSummaryCounts> {
    let counts = receipt.credential_subject.get("counts")?;
    let total = usize::try_from(counts.get("total")?.as_u64()?).ok()?;
    let passed = usize::try_from(counts.get("passed")?.as_u64()?).ok()?;
    let failed = usize::try_from(counts.get("failed")?.as_u64()?).ok()?;
    let skipped_tool_missing = usize::try_from(counts.get("skippedToolMissing")?.as_u64()?).ok()?;
    let total_duration_ms = receipt
        .credential_subject
        .get("totalDurationMs")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some(ReceiptSummaryCounts {
        total,
        passed,
        failed,
        skipped_tool_missing,
        total_duration_ms,
    })
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Flips the hex representation of a single byte (XOR `0x01`) inside a lowercase
/// hexadecimal digest/signature string, returning `None` if the string is invalid or empty.
///
/// Useful for fail-closed tamper audits inside tests and verification harnesses.
#[must_use]
pub fn _debug_flip_hex_byte(hex_str: &str, byte_index: usize) -> Option<String> {
    let bytes = hex_str.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let pos = byte_index.checked_mul(2)?;
    let hi = hex_nibble(*bytes.get(pos)?)?;
    let lo = hex_nibble(*bytes.get(pos + 1)?)?;
    let flipped = ((hi << 4) | lo) ^ 0x01;
    let mut out = hex_str.to_owned();
    let replacement = format!("{flipped:02x}");
    out.replace_range(pos..pos + 2, &replacement);
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Checks whether a [`VerifyError`] represents a cryptographic receipt verification failure.
#[must_use]
pub fn is_receipt_tamper_error(err: &VerifyError) -> bool {
    matches!(
        err,
        VerifyError::Receipt(
            ReceiptError::DigestMismatch { .. }
                | ReceiptError::InvalidSignature
                | ReceiptError::InvalidSignatureEncoding(_)
                | ReceiptError::ProofMetadataMismatch(_)
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_checks() -> Vec<TierCheckResultV1> {
        vec![
            TierCheckResultV1 {
                tier: VerificationTier::L0,
                check_name: "arch_lint".to_owned(),
                status: TierCheckStatus::Passed,
                summary: "0 errors".to_owned(),
                duration_ms: 12,
                details: json!({"errors": 0}),
            },
            TierCheckResultV1 {
                tier: VerificationTier::L2,
                check_name: "dst_wal".to_owned(),
                status: TierCheckStatus::Passed,
                summary: "32 seeds clean".to_owned(),
                duration_ms: 48,
                details: json!({"seeds": 32}),
            },
            TierCheckResultV1 {
                tier: VerificationTier::L3,
                check_name: "kani".to_owned(),
                status: TierCheckStatus::SkippedToolMissing,
                summary: "cargo-kani not installed".to_owned(),
                duration_ms: 2,
                details: json!({"installHint": "cargo install --locked kani-verifier"}),
            },
        ]
    }

    #[test]
    fn signs_and_verifies_offline_with_pem_and_hex() {
        let checks = sample_checks();
        let seed = [0x42u8; 32];
        let bundle = build_and_sign_receipt(
            "demo-ws",
            VerificationTier::L3,
            &checks,
            seed,
            "did:example:omni-rust",
        )
        .unwrap();

        assert_eq!(bundle.public_key_hex.len(), 64);
        assert!(bundle.public_key_pem.contains("BEGIN PUBLIC KEY"));
        assert_eq!(
            read_receipt_counts(&bundle.receipt),
            Some(ReceiptSummaryCounts {
                total: 3,
                passed: 2,
                failed: 0,
                skipped_tool_missing: 1,
                total_duration_ms: 62,
            })
        );
        assert_eq!(
            bundle.receipt.credential_subject.get("allRequiredPassed"),
            Some(&Value::Bool(true))
        );

        verify_receipt_offline(&bundle.receipt, &bundle.public_key_pem).unwrap();
        verify_receipt_offline(&bundle.receipt, &bundle.public_key_hex).unwrap();
    }

    #[test]
    fn rejects_tampered_subject_and_proof_value() {
        let checks = sample_checks();
        let bundle = build_and_sign_receipt_at(
            "demo-ws",
            VerificationTier::L2,
            &checks,
            [0x19u8; 32],
            "did:example:issuer",
            "2026-12-29T12:00:00Z",
        )
        .unwrap();

        let mut bad_subject = bundle.receipt.clone();
        bad_subject.credential_subject["workspace"] = Value::String("demo-wt".to_owned());
        let err = verify_receipt_offline(&bad_subject, &bundle.public_key_hex).unwrap_err();
        assert!(is_receipt_tamper_error(&err), "unexpected error: {err}");

        let mut bad_sig = bundle.receipt.clone();
        bad_sig.proof.proof_value = _debug_flip_hex_byte(&bad_sig.proof.proof_value, 0).unwrap();
        let err = verify_receipt_offline(&bad_sig, &bundle.public_key_pem).unwrap_err();
        assert!(is_receipt_tamper_error(&err), "unexpected error: {err}");

        let (_, other_vk) = generate_keypair_from_seed([0x99u8; 32]);
        let other_hex = export_pubkey_hex(&other_vk);
        assert!(verify_receipt_offline(&bundle.receipt, &other_hex).is_err());
    }

    #[test]
    fn tracks_failed_check_in_counts_and_all_required_passed() {
        let mut checks = sample_checks();
        checks.push(TierCheckResultV1 {
            tier: VerificationTier::L1,
            check_name: "unit_tests".to_owned(),
            status: TierCheckStatus::Failed,
            summary: "1 failure".to_owned(),
            duration_ms: 90,
            details: json!({"failed": 1}),
        });
        let bundle = build_and_sign_receipt(
            "broken-ws",
            VerificationTier::L1,
            &checks,
            [0x07u8; 32],
            "did:example:ci",
        )
        .unwrap();
        assert_eq!(
            bundle.receipt.credential_subject.get("allRequiredPassed"),
            Some(&Value::Bool(false))
        );
        assert_eq!(
            read_receipt_counts(&bundle.receipt),
            Some(ReceiptSummaryCounts {
                total: 4,
                passed: 2,
                failed: 1,
                skipped_tool_missing: 1,
                total_duration_ms: 152,
            })
        );
    }

    #[test]
    fn rejects_empty_workspace_or_issuer() {
        let err = build_and_sign_receipt("  ", VerificationTier::L0, &[], [0u8; 32], "did:a")
            .unwrap_err();
        assert!(matches!(err, VerifyError::InvalidInput(_)));
        let err =
            build_and_sign_receipt("ws", VerificationTier::L0, &[], [0u8; 32], "").unwrap_err();
        assert!(matches!(err, VerifyError::InvalidInput(_)));
    }
}

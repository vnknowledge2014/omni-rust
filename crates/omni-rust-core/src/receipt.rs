//! Pure-Rust W3C VC v2.0-shaped receipts signed with Ed25519 over BLAKE3 canonical JSON.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::{SecondsFormat, Utc};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::schema::{ReceiptProofV1, VerificationReceiptV1};

/// DER SubjectPublicKeyInfo (SPKI) prefix for a raw 32-byte Ed25519 public key.
pub const ED25519_SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

/// Proof type recorded in [`ReceiptProofV1::proof_type`].
pub const PROOF_TYPE: &str = "DataIntegrityProof";

/// Cryptosuite identifier recorded in [`ReceiptProofV1::cryptosuite`].
pub const CRYPTOSUITE: &str = "ed25519-blake3-jcs-2026";

/// Proof purpose recorded in [`ReceiptProofV1::proof_purpose`].
pub const PROOF_PURPOSE: &str = "assertionMethod";

/// W3C Verifiable Credentials v2.0 JSON-LD context URI.
pub const VC_CONTEXT_V2: &str = "https://www.w3.org/ns/credentials/v2";

/// Errors produced during canonicalization, key import, signing, or receipt verification.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReceiptError {
    /// Failed to serialize JSON canonically.
    #[error("canonical JSON serialization failed: {0}")]
    Serialization(String),
    /// Public key material could not be decoded from PEM or hex.
    #[error("invalid public key encoding: {0}")]
    InvalidKeyEncoding(String),
    /// Public key bytes failed length or Ed25519 curve validation.
    #[error("invalid Ed25519 public key: {0}")]
    InvalidKey(String),
    /// Proof signature could not be decoded as 64 lowercase hex bytes.
    #[error("invalid signature encoding: {0}")]
    InvalidSignatureEncoding(String),
    /// Proof digest did not match the recomputed BLAKE3 hash of canonical JSON.
    #[error("BLAKE3 digest mismatch: expected {expected}, found {found}")]
    DigestMismatch {
        /// Digest computed from the receipt body.
        expected: String,
        /// Digest claimed in `proof.blake3Digest`.
        found: String,
    },
    /// Proof metadata (`type`, `cryptosuite`, `proofPurpose`, or `verificationMethod`) did not match.
    #[error("proof metadata mismatch: {0}")]
    ProofMetadataMismatch(String),
    /// Ed25519 signature verification failed.
    #[error("Ed25519 signature verification failed")]
    InvalidSignature,
}

/// Generates a deterministic Ed25519 keypair from a 32-byte seed.
#[must_use]
pub fn generate_keypair_from_seed(seed: [u8; 32]) -> (SigningKey, VerifyingKey) {
    let signing_key = SigningKey::from_bytes(&seed);
    let verifying_key = signing_key.verifying_key();
    (signing_key, verifying_key)
}

/// Exports an Ed25519 public key as 64 lowercase hexadecimal characters.
#[must_use]
pub fn export_pubkey_hex(verifying_key: &VerifyingKey) -> String {
    hex::encode(verifying_key.to_bytes())
}

/// Exports an Ed25519 public key as an RFC 7468 PEM-encoded DER SPKI block.
#[must_use]
pub fn export_pubkey_pem(verifying_key: &VerifyingKey) -> String {
    let mut der = Vec::with_capacity(ED25519_SPKI_PREFIX.len() + 32);
    der.extend_from_slice(&ED25519_SPKI_PREFIX);
    der.extend_from_slice(&verifying_key.to_bytes());
    let b64 = BASE64_STANDARD.encode(der);

    let mut pem = String::from("-----BEGIN PUBLIC KEY-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        if let Ok(line) = std::str::from_utf8(chunk) {
            pem.push_str(line);
            pem.push('\n');
        }
    }
    pem.push_str("-----END PUBLIC KEY-----\n");
    pem
}

/// Imports a raw 32-byte Ed25519 public key from either SPKI PEM or 64-char hex.
pub fn import_pubkey_pem_or_hex(input: &str) -> Result<[u8; 32], ReceiptError> {
    let trimmed = input.trim();
    if trimmed.contains("-----BEGIN PUBLIC KEY-----") {
        let mut lines = trimmed.lines().map(str::trim);
        if lines.next() != Some("-----BEGIN PUBLIC KEY-----") {
            return Err(ReceiptError::InvalidKeyEncoding(
                "unexpected PEM header".to_owned(),
            ));
        }
        let mut b64 = String::new();
        let mut saw_footer = false;
        for line in lines {
            if line == "-----END PUBLIC KEY-----" {
                saw_footer = true;
                break;
            }
            if line.is_empty() {
                continue;
            }
            b64.push_str(line);
        }
        if !saw_footer {
            return Err(ReceiptError::InvalidKeyEncoding(
                "missing PEM footer".to_owned(),
            ));
        }
        let der = BASE64_STANDARD
            .decode(b64.as_bytes())
            .map_err(|err| ReceiptError::InvalidKeyEncoding(err.to_string()))?;
        if der.len() != ED25519_SPKI_PREFIX.len() + 32 {
            return Err(ReceiptError::InvalidKey(format!(
                "expected {} DER SPKI bytes, got {}",
                ED25519_SPKI_PREFIX.len() + 32,
                der.len()
            )));
        }
        let (prefix, key_slice) = der.split_at(ED25519_SPKI_PREFIX.len());
        if prefix != ED25519_SPKI_PREFIX {
            return Err(ReceiptError::InvalidKey(
                "DER SPKI prefix does not match Ed25519 OID".to_owned(),
            ));
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(key_slice);
        // Reject invalid curve encodings early.
        let _ = VerifyingKey::from_bytes(&key)
            .map_err(|err| ReceiptError::InvalidKey(err.to_string()))?;
        return Ok(key);
    }

    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ReceiptError::InvalidKeyEncoding(
            "expected SPKI PEM block or 64-character hex public key".to_owned(),
        ));
    }
    let bytes =
        hex::decode(trimmed).map_err(|err| ReceiptError::InvalidKeyEncoding(err.to_string()))?;
    let key: [u8; 32] = bytes
        .try_into()
        .map_err(|_| ReceiptError::InvalidKey("decoded hex key was not 32 bytes".to_owned()))?;
    let _ =
        VerifyingKey::from_bytes(&key).map_err(|err| ReceiptError::InvalidKey(err.to_string()))?;
    Ok(key)
}

/// Serializes any [`serde_json::Value`] into compact canonical JSON with recursively sorted object keys.
pub fn canonicalize_json(value: &Value) -> Result<String, ReceiptError> {
    let mut out = String::new();
    write_canonical_value(value, &mut out)?;
    Ok(out)
}

fn write_canonical_value(value: &Value, out: &mut String) -> Result<(), ReceiptError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(num) => {
            if num.is_f64() && num.as_f64() == Some(0.0) {
                out.push('0');
            } else {
                let encoded = serde_json::to_string(num)
                    .map_err(|err| ReceiptError::Serialization(err.to_string()))?;
                out.push_str(&encoded);
            }
        }
        Value::String(s) => {
            let encoded = serde_json::to_string(s)
                .map_err(|err| ReceiptError::Serialization(err.to_string()))?;
            out.push_str(&encoded);
        }
        Value::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_value(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let sorted: BTreeMap<&str, &Value> = map.iter().map(|(k, v)| (k.as_str(), v)).collect();
            out.push('{');
            for (idx, (k, v)) in sorted.into_iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                let encoded_key = serde_json::to_string(k)
                    .map_err(|err| ReceiptError::Serialization(err.to_string()))?;
                out.push_str(&encoded_key);
                out.push(':');
                write_canonical_value(v, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// Computes the canonical unsigned credential payload JSON value for hashing and signing.
#[must_use]
pub fn unsigned_payload(
    context: &[String],
    vc_type: &[String],
    id: &str,
    issuer: &str,
    issuance_date: &str,
    credential_subject: &Value,
) -> Value {
    let mut map = Map::new();
    map.insert(
        "@context".to_owned(),
        Value::Array(context.iter().cloned().map(Value::String).collect()),
    );
    map.insert(
        "type".to_owned(),
        Value::Array(vc_type.iter().cloned().map(Value::String).collect()),
    );
    map.insert("id".to_owned(), Value::String(id.to_owned()));
    map.insert("issuer".to_owned(), Value::String(issuer.to_owned()));
    map.insert(
        "issuanceDate".to_owned(),
        Value::String(issuance_date.to_owned()),
    );
    map.insert("credentialSubject".to_owned(), credential_subject.clone());
    Value::Object(map)
}

/// Signs a W3C VC v2.0-shaped [`VerificationReceiptV1`] using the current UTC timestamp.
pub fn sign_receipt(
    id: &str,
    issuer: &str,
    subject: Value,
    signing_key: &SigningKey,
) -> Result<VerificationReceiptV1, ReceiptError> {
    let issuance_date = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    sign_receipt_at(id, issuer, &issuance_date, subject, signing_key)
}

/// Signs a [`VerificationReceiptV1`] with an explicit RFC 3339 issuance timestamp (useful for deterministic tests).
pub fn sign_receipt_at(
    id: &str,
    issuer: &str,
    issuance_date: &str,
    subject: Value,
    signing_key: &SigningKey,
) -> Result<VerificationReceiptV1, ReceiptError> {
    let context = vec![VC_CONTEXT_V2.to_owned()];
    let vc_type = vec![
        "VerifiableCredential".to_owned(),
        "OmniRustVerificationReceipt".to_owned(),
    ];
    let payload = unsigned_payload(&context, &vc_type, id, issuer, issuance_date, &subject);
    let canonical = canonicalize_json(&payload)?;
    let digest = blake3::hash(canonical.as_bytes());
    let signature = signing_key.sign(digest.as_bytes());
    let pub_hex = export_pubkey_hex(&signing_key.verifying_key());

    Ok(VerificationReceiptV1 {
        context,
        vc_type,
        id: id.to_owned(),
        issuer: issuer.to_owned(),
        issuance_date: issuance_date.to_owned(),
        credential_subject: subject,
        proof: ReceiptProofV1 {
            proof_type: PROOF_TYPE.to_owned(),
            cryptosuite: CRYPTOSUITE.to_owned(),
            proof_purpose: PROOF_PURPOSE.to_owned(),
            verification_method: format!("urn:omni-rust:ed25519:{pub_hex}"),
            blake3_digest: hex::encode(digest.as_bytes()),
            proof_value: hex::encode(signature.to_bytes()),
        },
    })
}

/// Verifies a [`VerificationReceiptV1`] offline against a raw 32-byte Ed25519 public key.
///
/// Fails closed on any single-byte mutation of the credential body, issuer, date,
/// context, type, proof metadata, BLAKE3 digest, or Ed25519 signature.
pub fn verify_receipt(
    receipt: &VerificationReceiptV1,
    pubkey_bytes: &[u8; 32],
) -> Result<(), ReceiptError> {
    let verifying_key = VerifyingKey::from_bytes(pubkey_bytes)
        .map_err(|err| ReceiptError::InvalidKey(err.to_string()))?;

    if receipt.proof.proof_type != PROOF_TYPE {
        return Err(ReceiptError::ProofMetadataMismatch(format!(
            "unexpected proof type '{}'",
            receipt.proof.proof_type
        )));
    }
    if receipt.proof.cryptosuite != CRYPTOSUITE {
        return Err(ReceiptError::ProofMetadataMismatch(format!(
            "unexpected cryptosuite '{}'",
            receipt.proof.cryptosuite
        )));
    }
    if receipt.proof.proof_purpose != PROOF_PURPOSE {
        return Err(ReceiptError::ProofMetadataMismatch(format!(
            "unexpected proofPurpose '{}'",
            receipt.proof.proof_purpose
        )));
    }
    let expected_method = format!("urn:omni-rust:ed25519:{}", hex::encode(pubkey_bytes));
    if receipt.proof.verification_method != expected_method {
        return Err(ReceiptError::ProofMetadataMismatch(format!(
            "unexpected verificationMethod '{}'",
            receipt.proof.verification_method
        )));
    }

    let payload = unsigned_payload(
        &receipt.context,
        &receipt.vc_type,
        &receipt.id,
        &receipt.issuer,
        &receipt.issuance_date,
        &receipt.credential_subject,
    );
    let canonical = canonicalize_json(&payload)?;
    let expected_digest = blake3::hash(canonical.as_bytes());
    let expected_digest_hex = hex::encode(expected_digest.as_bytes());

    if receipt.proof.blake3_digest != expected_digest_hex {
        return Err(ReceiptError::DigestMismatch {
            expected: expected_digest_hex,
            found: receipt.proof.blake3_digest.clone(),
        });
    }

    let sig_hex = &receipt.proof.proof_value;
    if sig_hex.len() != 128
        || !sig_hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(ReceiptError::InvalidSignatureEncoding(
            "expected 128 lowercase hex characters".to_owned(),
        ));
    }
    let sig_bytes = hex::decode(sig_hex)
        .map_err(|err| ReceiptError::InvalidSignatureEncoding(err.to_string()))?;
    let sig_array: [u8; 64] = sig_bytes.try_into().map_err(|_| {
        ReceiptError::InvalidSignatureEncoding("decoded signature was not 64 bytes".to_owned())
    })?;
    let signature = Signature::from_bytes(&sig_array);

    verifying_key
        .verify_strict(expected_digest.as_bytes(), &signature)
        .map_err(|_| ReceiptError::InvalidSignature)
}

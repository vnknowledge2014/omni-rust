//! Integration and property tests for `omni-rust-core`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use omni_rust_core::hardware::HardwareProfile;
use omni_rust_core::receipt::{
    ReceiptError, canonicalize_json, export_pubkey_hex, export_pubkey_pem,
    generate_keypair_from_seed, import_pubkey_pem_or_hex, sign_receipt_at, verify_receipt,
};
use omni_rust_core::schema::{Edition, RustVersion, SCHEMA_VERSION, VerificationReceiptV1};
use omni_rust_core::version_catalog::{
    FeatureCompatStatus, all_features, available_for, check_feature_compat, migration_recipes,
};
use proptest::prelude::*;
use serde_json::{Value, json};

#[test]
fn rust_version_parse_order_and_display() {
    assert_eq!(SCHEMA_VERSION, "1.0.0");
    let v170: RustVersion = "1.70".parse().unwrap();
    let v188: RustVersion = "1.88.0".parse().unwrap();
    let v1100: RustVersion = "v1.100.1-nightly".parse().unwrap();
    assert_eq!(v170, RustVersion::new(1, 70, 0));
    assert_eq!(v188.to_string(), "1.88.0");
    assert_eq!(v1100, RustVersion::new(1, 100, 1));
    assert!(v170 < v188 && v188 < v1100);

    for bad in ["", "1", "1.2.3.4", "1.x.0", "abc", "1.-2.0", "1.2."] {
        assert!(bad.parse::<RustVersion>().is_err(), "should reject {bad:?}");
    }
}

#[test]
fn edition_roundtrip() {
    for ed in [
        Edition::E2015,
        Edition::E2018,
        Edition::E2021,
        Edition::E2024,
    ] {
        let s = ed.to_string();
        assert_eq!(s, ed.as_str());
        assert_eq!(s.parse::<Edition>().unwrap(), ed);
        let json = serde_json::to_string(&ed).unwrap();
        assert_eq!(json, format!("\"{s}\""));
        assert_eq!(serde_json::from_str::<Edition>(&json).unwrap(), ed);
    }
    assert!("2027".parse::<Edition>().is_err());
    assert_eq!(Edition::E2024.min_rustc(), RustVersion::new(1, 85, 0));
}

#[test]
fn hardware_detect_and_catalog() {
    let host = HardwareProfile::detect();
    assert!(host.logical_cores >= 1);
    assert!(host.cache_line_bytes == 64 || host.cache_line_bytes == 128);
    assert!(!host.host_arch.is_empty());
    assert!(!host.host_os.is_empty());
    assert!(!host.host_mcpu_hint.is_empty());

    let expected_ids = [
        "x86_64-skylake",
        "x86_64-znver4",
        "aarch64-apple-m3",
        "aarch64-neoverse-v2",
        "riscv64-rvv",
        "wasm32-simd128",
    ];
    for id in expected_ids {
        assert!(
            HardwareProfile::find_target_profile(id).is_some(),
            "missing target profile {id}"
        );
    }
    assert_eq!(HardwareProfile::catalog().len(), expected_ids.len());
    assert!(HardwareProfile::find_target_profile("nonexistent-cpu").is_none());
}

#[test]
fn version_catalog_filtering_compat_and_migrations() {
    let v170 = RustVersion::new(1, 70, 0);
    let v180 = RustVersion::new(1, 80, 0);
    let v185 = RustVersion::new(1, 85, 0);
    let v188 = RustVersion::new(1, 88, 0);
    let v1100 = RustVersion::new(1, 100, 0);

    let f170 = available_for(v170, Edition::E2021);
    assert!(f170.iter().any(|f| f.id == "once_lock"));
    assert!(!f170.iter().any(|f| f.id == "lazy_lock"));
    assert!(!f170.iter().any(|f| f.id == "let_chains"));

    let f188_e2021 = available_for(v188, Edition::E2021);
    assert!(f188_e2021.iter().any(|f| f.id == "unsigned_is_multiple_of"));
    assert!(!f188_e2021.iter().any(|f| f.id == "let_chains"));

    let f188_e2024 = available_for(v188, Edition::E2024);
    assert!(f188_e2024.iter().any(|f| f.id == "let_chains"));
    assert!(f188_e2024.iter().any(|f| f.id == "edition_2024_rpit"));
    assert!(f188_e2024.iter().any(|f| f.id == "unsafe_extern_blocks"));
    assert!(f188_e2024.iter().any(|f| f.id == "unsafe_no_mangle"));

    let f1100 = available_for(v1100, Edition::E2024);
    assert_eq!(f1100.len(), all_features().len());
    assert!(f1100.iter().any(|f| f.id == "rustc_public_mir"));

    assert_eq!(
        check_feature_compat("once_lock", v170, Edition::E2018),
        FeatureCompatStatus::Available
    );
    assert_eq!(
        check_feature_compat("lazy_lock", v170, Edition::E2021),
        FeatureCompatStatus::NeedsNewerRustc {
            required: v180,
            current: v170,
        }
    );
    assert_eq!(
        check_feature_compat("let_chains", v188, Edition::E2021),
        FeatureCompatStatus::NeedsEdition {
            required: Edition::E2024,
            current: Edition::E2021,
        }
    );
    assert_eq!(
        check_feature_compat("edition_2024_rpit", v180, Edition::E2021),
        FeatureCompatStatus::NeedsBoth {
            required_rustc: v185,
            current_rustc: v180,
            required_edition: Edition::E2024,
            current_edition: Edition::E2021,
        }
    );
    assert_eq!(
        check_feature_compat("does_not_exist", v1100, Edition::E2024),
        FeatureCompatStatus::UnknownFeature
    );

    let recipes = migration_recipes(v170, v188, Edition::E2024);
    assert!(recipes.iter().any(|r| r.id == "lazy-static-to-lazylock"));
    assert!(recipes.iter().any(|r| r.id == "allow-to-expect-lint"));
    assert!(recipes.iter().any(|r| r.id == "extern-to-unsafe-extern"));
    assert!(
        recipes
            .iter()
            .any(|r| r.id == "nested-if-let-to-let-chains")
    );
    assert!(!recipes.iter().any(|r| r.id == "once-cell-to-std-oncelock"));
}

#[test]
fn canonical_json_sorts_keys_recursively() {
    let a = json!({
        "z": 1,
        "a": { "d": true, "b": [ { "y": 2, "x": 1 }, "ok" ] },
        "m": null
    });
    let b = json!({
        "m": null,
        "a": { "b": [ { "x": 1, "y": 2 }, "ok" ], "d": true },
        "z": 1
    });
    let ca = canonicalize_json(&a).unwrap();
    let cb = canonicalize_json(&b).unwrap();
    assert_eq!(ca, cb);
    assert_eq!(
        ca,
        r#"{"a":{"b":[{"x":1,"y":2},"ok"],"d":true},"m":null,"z":1}"#
    );
}

#[test]
fn receipt_key_export_import_and_sign_verify() {
    let (sk, vk) = generate_keypair_from_seed([0x42u8; 32]);
    let hex_pk = export_pubkey_hex(&vk);
    let pem_pk = export_pubkey_pem(&vk);
    assert_eq!(hex_pk.len(), 64);
    assert!(pem_pk.starts_with("-----BEGIN PUBLIC KEY-----\n"));
    assert!(pem_pk.ends_with("-----END PUBLIC KEY-----\n"));

    let from_hex = import_pubkey_pem_or_hex(&hex_pk).unwrap();
    let from_pem = import_pubkey_pem_or_hex(&pem_pk).unwrap();
    assert_eq!(from_hex, vk.to_bytes());
    assert_eq!(from_pem, vk.to_bytes());

    // Wrong key encodings fail closed.
    assert!(import_pubkey_pem_or_hex("deadbeef").is_err());
    assert!(import_pubkey_pem_or_hex(&pem_pk.replace("BEGIN", "BAD")).is_err());
    let wrong_spki = pem_pk.replacen("MCow", "MDow", 1);
    assert!(import_pubkey_pem_or_hex(&wrong_spki).is_err());

    let receipt = sign_receipt_at(
        "urn:omni-rust:receipt:001",
        "did:omni-rust:local-verifier",
        "2026-12-29T18:00:00Z",
        json!({ "gate": "G0", "passed": true, "crates": 12 }),
        &sk,
    )
    .unwrap();

    // JSON round-trip with W3C VC v2.0 field names.
    let serialized = serde_json::to_string(&receipt).unwrap();
    assert!(serialized.contains("\"@context\""));
    assert!(serialized.contains("\"credentialSubject\""));
    assert!(serialized.contains("\"blake3Digest\""));
    assert!(serialized.contains("\"proofValue\""));
    let decoded: VerificationReceiptV1 = serde_json::from_str(&serialized).unwrap();
    assert!(verify_receipt(&decoded, &from_pem).is_ok());

    // Wrong public key rejects.
    let (_, other_vk) = generate_keypair_from_seed([0x99u8; 32]);
    assert!(matches!(
        verify_receipt(&receipt, &other_vk.to_bytes()),
        Err(ReceiptError::ProofMetadataMismatch(_))
    ));
}

fn flip_one_hex_char(s: &str, idx: usize) -> String {
    let mut bytes = s.as_bytes().to_vec();
    bytes[idx] = match bytes[idx] {
        b'0' => b'1',
        _ => b'0',
    };
    String::from_utf8(bytes).unwrap()
}

#[test]
fn receipt_rejects_any_one_byte_tamper() {
    let (sk, vk) = generate_keypair_from_seed([0x17u8; 32]);
    let pk = vk.to_bytes();
    let base = sign_receipt_at(
        "urn:omni-rust:receipt:tamper-test",
        "did:omni-rust:verifier",
        "2026-12-29T18:00:00Z",
        json!({ "summary": "all green", "count": 42 }),
        &sk,
    )
    .unwrap();
    assert!(verify_receipt(&base, &pk).is_ok());

    // 1. Mutate subject by 1 byte.
    let mut t_subject = base.clone();
    t_subject.credential_subject = json!({ "summary": "all greeN", "count": 42 });
    assert!(matches!(
        verify_receipt(&t_subject, &pk),
        Err(ReceiptError::DigestMismatch { .. })
    ));

    // 2. Mutate issuer by 1 byte.
    let mut t_issuer = base.clone();
    t_issuer.issuer = "did:omni-rust:verifieR".to_owned();
    assert!(matches!(
        verify_receipt(&t_issuer, &pk),
        Err(ReceiptError::DigestMismatch { .. })
    ));

    // 3. Mutate issuance_date by 1 byte.
    let mut t_date = base.clone();
    t_date.issuance_date = "2026-12-29T18:00:01Z".to_owned();
    assert!(matches!(
        verify_receipt(&t_date, &pk),
        Err(ReceiptError::DigestMismatch { .. })
    ));

    // 4. Mutate BLAKE3 digest by 1 hex nibble.
    let mut t_digest = base.clone();
    t_digest.proof.blake3_digest = flip_one_hex_char(&base.proof.blake3_digest, 0);
    assert!(matches!(
        verify_receipt(&t_digest, &pk),
        Err(ReceiptError::DigestMismatch { .. })
    ));

    // 5. Mutate Ed25519 signature by 1 hex nibble.
    let mut t_sig = base.clone();
    t_sig.proof.proof_value = flip_one_hex_char(&base.proof.proof_value, 10);
    assert!(matches!(
        verify_receipt(&t_sig, &pk),
        Err(ReceiptError::InvalidSignature)
    ));

    // 6. Uppercase signature hex rejected.
    let mut t_upper = base.clone();
    t_upper.proof.proof_value = base.proof.proof_value.to_ascii_uppercase();
    assert!(matches!(
        verify_receipt(&t_upper, &pk),
        Err(ReceiptError::InvalidSignatureEncoding(_))
    ));
}

fn arb_json_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        "[a-zA-Z0-9 _:-]{0,16}".prop_map(Value::String),
    ];
    leaf.prop_recursive(3, 24, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
            prop::collection::vec(("[a-z]{1,6}", inner), 0..5).prop_map(|pairs| {
                let mut m = serde_json::Map::new();
                for (k, v) in pairs {
                    m.insert(k, v);
                }
                Value::Object(m)
            }),
        ]
    })
}

proptest! {
    #[test]
    fn canonical_json_is_idempotent_and_roundtrips(val in arb_json_value()) {
        let c1 = canonicalize_json(&val).unwrap();
        let reparsed: Value = serde_json::from_str(&c1).unwrap();
        let c2 = canonicalize_json(&reparsed).unwrap();
        prop_assert_eq!(c1, c2);
    }

    #[test]
    fn receipt_sign_verify_roundtrips_for_arbitrary_seed_and_subject(
        seed in any::<[u8; 32]>(),
        sig_byte_idx in 0usize..128,
        subject in arb_json_value(),
    ) {
        let (sk, vk) = generate_keypair_from_seed(seed);
        let pk = vk.to_bytes();
        let receipt = sign_receipt_at(
            "urn:omni-rust:receipt:prop",
            "did:omni-rust:prop",
            "2026-12-29T18:00:00Z",
            subject,
            &sk,
        ).unwrap();
        prop_assert!(verify_receipt(&receipt, &pk).is_ok());

        let mut tampered = receipt;
        tampered.proof.proof_value = flip_one_hex_char(&tampered.proof.proof_value, sig_byte_idx);
        prop_assert!(verify_receipt(&tampered, &pk).is_err());
    }
}

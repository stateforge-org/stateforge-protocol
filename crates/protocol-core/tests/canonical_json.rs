use std::path::Path;

use serde_json::{Value, json};
use stateforge_protocol_core::sfp::canonical_json::{self, CanonicalJsonError};
use stateforge_protocol_core::sfp::fingerprint::sha256_fingerprint;

#[test]
fn canonical_bytes_and_fingerprints_match_shared_vectors() {
    let fixtures = Path::new(env!("STATEFORGE_PROTOCOL_REPOSITORY_ROOT"))
        .join("tests/fixtures/conformance/canonical-json.json");
    let source = std::fs::read_to_string(fixtures).expect("read canonical JSON vectors");
    let cases: Vec<Value> = serde_json::from_str(&source).expect("parse canonical JSON vectors");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let document: Value = serde_json::from_str(case["input"].as_str().unwrap()).unwrap();
        let expected = case["canonical"].as_str().unwrap().as_bytes();
        let canonical = canonical_json::to_vec(&document, Some(expected.len())).unwrap();
        assert_eq!(canonical, expected, "{name}");
        assert_eq!(
            sha256_fingerprint(&canonical),
            case["fingerprint"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            canonical_json::to_vec(&document, Some(expected.len() - 1)),
            Err(CanonicalJsonError::OutputLimit),
            "{name}"
        );
    }
}

#[test]
fn integers_are_rejected_rather_than_rounded_into_the_float_domain() {
    for value in [json!(1_u64 << 53), json!(-(1_i64 << 53)), json!(u64::MAX)] {
        assert_eq!(
            canonical_json::to_vec(&value, None),
            Err(CanonicalJsonError::InvalidValue)
        );
    }
    assert_eq!(
        canonical_json::to_vec(&json!(9_007_199_254_740_992.0), None).unwrap(),
        b"9007199254740992"
    );
}

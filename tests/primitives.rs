use stateforge_protocol::sfp::primitives::{InvalidCanonicalUuid4, parse_canonical_uuid4};

const UUID_CASES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/conformance/canonical-uuid4.json"
));

#[test]
fn canonical_uuid4_matches_shared_conformance_cases() {
    let cases: Vec<(String, bool)> = serde_json::from_str(UUID_CASES).unwrap();
    for (input, accepted) in cases {
        let actual = parse_canonical_uuid4(&input);
        if accepted {
            assert_eq!(actual.unwrap().to_string(), input);
        } else {
            assert_eq!(actual, Err(InvalidCanonicalUuid4), "input: {input:?}");
        }
    }
}

use stateforge_protocol::sfp::primitives::{
    is_dotted_identifier, is_json_pointer, is_lower_token, is_semantic_version, is_sha256_digest,
    is_versioned_identifier,
};

#[test]
fn versioned_and_dotted_identifiers() {
    for valid in [
        "stateforge.git/reference.resolve@1",
        "example.vendor/collect@12",
        "a.b/c@1",
    ] {
        assert!(is_versioned_identifier(valid), "{valid}");
    }
    for invalid in [
        "prepare_backup",
        "example.vendor/foo@0",
        "example.vendor/foo@01",
        "example.vendor/Foo@1",
        "example.vendor/foo@1\n",
        "vendor/foo@1",
        "example.vendor/foo",
        "example..vendor/foo@1",
    ] {
        assert!(!is_versioned_identifier(invalid), "{invalid:?}");
    }
    assert!(is_dotted_identifier("stateforge.git"));
    for invalid in [
        "git",
        "stateforge.git\n",
        "Stateforge.git",
        "stateforge.1git",
    ] {
        assert!(!is_dotted_identifier(invalid), "{invalid:?}");
    }
    assert!(is_lower_token("x86_64"));
    assert!(!is_lower_token("") && !is_lower_token("_x") && !is_lower_token("X"));
}

#[test]
fn semantic_versions_follow_semver_2() {
    for valid in [
        "1.0.0",
        "0.10.2",
        "1.0.0-alpha.1",
        "1.0.0-0a",
        "1.0.0+build.5",
        "1.0.0-x-y.7+z",
    ] {
        assert!(is_semantic_version(valid), "{valid}");
    }
    for invalid in [
        "1.0",
        "1.0.0\n",
        "1.0.0-01",
        "01.0.0",
        "1.0.0-",
        "1.0.0+",
        "1.0.0-a..b",
        "1.0.0.0",
    ] {
        assert!(!is_semantic_version(invalid), "{invalid:?}");
    }
}

#[test]
fn digests_and_pointers() {
    assert!(is_sha256_digest(&format!("sha256:{}", "a".repeat(64))));
    for invalid in [
        "sha256:bad".to_owned(),
        format!("sha256:{}", "A".repeat(64)),
        "a".repeat(71),
    ] {
        assert!(!is_sha256_digest(&invalid), "{invalid}");
    }
    for valid in ["/", "/items", "/a~0b/c~1d", "//"] {
        assert!(is_json_pointer(valid), "{valid}");
    }
    for invalid in ["", "items", "/a~2", "/a~"] {
        assert!(!is_json_pointer(invalid), "{invalid:?}");
    }
}

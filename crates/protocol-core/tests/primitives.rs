use stateforge_protocol_core::sfp::primitives::{InvalidCanonicalUuid4, parse_canonical_uuid4};

const UUID_CASES: &str = include_str!(concat!(
    env!("STATEFORGE_PROTOCOL_REPOSITORY_ROOT"),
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

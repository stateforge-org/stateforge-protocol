//! Packaged JSON Schemas must state the same limits as the Rust contracts.

use std::path::Path;

use serde_json::Value;
use stateforge_protocol::sfp::{
    bootstrap, capability_assessment, operation_admission, operation_lifecycle, trigger_publication,
};

fn packaged_schema(procedure: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "schemas/stateforge_protocol/sfp/{procedure}/v1/{procedure}.schema.json"
    ));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&source).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn assert_mirrors(procedure: &str, expectations: &[(&str, u64)]) {
    let schema = packaged_schema(procedure);
    for &(pointer, expected) in expectations {
        let stated = schema
            .pointer(pointer)
            .and_then(Value::as_u64)
            .unwrap_or_else(|| panic!("{procedure}: no integer at {pointer}"));
        assert_eq!(stated, expected, "{procedure}: {pointer}");
    }
}

fn limit(value: usize) -> u64 {
    u64::try_from(value).expect("contract limits fit in u64")
}

#[test]
fn capability_assessment_schema_mirrors_contract_limits() {
    use capability_assessment::v1::contract::*;
    assert_mirrors(
        "capability_assessment",
        &[
            (
                "/$defs/boundedArray/maxItems",
                limit(MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/boundedNestedObject/maxProperties",
                limit(MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/assessCapabilitiesRequest/properties/operationIdentifiers/maxItems",
                limit(MAX_OPERATION_IDENTIFIERS),
            ),
            (
                "/$defs/capabilityFinding/properties/requirementFindings/maxItems",
                limit(MAX_REQUIREMENT_FINDINGS_PER_OPERATION),
            ),
            (
                "/$defs/capabilityFinding/properties/reasons/maxItems",
                limit(MAX_REASONS_PER_OPERATION),
            ),
            (
                "/$defs/capabilityFinding/properties/constraints/maxItems",
                limit(MAX_CONSTRAINTS_PER_OPERATION),
            ),
            (
                "/$defs/sessionId/maxLength",
                limit(bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS),
            ),
        ],
    );
}

#[test]
fn operation_admission_schema_mirrors_contract_limits() {
    use operation_admission::v1::contract::*;
    assert_mirrors(
        "operation_admission",
        &[
            (
                "/$defs/boundedArray/maxItems",
                limit(MAX_JSON_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/boundedObject/maxProperties",
                limit(MAX_JSON_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/sessionId/maxLength",
                limit(bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS),
            ),
        ],
    );
}

#[test]
fn operation_lifecycle_schema_mirrors_contract_limits() {
    use operation_lifecycle::v1::contract::*;
    assert_mirrors(
        "operation_lifecycle",
        &[
            (
                "/$defs/boundedArray/maxItems",
                limit(MAX_RESULT_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/boundedObject/maxProperties",
                limit(MAX_RESULT_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/boundedObject/propertyNames/maxLength",
                limit(MAX_RESULT_PROPERTY_NAME_CODE_POINTS),
            ),
            (
                "/$defs/boundedScalar/anyOf/3/maxLength",
                limit(MAX_RESULT_STRING_CODE_POINTS),
            ),
            (
                "/$defs/explanation/maxLength",
                limit(MAX_EXPLANATION_CODE_POINTS),
            ),
            (
                "/$defs/sessionId/maxLength",
                limit(bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS),
            ),
        ],
    );
}

#[test]
fn trigger_publication_schema_mirrors_contract_limits() {
    use trigger_publication::v1::contract::*;
    assert_mirrors(
        "trigger_publication",
        &[
            (
                "/$defs/boundedArray/maxItems",
                limit(MAX_PAYLOAD_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/boundedObject/maxProperties",
                limit(MAX_PAYLOAD_CONTAINER_ENTRIES),
            ),
            (
                "/$defs/boundedObject/propertyNames/maxLength",
                limit(MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS),
            ),
            (
                "/$defs/boundedScalar/anyOf/3/maxLength",
                limit(MAX_PAYLOAD_STRING_CODE_POINTS),
            ),
            (
                "/$defs/versionedIdentifier/maxLength",
                limit(MAX_TRIGGER_IDENTIFIER_CODE_POINTS),
            ),
            (
                "/$defs/triggerRejection/properties/explanation/maxLength",
                limit(MAX_EXPLANATION_CODE_POINTS),
            ),
            (
                "/$defs/receiveWindow/maximum",
                limit(MAX_IN_FLIGHT_PUBLICATIONS),
            ),
            (
                "/$defs/sessionId/maxLength",
                limit(MAX_SESSION_ID_CODE_POINTS),
            ),
        ],
    );
}

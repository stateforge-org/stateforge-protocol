//! Packaged JSON Schemas must state the same limits as the Rust contracts.

use std::path::Path;

use serde_json::Value;
use stateforge_protocol_core::sfp::{
    bootstrap, capability_assessment, manifest, operation_admission, operation_lifecycle,
    trigger_publication,
};

fn packaged_schema(procedure: &str) -> Value {
    let path = Path::new(env!("STATEFORGE_PROTOCOL_REPOSITORY_ROOT")).join(format!(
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
fn manifest_schema_mirrors_contract_limits() {
    use manifest::v1::contract::*;
    assert_mirrors(
        "manifest",
        &[
            (
                "/$defs/getManifestRequest/properties/supportedManifestSchemaVersions/maxItems",
                limit(MAX_SUPPORTED_SCHEMA_VERSIONS),
            ),
            (
                "/$defs/getManifestRequest/properties/supportedManifestSchemaVersions/items/maximum",
                u64::from(MAX_SCHEMA_VERSION),
            ),
            (
                "/$defs/sessionId/maxLength",
                limit(MAX_SESSION_ID_CODE_POINTS),
            ),
            (
                "/$defs/providerManifest/properties/operations/maxProperties",
                limit(MAX_OPERATIONS),
            ),
            (
                "/$defs/providerManifest/properties/triggers/maxProperties",
                limit(MAX_TRIGGERS),
            ),
            (
                "/$defs/providerManifest/properties/runtimeRequirements/maxProperties",
                limit(MAX_RUNTIME_REQUIREMENTS),
            ),
            (
                "/$defs/providerManifest/properties/platforms/maxItems",
                limit(MAX_PLATFORMS),
            ),
            (
                "/$defs/providerPresentation/properties/presentationSchemaVersion/const",
                u64::from(PRESENTATION_SCHEMA_VERSION),
            ),
            (
                "/$defs/providerPresentation/properties/operations/maxProperties",
                limit(MAX_PRESENTATION_OPERATIONS),
            ),
            (
                "/$defs/providerPresentation/properties/triggers/maxProperties",
                limit(MAX_PRESENTATION_TRIGGERS),
            ),
            (
                "/$defs/presentationTarget/properties/surfaces/maxProperties",
                limit(MAX_PRESENTATION_SURFACES_PER_TARGET),
            ),
            (
                "/$defs/componentNode/properties/children/maxItems",
                limit(MAX_COMPONENT_CHILDREN),
            ),
            (
                "/$defs/componentNode/properties/bindings/maxProperties",
                limit(MAX_COMPONENT_BINDINGS),
            ),
            (
                "/$defs/componentNode/properties/assetBindings/maxProperties",
                limit(MAX_COMPONENT_ASSET_BINDINGS),
            ),
            (
                "/$defs/providerPresentation/properties/rendererRequirements/maxProperties",
                limit(MAX_RENDERER_REQUIREMENTS),
            ),
            (
                "/$defs/rendererRequirement/properties/permissions/maxItems",
                limit(MAX_RENDERER_PERMISSIONS),
            ),
            (
                "/$defs/repetition/properties/maxItems/maximum",
                limit(MAX_REPETITION_ITEMS),
            ),
            (
                "/$defs/providerPresentation/properties/assets/maxProperties",
                limit(MAX_PRESENTATION_ASSETS),
            ),
            (
                "/$defs/presentationAsset/properties/width/maximum",
                u64::from(MAX_PRESENTATION_ASSET_DIMENSION),
            ),
            (
                "/$defs/presentationAsset/properties/height/maximum",
                u64::from(MAX_PRESENTATION_ASSET_DIMENSION),
            ),
            (
                "/$defs/presentationScope/maxLength",
                limit(MAX_PRESENTATION_SCOPE_CODE_POINTS),
            ),
        ],
    );
    let schema = packaged_schema("manifest");
    let mut media_types: Vec<&str> = schema
        .pointer("/$defs/presentationAsset/properties/mediaType/enum")
        .and_then(Value::as_array)
        .expect("presentation asset media type enum")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    media_types.sort_unstable();
    assert_eq!(media_types, ALLOWED_PRESENTATION_MEDIA_TYPES);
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

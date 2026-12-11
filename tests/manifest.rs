use std::path::Path;

use pbjson_types::{Struct, value::Kind};
use serde_json::{Value, json};
use stateforge_protocol::sfp::canonical_json;
use stateforge_protocol::sfp::fingerprint::sha256_fingerprint;
use stateforge_protocol::sfp::json_budget::JsonBudgetError;
use stateforge_protocol::sfp::manifest::v1::contract::{
    MAX_COMPONENT_PROPERTIES_BYTES, MAX_JSON_NODES, MAX_PRESENTATION_ASSET_BYTES,
    MAX_PRESENTATION_ASSET_DIMENSION, MAX_PRESENTATION_COMPONENT_DEPTH, MAX_SCHEMA_NODES,
    PRESENTATION_SCHEMA_VERSION, RAW_OPERATION_REQUEST_BINDING, REPETITION_ITEM_BINDING,
};
use stateforge_protocol::sfp::manifest::v1::validation::{
    FieldRule, ManifestValidationError, ManifestValidationLimits, ManifestViolation as V,
    PresentationOutcome, canonical_bytes, compute_manifest_revision, compute_presentation_revision,
    validate_manifest_document, validate_manifest_exchange, validate_manifest_key,
    validate_manifest_request, validate_presentation_document, validate_presentation_key,
    validate_schema,
};
use stateforge_protocol::sfp::manifest::v1::{
    ComponentNode, ConditionOperator, DataBinding, GetManifestRequest, GetManifestResponse,
    PresentationAsset, RendererRequirement,
};

const GOLDEN_REVISION: &str =
    "sha256:aa27f0fddaa13df211bd3e4e4e4230cdda42d9188d4b480d196c2e0de2d20cdb";
const PROVIDER_OVERVIEW_SURFACE: &str = "stateforge.ui/surface.provider.overview@1";
const OPERATION_REQUEST_SURFACE: &str = "stateforge.ui/surface.operation.request@1";
const OPERATION_RESULT_SURFACE: &str = "stateforge.ui/surface.operation.result@1";
const TRIGGER_EVENT_SURFACE: &str = "stateforge.ui/surface.trigger.event@1";
const PROVIDER_RUNTIME_BINDING: &str = "stateforge.binding/provider.runtime@1";
const OPERATION: &str = "stateforge.git/reference.resolve@1";
const CONFIGURATION: &str = "manifest.configurationSchema";

// ---- fixtures and builders -------------------------------------------------

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/manifest")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read Manifest fixture"))
        .expect("parse Manifest fixture")
}

fn response() -> GetManifestResponse {
    serde_json::from_value(fixture("response.json")).expect("ProtoJSON response")
}

fn presentation_response() -> GetManifestResponse {
    serde_json::from_value(fixture("presentation-response.json")).expect("ProtoJSON response")
}

fn limits() -> ManifestValidationLimits {
    ManifestValidationLimits::default()
}

fn object(value: Value) -> Struct {
    serde_json::from_value(value).expect("JSON object")
}

fn node(identifier: &str) -> ComponentNode {
    ComponentNode {
        component_identifier: identifier.to_owned(),
        properties: Some(Struct::default()),
        ..ComponentNode::default()
    }
}

fn binding(source: &str, pointer: &str, scope: &str) -> DataBinding {
    DataBinding {
        source_identifier: source.to_owned(),
        pointer: pointer.to_owned(),
        scope: scope.to_owned(),
    }
}

fn set_property(node: &mut ComponentNode, key: &str, value: Value) {
    let mut properties = serde_json::to_value(node.properties.take().unwrap_or_default()).unwrap();
    properties[key] = value;
    node.properties = Some(object(properties));
}

fn surface_root<'a>(
    response: &'a mut GetManifestResponse,
    target: Option<&str>,
    surface: &str,
) -> &'a mut ComponentNode {
    let presentation = response.presentation.as_mut().unwrap();
    let target = match target {
        None => presentation.provider.as_mut().unwrap(),
        Some(operation) => presentation.operations.get_mut(operation).unwrap(),
    };
    target
        .surfaces
        .get_mut(surface)
        .unwrap()
        .root
        .as_mut()
        .unwrap()
}

fn overview_root(response: &mut GetManifestResponse) -> &mut ComponentNode {
    surface_root(response, None, PROVIDER_OVERVIEW_SURFACE)
}

fn operation_root<'a>(
    response: &'a mut GetManifestResponse,
    surface: &str,
) -> &'a mut ComponentNode {
    surface_root(response, Some(OPERATION), surface)
}

fn provider_image(response: &mut GetManifestResponse) -> &mut ComponentNode {
    &mut overview_root(response).children[0]
}

fn validate_presentation(
    response: &GetManifestResponse,
) -> Result<Vec<u8>, ManifestValidationError> {
    validate_presentation_document(
        response.presentation.as_ref().unwrap(),
        response.manifest.as_ref().unwrap(),
        &limits(),
    )
}

fn rejection(response: &GetManifestResponse) -> V {
    validate_presentation(response)
        .expect_err("presentation should be rejected")
        .violation()
        .clone()
}

fn outcome(response: &GetManifestResponse) -> PresentationOutcome {
    validate_manifest_exchange(response, &limits())
        .expect("valid operational manifest")
        .presentation
}

fn is_accepted(outcome: &PresentationOutcome) -> bool {
    matches!(outcome, PresentationOutcome::Accepted { .. })
}

fn refresh_presentation_revision(response: &mut GetManifestResponse) {
    response.presentation_revision = Some(
        compute_presentation_revision(
            response.presentation.as_ref().unwrap(),
            &response.manifest_revision,
            &response.provider_instance_id,
        )
        .unwrap(),
    );
}

fn refresh_manifest_revision(response: &mut GetManifestResponse) {
    response.manifest_revision = compute_manifest_revision(
        response.manifest.as_ref().unwrap(),
        response.manifest_schema_version,
        &response.provider_instance_id,
    )
    .unwrap();
}

fn replace_provider_icon(
    response: &mut GetManifestResponse,
    content: Vec<u8>,
    media_type: &str,
    width: u32,
    height: u32,
) -> String {
    let old = provider_image(response).asset_bindings["source"].clone();
    let digest = sha256_fingerprint(&content);
    let presentation = response.presentation.as_mut().unwrap();
    presentation.assets.remove(&old);
    presentation.assets.insert(
        digest.clone(),
        PresentationAsset {
            media_type: media_type.to_owned(),
            content,
            width,
            height,
            alt_text: "Provider icon".to_owned(),
        },
    );
    provider_image(response)
        .asset_bindings
        .insert("source".to_owned(), digest.clone());
    digest
}

fn manifest(
    response: &mut GetManifestResponse,
) -> &mut stateforge_protocol::sfp::manifest::v1::ProviderManifest {
    response.manifest.as_mut().unwrap()
}

type Change<M> = fn(&mut M);
type FieldCase<M> = (Change<M>, &'static str, FieldRule);

fn assert_field<T: std::fmt::Debug>(
    result: Result<T, ManifestValidationError>,
    field: &str,
    rule: FieldRule,
) {
    let error = result.expect_err("should be rejected");
    assert_eq!((error.path(), error.violation()), (field, &V::Field(rule)));
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn png_chunk(kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let mut checked = kind.to_vec();
    checked.extend_from_slice(content);
    let mut chunk = u32::try_from(content.len()).unwrap().to_be_bytes().to_vec();
    chunk.extend_from_slice(&checked);
    chunk.extend_from_slice(&crc32(&checked).to_be_bytes());
    chunk
}

fn zlib(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn png_with_image_data(
    image_data: &[u8],
    width: u32,
    height: u32,
    interlace: u8,
    split_at: Option<usize>,
) -> Vec<u8> {
    let mut header = width.to_be_bytes().to_vec();
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, interlace]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(png_chunk(b"IHDR", &header));
    match split_at {
        None => png.extend(png_chunk(b"IDAT", image_data)),
        Some(split) => {
            png.extend(png_chunk(b"IDAT", &image_data[..split]));
            png.extend(png_chunk(b"IDAT", &image_data[split..]));
        }
    }
    png.extend(png_chunk(b"IEND", b""));
    png
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let row: Vec<u8> = std::iter::once(0)
        .chain(std::iter::repeat_n(0, 4 * width as usize))
        .collect();
    let pixels = row.repeat(height as usize);
    png_with_image_data(&zlib(&pixels), width, height, 0, None)
}

fn schema(overrides: Value) -> Value {
    let mut document = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
    });
    document
        .as_object_mut()
        .unwrap()
        .extend(overrides.as_object().unwrap().clone());
    document
}

fn schema_violation(document: &Value) -> V {
    validate_schema(document, CONFIGURATION, &limits())
        .expect_err("schema should be rejected")
        .violation()
        .clone()
}

// ---- cross-language vectors ------------------------------------------------

#[test]
fn cross_language_vector_validates_and_keeps_its_revision() {
    let response = response();
    let exchange = validate_manifest_exchange(&response, &limits()).expect("valid exchange");

    let document: Value = serde_json::from_slice(&exchange.manifest_document).unwrap();
    assert_eq!(document, fixture("response.json")["manifest"]);
    assert_eq!(response.manifest_revision, GOLDEN_REVISION);
    assert_eq!(
        compute_manifest_revision(
            response.manifest.as_ref().unwrap(),
            response.manifest_schema_version,
            &response.provider_instance_id,
        ),
        Ok(GOLDEN_REVISION.to_owned())
    );
    assert_eq!(exchange.manifest_key.revision, GOLDEN_REVISION);
    assert_eq!(exchange.presentation, PresentationOutcome::Absent);
}

#[test]
fn revision_preimage_fixture_is_the_canonical_projection() {
    let response = response();
    let preimage = json!({
        "manifest": serde_json::to_value(response.manifest.as_ref().unwrap()).unwrap(),
        "manifestSchemaVersion": response.manifest_schema_version,
        "providerInstanceId": response.provider_instance_id,
    });
    assert_eq!(
        canonical_json::to_vec(&preimage, None),
        canonical_json::to_vec(&fixture("revision-preimage.json"), None)
    );
}

#[test]
fn fixtures_round_trip_through_protojson() {
    // Struct numbers are doubles, so compare canonical bytes: 10.0 and 10 encode alike.
    for (name, message) in [
        ("response.json", response()),
        ("presentation-response.json", presentation_response()),
    ] {
        assert_eq!(
            canonical_json::to_vec(&serde_json::to_value(message).unwrap(), None),
            canonical_json::to_vec(&fixture(name), None),
            "{name}"
        );
    }
}

#[test]
fn complete_presentation_snapshot_is_accepted() {
    let response = presentation_response();
    let expected = fixture("presentation-response.json");
    let exchange = validate_manifest_exchange(&response, &limits()).expect("valid exchange");

    let manifest: Value = serde_json::from_slice(&exchange.manifest_document).unwrap();
    assert_eq!(manifest, expected["manifest"]);
    let PresentationOutcome::Accepted { key, document } = exchange.presentation else {
        panic!(
            "presentation should be accepted: {:?}",
            exchange.presentation
        );
    };
    let document: Value = serde_json::from_slice(&document).unwrap();
    assert_eq!(document, expected["presentation"]);
    assert_eq!(Some(key.revision), response.presentation_revision);
    assert_eq!(key.manifest_revision, response.manifest_revision);
}

// ---- request and response envelopes ----------------------------------------

#[test]
fn manifest_request_fixture_is_valid_and_invalid_offers_are_rejected() {
    let fixture: GetManifestRequest = serde_json::from_value(fixture("request.json")).unwrap();
    assert_eq!(validate_manifest_request(&fixture), Ok(()));

    let cases: [FieldCase<GetManifestRequest>; 7] = [
        (
            |r| r.expected_provider_instance_id.clear(),
            "request.expectedProviderInstanceId",
            FieldRule::Format,
        ),
        (
            |r| r.expected_provider_instance_id = "not-a-uuid".into(),
            "request.expectedProviderInstanceId",
            FieldRule::Format,
        ),
        (
            |r| r.expected_endpoint_generation = 0,
            "request.expectedEndpointGeneration",
            FieldRule::Range,
        ),
        (
            |r| r.supported_manifest_schema_versions.clear(),
            "request.supportedManifestSchemaVersions",
            FieldRule::Count,
        ),
        (
            |r| r.supported_manifest_schema_versions = vec![0],
            "request.supportedManifestSchemaVersions",
            FieldRule::Range,
        ),
        (
            |r| r.supported_manifest_schema_versions = vec![1, 1],
            "request.supportedManifestSchemaVersions",
            FieldRule::Duplicate,
        ),
        (
            |r| r.supported_manifest_schema_versions = (1..34).collect(),
            "request.supportedManifestSchemaVersions",
            FieldRule::Count,
        ),
    ];
    for (change, field, rule) in cases {
        let mut request = fixture.clone();
        change(&mut request);
        assert_field(validate_manifest_request(&request), field, rule);
    }
}

#[test]
fn oversized_request_is_rejected_before_its_structure() {
    let mut request: GetManifestRequest = serde_json::from_value(fixture("request.json")).unwrap();
    request.expected_session_id = "x".repeat(9 * 1024);
    assert_eq!(
        validate_manifest_request(&request).unwrap_err().violation(),
        &V::SerializedMessageLimit
    );
}

#[test]
fn invalid_or_incompatible_manifest_responses_are_rejected_by_field() {
    let cases: [FieldCase<GetManifestResponse>; 12] = [
        (
            |r| r.provider_instance_id = r.provider_instance_id.to_uppercase(),
            "response.providerInstanceId",
            FieldRule::Format,
        ),
        (
            |r| r.endpoint_generation = 0,
            "response.endpointGeneration",
            FieldRule::Range,
        ),
        (
            |r| r.manifest_schema_version = 0,
            "response.manifestSchemaVersion",
            FieldRule::Unsupported,
        ),
        (
            |r| r.manifest_schema_version = 2,
            "response.manifestSchemaVersion",
            FieldRule::Unsupported,
        ),
        (
            |r| r.manifest_revision = "sha256:bad".into(),
            "response.manifestRevision",
            FieldRule::Format,
        ),
        (
            |r| r.manifest = None,
            "response.manifest",
            FieldRule::Missing,
        ),
        (
            |r| manifest(r).provider_identity = "git".into(),
            "manifest.providerIdentity",
            FieldRule::Format,
        ),
        (
            |r| manifest(r).provider_identity = "stateforge.git\n".into(),
            "manifest.providerIdentity",
            FieldRule::Format,
        ),
        (
            |r| manifest(r).implementation_version = "1.0".into(),
            "manifest.implementationVersion",
            FieldRule::Format,
        ),
        (
            |r| manifest(r).implementation_version = "1.0.0-01".into(),
            "manifest.implementationVersion",
            FieldRule::Format,
        ),
        (
            |r| manifest(r).display_name.clear(),
            "manifest.displayName",
            FieldRule::Length,
        ),
        (
            |r| manifest(r).platforms.clear(),
            "manifest.platforms",
            FieldRule::Count,
        ),
    ];
    for (change, field, rule) in cases {
        let mut response = response();
        change(&mut response);
        assert_field(
            validate_manifest_exchange(&response, &limits()),
            field,
            rule,
        );
    }

    for (key, value, expected) in [
        ("type", json!("invalid-type"), V::InvalidSchemaDocument),
        ("required", json!("repository"), V::InvalidSchemaDocument),
        (
            "$schema",
            json!("http://json-schema.org/draft-07/schema#"),
            V::InvalidSchemaDocument,
        ),
        ("$ref", json!("https://example.com"), V::NonLocalReference),
        ("$id", json!("https://example.com"), V::SchemaIdentifier),
    ] {
        let mut response = response();
        let schema = manifest(&mut response).configuration_schema.take().unwrap();
        let mut document = serde_json::to_value(schema).unwrap();
        document[key] = value;
        manifest(&mut response).configuration_schema = Some(object(document));
        let error = validate_manifest_exchange(&response, &limits()).unwrap_err();
        assert_eq!(
            (error.path(), error.violation()),
            (CONFIGURATION, &expected),
            "{key}"
        );
    }

    // Fields outside the contract cannot even be decoded from ProtoJSON.
    for (field, value) in [
        ("targetKinds", json!(["stateforge.git/repository@1"])),
        ("configuration", json!({"token": "must-not-be-sent"})),
    ] {
        let mut document = fixture("response.json");
        document["manifest"][field] = value;
        assert!(
            serde_json::from_value::<GetManifestResponse>(document).is_err(),
            "{field}"
        );
    }
}

#[test]
fn operation_identifiers_and_declarations_are_checked() {
    let renamed = |identifier: &str| {
        let mut response = response();
        let operations = &mut manifest(&mut response).operations;
        let declaration = operations.remove(OPERATION).unwrap();
        operations.insert(identifier.to_owned(), declaration);
        response
    };
    for valid in [
        "example.vendor/resource.inspect@3",
        "example.vendor/collect@1",
        "example.vendor/custom@2",
    ] {
        let response = renamed(valid);
        assert_eq!(
            validate_manifest_document(response.manifest.as_ref().unwrap(), &limits()).map(|_| ()),
            Ok(()),
            "{valid}"
        );
    }
    for invalid in [
        "prepare_backup",
        "example.vendor/foo@0",
        "example.vendor/Foo@1",
    ] {
        let response = renamed(invalid);
        assert_field(
            validate_manifest_document(response.manifest.as_ref().unwrap(), &limits()),
            "manifest.operations.key",
            FieldRule::Format,
        );
    }

    let cases: [(Change<GetManifestResponse>, &str); 2] = [
        (
            |r| {
                manifest(r)
                    .operations
                    .get_mut(OPERATION)
                    .unwrap()
                    .input_schema = None
            },
            "manifest.operations.inputSchema",
        ),
        (
            |r| {
                manifest(r)
                    .operations
                    .get_mut(OPERATION)
                    .unwrap()
                    .result_schema = None
            },
            "manifest.operations.resultSchema",
        ),
    ];
    for (change, field) in cases {
        let mut response = response();
        change(&mut response);
        assert_field(
            validate_manifest_exchange(&response, &limits()),
            field,
            FieldRule::Missing,
        );
    }

    let mut profile = fixture("response.json");
    profile["manifest"]["operations"][OPERATION]["implements"] =
        json!(["example.vendor.profile.v1.read_only"]);
    assert!(serde_json::from_value::<GetManifestResponse>(profile).is_err());
}

#[test]
fn default_protobuf_response_fails_semantic_validation() {
    let empty = GetManifestResponse::default();
    assert!(validate_manifest_exchange(&empty, &limits()).is_err());
}

#[test]
fn revision_mismatch_is_rejected() {
    let mut response = response();
    response.manifest_revision = format!("sha256:{}", "0".repeat(64));
    let error = validate_manifest_exchange(&response, &limits()).unwrap_err();
    assert_eq!(error.violation(), &V::ManifestRevisionMismatch);
    assert_eq!(error.to_string(), "response: manifest revision mismatch");
}

#[test]
fn revision_tracks_interoperable_changes_but_not_the_endpoint_generation() {
    let original = response();
    let revision = |response: &GetManifestResponse| {
        compute_manifest_revision(
            response.manifest.as_ref().unwrap(),
            response.manifest_schema_version,
            &response.provider_instance_id,
        )
        .unwrap()
    };
    let mut generation = original.clone();
    generation.endpoint_generation = 5;
    assert_eq!(revision(&generation), revision(&original));

    let mut identity = original.clone();
    identity.provider_instance_id = "68d818de-3671-471d-a0ba-044cf60e2c8e".to_owned();
    let mut version = original.clone();
    version.manifest.as_mut().unwrap().implementation_version = "1.1.0".to_owned();
    let mut operations = original.clone();
    operations.manifest.as_mut().unwrap().operations.clear();
    for changed in [identity, version, operations] {
        assert_ne!(revision(&changed), revision(&original));
    }
}

#[test]
fn manifest_keys_validate_identity_version_and_revision() {
    let response = response();
    let key = validate_manifest_key(
        &response.provider_instance_id,
        response.manifest_schema_version,
        &response.manifest_revision,
    )
    .unwrap();
    assert_eq!(
        key.provider_instance_id.to_string(),
        response.provider_instance_id
    );
    assert_eq!(key.revision, response.manifest_revision);

    let revision = format!("sha256:{}", "a".repeat(64));
    let cases = [
        (
            "not-a-uuid",
            1,
            revision.as_str(),
            V::InvalidProviderInstanceId,
        ),
        (
            "7F7DB7D8-68B4-4F71-9769-065B5C4F941C",
            1,
            revision.as_str(),
            V::InvalidProviderInstanceId,
        ),
        (
            "7f7db7d8-68b4-4f71-9769-065b5c4f941c",
            0,
            revision.as_str(),
            V::InvalidSchemaVersion,
        ),
        (
            "7f7db7d8-68b4-4f71-9769-065b5c4f941c",
            1,
            "not-a-revision",
            V::InvalidManifestRevision,
        ),
    ];
    for (identity, version, revision, expected) in cases {
        assert_eq!(
            validate_manifest_key(identity, version, revision)
                .unwrap_err()
                .violation(),
            &expected
        );
    }
}

// ---- embedded schemas ------------------------------------------------------

#[test]
fn remote_references_are_rejected_without_echoing_them() {
    let reference = "https://sensitive.invalid/schema";
    for keyword in ["$ref", "$dynamicRef"] {
        let document = schema(json!({"properties": {"value": {keyword: reference}}}));
        let error = validate_schema(&document, CONFIGURATION, &limits()).unwrap_err();
        assert!(!error.to_string().contains(reference), "{keyword}");
    }
}

#[test]
fn local_references_resolve_by_pointer_and_anchor() {
    let document = schema(json!({
        "properties": {
            "by_pointer": {"$ref": "#/$defs/name"},
            "by_anchor": {"$ref": "#named"},
            "escaped": {"$ref": "#/$defs/a~1b%20c"},
        },
        "$defs": {
            "name": {"type": "string"},
            "anchored": {"$anchor": "named", "type": "string"},
            "a/b c": {"type": "string"},
        },
    }));
    assert_eq!(validate_schema(&document, CONFIGURATION, &limits()), Ok(()));

    for reference in ["#/$defs/missing", "#unknown"] {
        let document = schema(json!({"properties": {"value": {"$ref": reference}}}));
        assert_eq!(
            schema_violation(&document),
            V::UnresolvedLocalReference,
            "{reference}"
        );
    }
    let not_schema = schema(json!({"properties": {"value": {"$ref": "#/properties"}}}));
    assert_eq!(schema_violation(&not_schema), V::ReferenceNotSchema);
}

#[test]
fn secret_schemas_cannot_carry_value_annotations() {
    let secret = "sensitive-canary-never-in-errors";
    for keyword in ["default", "examples", "const", "enum"] {
        let annotation = if matches!(keyword, "examples" | "enum") {
            json!([secret])
        } else {
            json!(secret)
        };
        let direct = schema(json!({
            "properties": {"token": {"type": "string", "writeOnly": true, keyword: annotation}},
        }));
        let indirect = schema(json!({
            "properties": {"token": {"$ref": "#/$defs/secret"}},
            "$defs": {"secret": {"type": "string", "writeOnly": true, keyword: annotation}},
        }));
        for document in [direct, indirect] {
            let error = validate_schema(&document, CONFIGURATION, &limits()).unwrap_err();
            assert!(!error.to_string().contains(secret), "{keyword}");
        }
    }

    // A reference from a secret makes its target describe the secret instance.
    let propagated = schema(json!({
        "properties": {"token": {"writeOnly": true, "$ref": "#/$defs/tokenValue"}},
        "$defs": {"tokenValue": {"type": "string", "default": secret}},
    }));
    assert_eq!(schema_violation(&propagated), V::SecretValueAnnotations);
}

#[test]
fn nested_schema_dialect_changes_are_rejected() {
    let document = schema(json!({
        "properties": {"value": {"$schema": "http://json-schema.org/draft-07/schema#", "type": "string"}},
    }));
    assert_eq!(schema_violation(&document), V::UnsupportedSchemaDialect);
}

#[test]
fn contract_and_tighter_runtime_limits_are_enforced() {
    assert!(ManifestValidationLimits::new(MAX_JSON_NODES + 1, MAX_SCHEMA_NODES).is_err());
    assert!(ManifestValidationLimits::new(MAX_JSON_NODES, MAX_SCHEMA_NODES + 1).is_err());
    assert!(ManifestValidationLimits::new(0, 1).is_err());

    let tight_json = ManifestValidationLimits::new(2, 1).unwrap();
    let error = validate_schema(&schema(json!({})), CONFIGURATION, &tight_json).unwrap_err();
    assert_eq!(
        error.violation(),
        &V::JsonBudget(JsonBudgetError::Resources)
    );

    let tight_schema = ManifestValidationLimits::new(100, 1).unwrap();
    let document = schema(json!({"properties": {"value": {"type": "string"}}}));
    assert_eq!(
        validate_schema(&document, CONFIGURATION, &tight_schema)
            .unwrap_err()
            .violation(),
        &V::SchemaNodeLimit
    );
}

#[test]
fn non_interoperable_json_cannot_be_canonicalized() {
    let unsafe_integer = json!({"value": 9_007_199_254_740_993_u64});
    assert_eq!(
        canonical_bytes(&unsafe_integer).unwrap_err().violation(),
        &V::NonInteroperableJson
    );
}

// ---- presentation outcomes -------------------------------------------------

#[test]
fn absent_presentation_uses_schema_derived_rendering() {
    assert_eq!(outcome(&response()), PresentationOutcome::Absent);
}

#[test]
fn empty_presentation_overlay_is_valid() {
    let mut response = presentation_response();
    let presentation = response.presentation.as_mut().unwrap();
    presentation.provider = None;
    presentation.operations.clear();
    presentation.triggers.clear();
    presentation.assets.clear();
    presentation.renderer_requirements.clear();
    refresh_presentation_revision(&mut response);

    let PresentationOutcome::Accepted { document, .. } = outcome(&response) else {
        panic!("empty presentation should be accepted");
    };
    assert_eq!(
        serde_json::from_slice::<Value>(&document).unwrap(),
        json!({
            "assets": {},
            "operations": {},
            "presentationSchemaVersion": 1,
            "rendererRequirements": {},
            "triggers": {},
        })
    );
}

#[test]
fn unknown_or_invalid_presentation_versions_fall_back() {
    for (version, expected) in [
        (0, PresentationOutcome::Invalid),
        (2, PresentationOutcome::Unsupported),
    ] {
        let mut response = presentation_response();
        response
            .presentation
            .as_mut()
            .unwrap()
            .presentation_schema_version = version;
        assert_eq!(outcome(&response), expected, "{version}");
    }
}

#[test]
fn presentation_and_revision_presence_must_agree() {
    let mut absent = response();
    absent.presentation_revision = Some(format!("sha256:{}", "a".repeat(64)));
    let mut explicitly_empty = response();
    explicitly_empty.presentation_revision = Some(String::new());
    let mut present = presentation_response();
    present.presentation_revision = None;
    let mut mismatched = presentation_response();
    mismatched.presentation_revision = Some(format!("sha256:{}", "0".repeat(64)));

    for response in [absent, explicitly_empty, present, mismatched] {
        assert_eq!(outcome(&response), PresentationOutcome::Invalid);
    }
}

#[test]
fn presentation_revision_is_isolated_and_bound_to_the_manifest() {
    let mut response = presentation_response();
    let original_manifest = response.manifest_revision.clone();
    let original_presentation = response.presentation_revision.clone();

    set_property(overview_root(&mut response), "gap", json!("compact"));
    refresh_presentation_revision(&mut response);
    assert_eq!(response.manifest_revision, original_manifest);
    assert_ne!(response.presentation_revision, original_presentation);
    assert!(is_accepted(&outcome(&response)));

    let presentation_revision = response.presentation_revision.clone();
    response.manifest.as_mut().unwrap().display_name = "Renamed Git Provider".to_owned();
    refresh_manifest_revision(&mut response);
    refresh_presentation_revision(&mut response);
    assert_ne!(response.manifest_revision, original_manifest);
    assert_ne!(response.presentation_revision, presentation_revision);
    assert!(is_accepted(&outcome(&response)));
}

#[test]
fn presentation_keys_validate_every_identity_part() {
    let response = presentation_response();
    let revision = response.presentation_revision.clone().unwrap();
    let key = validate_presentation_key(
        &response.provider_instance_id,
        &response.manifest_revision,
        PRESENTATION_SCHEMA_VERSION,
        &revision,
    )
    .unwrap();
    assert_eq!(key.revision, revision);
    assert_eq!(key.schema_version, PRESENTATION_SCHEMA_VERSION);

    let id = response.provider_instance_id.as_str();
    let manifest = response.manifest_revision.as_str();
    let cases = [
        (
            "not-a-uuid",
            manifest,
            1,
            revision.as_str(),
            V::InvalidProviderInstanceId,
        ),
        (
            id,
            "not-a-revision",
            1,
            revision.as_str(),
            V::InvalidManifestRevision,
        ),
        (
            id,
            manifest,
            2,
            revision.as_str(),
            V::UnsupportedPresentationSchemaVersion,
        ),
        (
            id,
            manifest,
            1,
            "not-a-revision",
            V::InvalidPresentationRevision,
        ),
    ];
    for (identity, manifest, version, presentation, expected) in cases {
        assert_eq!(
            validate_presentation_key(identity, manifest, version, presentation)
                .unwrap_err()
                .violation(),
            &expected
        );
    }
    assert_eq!(
        compute_presentation_revision(
            response.presentation.as_ref().unwrap(),
            "not-a-revision",
            id
        )
        .unwrap_err()
        .violation(),
        &V::InvalidManifestRevision
    );
}

// ---- presentation semantics ------------------------------------------------

#[test]
fn targets_cannot_name_undeclared_capabilities() {
    let mut response = presentation_response();
    let operations = &mut response.presentation.as_mut().unwrap().operations;
    let target = operations[OPERATION].clone();
    operations.insert("example.invalid/not_declared@1".to_owned(), target);
    assert_eq!(rejection(&response), V::UndeclaredOperationTarget);

    let mut response = presentation_response();
    let triggers = &mut response.presentation.as_mut().unwrap().triggers;
    let target = triggers.values().next().unwrap().clone();
    triggers.insert("example.invalid/not_declared@1".to_owned(), target);
    assert_eq!(rejection(&response), V::UndeclaredTriggerTarget);
}

#[test]
fn applicability_is_owned_by_the_control_plane_not_the_protocol() {
    let changes: [fn(&mut GetManifestResponse); 9] = [
        |r| {
            let target = r.presentation.as_mut().unwrap().provider.as_mut().unwrap();
            let surface = target.surfaces[PROVIDER_OVERVIEW_SURFACE].clone();
            target
                .surfaces
                .insert("example.ui/surface.operation.request@1".to_owned(), surface);
        },
        |r| {
            operation_root(r, OPERATION_REQUEST_SURFACE)
                .bindings
                .get_mut("schema")
                .unwrap()
                .source_identifier = "example.control/operation.private_context@1".to_owned();
        },
        |r| {
            let root = overview_root(r);
            root.component_identifier = "stateforge.ui/layout.unknown@1".to_owned();
            set_property(root, "catalogOwned", json!(true));
            root.bindings.insert(
                "catalog_defined_slot".to_owned(),
                binding("example.control/provider.summary@1", "", ""),
            );
        },
        |r| {
            overview_root(r).component_identifier =
                "stateforge.ui/action.operation_submit@1".to_owned()
        },
        |r| {
            provider_image(r)
                .children
                .push(node("example.vendor/content.caption@1"))
        },
        |r| {
            let triggers = &mut r.presentation.as_mut().unwrap().triggers;
            let target = triggers.values_mut().next().unwrap();
            let root = target
                .surfaces
                .get_mut(TRIGGER_EVENT_SURFACE)
                .unwrap()
                .root
                .as_mut()
                .unwrap();
            root.bindings.clear();
        },
        |r| {
            let image = provider_image(r);
            let digest = image.asset_bindings.remove("source").unwrap();
            image
                .asset_bindings
                .insert("catalog_defined_slot".to_owned(), digest);
        },
        |r| {
            let mut fallback = node("example.vendor/fallback.tree@1");
            fallback.fallback = Some(Box::new(node("stateforge.ui/future.fallback@2")));
            operation_root(r, OPERATION_RESULT_SURFACE).fallback = Some(Box::new(fallback));
        },
        |r| {
            let requirements = &mut r.presentation.as_mut().unwrap().renderer_requirements;
            requirements.remove("example.git");
            requirements.insert(
                "example.unused".to_owned(),
                RendererRequirement {
                    extension_identifier: "example.unused/renderer@1".to_owned(),
                    extension_version: "1.0.0".to_owned(),
                    renderer_api_version: "1.0.0".to_owned(),
                    artifact_digest: format!("sha256:{}", "a".repeat(64)),
                    permissions: Vec::new(),
                },
            );
        },
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let mut response = presentation_response();
        change(&mut response);
        assert!(validate_presentation(&response).is_ok(), "case {index}");
    }

    let mut renderer = presentation_response();
    operation_root(&mut renderer, OPERATION_REQUEST_SURFACE)
        .bindings
        .get_mut("schema")
        .unwrap()
        .source_identifier = PROVIDER_RUNTIME_BINDING.to_owned();
    refresh_presentation_revision(&mut renderer);
    assert!(is_accepted(&outcome(&renderer)));
}

#[test]
fn renderer_requirements_cannot_claim_stateforge_namespaces() {
    let mut response = presentation_response();
    let requirements = &mut response
        .presentation
        .as_mut()
        .unwrap()
        .renderer_requirements;
    let mut reserved = requirements.remove("example.git").unwrap();
    reserved.extension_identifier = "stateforge.git/renderer@1".to_owned();
    requirements.insert("stateforge.git".to_owned(), reserved);
    assert_eq!(rejection(&response), V::StateForgeRendererNamespace);
}

#[test]
fn bindings_follow_scope_and_raw_value_rules() {
    let mut raw = presentation_response();
    operation_root(&mut raw, OPERATION_REQUEST_SURFACE)
        .bindings
        .insert(
            "secret".to_owned(),
            binding(RAW_OPERATION_REQUEST_BINDING, "/token", ""),
        );
    assert_eq!(rejection(&raw), V::RawOperationRequestBinding);

    let mut repeated = presentation_response();
    let mut table = node("stateforge.ui/data.table@1");
    set_property(&mut table, "title", json!("Runtime items"));
    table.repeat = Some(stateforge_protocol::sfp::manifest::v1::Repetition {
        collection: Some(binding(PROVIDER_RUNTIME_BINDING, "/items", "")),
        item_scope: "row".to_owned(),
        max_items: 100,
    });
    table.bindings.insert(
        "rows".to_owned(),
        binding(REPETITION_ITEM_BINDING, "/name", "row"),
    );
    overview_root(&mut repeated).children.push(table);
    assert!(validate_presentation(&repeated).is_ok());

    let mut unscoped = presentation_response();
    overview_root(&mut unscoped).bindings.insert(
        "item".to_owned(),
        binding(REPETITION_ITEM_BINDING, "", "missing"),
    );
    assert_eq!(rejection(&unscoped), V::RepetitionItemWithoutScope);

    let mut scoped = presentation_response();
    operation_root(&mut scoped, OPERATION_REQUEST_SURFACE)
        .bindings
        .get_mut("schema")
        .unwrap()
        .scope = "row".to_owned();
    assert_eq!(rejection(&scoped), V::ScopeOnNonRepetitionBinding);
}

#[test]
fn condition_value_presence_matches_the_operator() {
    let cases = [
        (ConditionOperator::Exists, true, V::ExistenceConditionValue),
        (
            ConditionOperator::Equals,
            false,
            V::EqualityConditionWithoutValue,
        ),
    ];
    for (operator, with_value, expected) in cases {
        let mut response = presentation_response();
        overview_root(&mut response).condition =
            Some(stateforge_protocol::sfp::manifest::v1::Condition {
                binding: Some(binding(PROVIDER_RUNTIME_BINDING, "/available", "")),
                operator: operator as i32,
                value: with_value.then_some(pbjson_types::Value {
                    kind: Some(Kind::BoolValue(true)),
                }),
            });
        assert_eq!(rejection(&response), expected);
    }
}

#[test]
fn component_properties_and_tree_depth_are_bounded() {
    let mut properties = presentation_response();
    set_property(
        overview_root(&mut properties),
        "content",
        json!("x".repeat(MAX_COMPONENT_PROPERTIES_BYTES)),
    );
    assert_eq!(rejection(&properties), V::ComponentPropertiesLimit);

    let mut deep = presentation_response();
    let mut current = overview_root(&mut deep);
    for depth in 0..MAX_PRESENTATION_COMPONENT_DEPTH {
        let mut child = node("stateforge.ui/layout.section@1");
        set_property(&mut child, "depth", json!(depth));
        current.children.push(child);
        current = current.children.last_mut().unwrap();
    }
    assert_eq!(rejection(&deep), V::ComponentDepthLimit);
}

// ---- assets ----------------------------------------------------------------

#[test]
fn bounded_static_png_asset_is_accepted() {
    let mut response = presentation_response();
    replace_provider_icon(&mut response, png(2, 3), "image/png", 2, 3);
    refresh_presentation_revision(&mut response);
    assert!(is_accepted(&outcome(&response)));
}

#[test]
fn asset_references_must_match_the_assets_exactly() {
    let mut missing = presentation_response();
    let digest = provider_image(&mut missing).asset_bindings["source"].clone();
    missing
        .presentation
        .as_mut()
        .unwrap()
        .assets
        .remove(&digest);
    assert_eq!(rejection(&missing), V::MissingAssetReference);

    let mut unreferenced = presentation_response();
    let content = png(1, 1);
    unreferenced.presentation.as_mut().unwrap().assets.insert(
        sha256_fingerprint(&content),
        PresentationAsset {
            media_type: "image/png".to_owned(),
            content,
            width: 1,
            height: 1,
            alt_text: "Unreferenced image".to_owned(),
        },
    );
    assert_eq!(rejection(&unreferenced), V::UnreferencedAsset);

    let mut changed = presentation_response();
    let digest = provider_image(&mut changed).asset_bindings["source"].clone();
    changed
        .presentation
        .as_mut()
        .unwrap()
        .assets
        .get_mut(&digest)
        .unwrap()
        .content
        .extend_from_slice(b"changed");
    assert_eq!(rejection(&changed), V::AssetDigestMismatch);
}

#[test]
fn asset_and_aggregate_sizes_are_bounded() {
    let mut large = presentation_response();
    replace_provider_icon(
        &mut large,
        vec![b'x'; MAX_PRESENTATION_ASSET_BYTES + 1],
        "image/png",
        1,
        1,
    );
    assert_eq!(rejection(&large), V::AssetByteLimit);

    let mut aggregate = presentation_response();
    let presentation = aggregate.presentation.as_mut().unwrap();
    presentation.assets.clear();
    let root = presentation
        .provider
        .as_mut()
        .unwrap()
        .surfaces
        .get_mut(PROVIDER_OVERVIEW_SURFACE)
        .unwrap()
        .root
        .as_mut()
        .unwrap();
    root.children.clear();
    for index in 0..5_u8 {
        let mut content = vec![index];
        content.extend(std::iter::repeat_n(b'x', MAX_PRESENTATION_ASSET_BYTES - 1));
        let digest = sha256_fingerprint(&content);
        let mut image = node("stateforge.ui/media.image@1");
        set_property(&mut image, "index", json!(index));
        image
            .asset_bindings
            .insert("source".to_owned(), digest.clone());
        root.children.push(image);
        presentation.assets.insert(
            digest,
            PresentationAsset {
                media_type: "image/svg+xml".to_owned(),
                content,
                width: 1,
                height: 1,
                alt_text: "Visual".to_owned(),
            },
        );
    }
    assert_eq!(rejection(&aggregate), V::AggregateAssetLimit);
}

#[test]
fn media_type_and_raster_dimensions_must_match_content() {
    let mut wrong_type = presentation_response();
    let digest = provider_image(&mut wrong_type).asset_bindings["source"].clone();
    wrong_type
        .presentation
        .as_mut()
        .unwrap()
        .assets
        .get_mut(&digest)
        .unwrap()
        .media_type = "text/html".to_owned();
    assert_eq!(rejection(&wrong_type), V::AssetMediaType);

    let mut dimensions = presentation_response();
    replace_provider_icon(&mut dimensions, png(1, 1), "image/png", 2, 1);
    assert_eq!(rejection(&dimensions), V::AssetDimensionsMismatch);
}

#[test]
fn png_structure_and_image_data_are_enforced() {
    let valid = png(1, 1);
    let mut bad_crc = valid.clone();
    *bad_crc.last_mut().unwrap() ^= 0xFF;
    let row = [0_u8; 5];
    let mut trailing = zlib(&row);
    trailing.extend_from_slice(b"trailing");
    let truncated = {
        let compressed = zlib(&row);
        compressed[..compressed.len() - 1].to_vec()
    };
    let mut unsafe_chunk = valid[..valid.len() - 12].to_vec();
    unsafe_chunk.extend(png_chunk(b"tEXt", b""));
    unsafe_chunk.extend_from_slice(&valid[valid.len() - 12..]);
    let mut duplicate_header = valid[..33].to_vec();
    duplicate_header.extend_from_slice(&valid[8..33]);
    duplicate_header.extend_from_slice(&valid[33..]);
    let mut missing_data = valid[..33].to_vec();
    missing_data.extend(png_chunk(b"IEND", b""));

    let cases: [(&str, Vec<u8>); 12] = [
        ("not a PNG", b"not a PNG".to_vec()),
        ("bad CRC", bad_crc),
        ("unsafe chunk", unsafe_chunk),
        ("zero width", png(0, 1)),
        ("duplicate header", duplicate_header),
        ("no image data", missing_data),
        ("no IEND", valid[..valid.len() - 12].to_vec()),
        (
            "not zlib",
            png_with_image_data(b"not a zlib stream", 1, 1, 0, None),
        ),
        (
            "truncated zlib",
            png_with_image_data(&truncated, 1, 1, 0, None),
        ),
        (
            "trailing bytes",
            png_with_image_data(&trailing, 1, 1, 0, None),
        ),
        (
            "extra scanline byte",
            png_with_image_data(&zlib(&[0; 6]), 1, 1, 0, None),
        ),
        (
            "invalid filter type",
            png_with_image_data(&zlib(&[5, 0, 0, 0, 0]), 1, 1, 0, None),
        ),
    ];
    for (name, content) in cases {
        let mut response = presentation_response();
        replace_provider_icon(&mut response, content, "image/png", 1, 1);
        assert_eq!(rejection(&response), V::InvalidPng, "{name}");
    }

    let mut oversized = presentation_response();
    let side = MAX_PRESENTATION_ASSET_DIMENSION;
    replace_provider_icon(
        &mut oversized,
        png_with_image_data(&zlib(b""), side, side, 0, None),
        "image/png",
        side,
        side,
    );
    assert_eq!(rejection(&oversized), V::InvalidPng);
}

#[test]
fn split_and_interlaced_png_image_data_is_accepted() {
    let data = zlib(&[0; 5]);
    for content in [
        png_with_image_data(&data, 1, 1, 0, Some(data.len() / 2)),
        png_with_image_data(&data, 1, 1, 1, None),
    ] {
        let mut response = presentation_response();
        replace_provider_icon(&mut response, content, "image/png", 1, 1);
        assert!(validate_presentation(&response).is_ok());
    }
}

#[test]
fn unsafe_svg_content_is_rejected_without_echo() {
    let cases: [&[u8]; 8] = [
        b"<svg",
        b"<svg></svg>",
        b"<svg viewBox=\"0 0 1 1\"><script>alert(1)</script></svg>",
        b"<svg viewBox=\"0 0 1 1\"><image href=\"https://example.invalid/x\"/></svg>",
        b"<svg viewBox=\"0 0 1 1\" onload=\"alert(1)\"></svg>",
        b"<!DOCTYPE svg [<!ENTITY x \"secret\">]><svg viewBox=\"0 0 1 1\"/>",
        b"<svg viewBox=\"0 0 1 1\"><rect fill=\"url(https://example.invalid/x)\"/></svg>",
        b"<svg viewBox=\"0 0 1 1\"><rect fill=\"data:image/png;base64,x\"/></svg>",
    ];
    for content in cases {
        let mut response = presentation_response();
        replace_provider_icon(&mut response, content.to_vec(), "image/svg+xml", 1, 1);
        let error = validate_presentation(&response).expect_err("unsafe SVG");
        let text = std::str::from_utf8(content).unwrap();
        assert!(!error.to_string().contains(text), "{text}");
    }

    let mut local = presentation_response();
    replace_provider_icon(
        &mut local,
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"><defs><linearGradient id=\"g\"/></defs><rect fill=\"url(#g)\"/></svg>".to_vec(),
        "image/svg+xml",
        1,
        1,
    );
    assert!(validate_presentation(&local).is_ok());
}

#[test]
fn presentation_document_is_the_canonical_projection() {
    let response = presentation_response();
    let projected = serde_json::to_value(response.presentation.as_ref().unwrap()).unwrap();
    assert_eq!(
        validate_presentation(&response).unwrap(),
        canonical_json::to_vec(&projected, None).unwrap()
    );
}

#[test]
fn session_identifiers_are_opaque_bounded_strings_in_both_envelopes() {
    let request: GetManifestRequest = serde_json::from_value(fixture("request.json")).unwrap();
    assert_eq!(request.expected_session_id, response().session_id);
    for valid in [
        "x",
        "A opaque/session:非UUID",
        &"x".repeat(255),
        &"é".repeat(255),
    ] {
        let mut request = request.clone();
        request.expected_session_id = valid.to_owned();
        assert_eq!(validate_manifest_request(&request), Ok(()), "{valid}");
        let mut response = response();
        response.session_id = valid.to_owned();
        assert!(
            validate_manifest_exchange(&response, &limits()).is_ok(),
            "{valid}"
        );
    }
    for invalid in [String::new(), "x".repeat(256)] {
        let mut request = request.clone();
        request.expected_session_id = invalid.clone();
        assert_field(
            validate_manifest_request(&request),
            "request.expectedSessionId",
            FieldRule::Length,
        );
        let mut response = response();
        response.session_id = invalid;
        assert_field(
            validate_manifest_exchange(&response, &limits()),
            "response.sessionId",
            FieldRule::Length,
        );
    }
}

#[test]
fn embedded_schema_vectors() {
    let cases: Vec<Value> = serde_json::from_value(fixture("embedded-schemas.json")).unwrap();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let result = validate_schema(&case["schema"], CONFIGURATION, &limits());
        let violation = result.err().map(|error| format!("{:?}", error.violation()));
        assert_eq!(violation.as_deref(), case["violation"].as_str(), "{name}");
    }
}

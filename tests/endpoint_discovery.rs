use std::path::Path;

use serde_json::{Value, json};
use stateforge_protocol::sfp::endpoint_discovery::v1::contract::{
    MAX_DESCRIPTOR_BYTES, MAX_ENDPOINT_GENERATION, MIN_ENDPOINT_GENERATION,
};
use stateforge_protocol::sfp::endpoint_discovery::v1::descriptor::{
    EndpointDescriptor, EndpointDescriptorError as E, descriptor_filename, parse_descriptor,
    provider_instance_id_from_descriptor_filename, socket_filename,
};
use uuid::Uuid;

const PROVIDER: &str = "7f7db7d8-68b4-4f71-9769-065b5c4f941c";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_bytes() -> Vec<u8> {
    std::fs::read(root().join("tests/fixtures/endpoint_discovery/descriptor.json"))
        .expect("read fixture")
}

fn provider() -> Uuid {
    Uuid::parse_str(PROVIDER).unwrap()
}

fn document() -> Value {
    serde_json::from_slice(&fixture_bytes()).unwrap()
}

fn parse(document: &Value) -> Result<EndpointDescriptor, E> {
    parse_descriptor(&serde_json::to_vec(document).unwrap())
}

#[test]
fn canonical_descriptor_round_trips_byte_for_byte() {
    let descriptor = parse_descriptor(&fixture_bytes()).expect("valid descriptor");
    assert_eq!(descriptor.provider_instance_id(), provider());
    assert_eq!(descriptor.endpoint_generation(), 4);
    assert_eq!(descriptor.to_json_bytes().unwrap(), fixture_bytes());
    assert_eq!(
        socket_filename(&provider(), 4).unwrap(),
        Path::new(descriptor.socket_path())
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
    );
}

#[test]
fn descriptor_document_satisfies_the_published_schema() {
    let schema: Value = serde_json::from_slice(
        &std::fs::read(root().join(
            "schemas/stateforge_protocol/sfp/endpoint_discovery/v1/endpoint_descriptor.schema.json",
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(jsonschema::draft202012::meta::is_valid(&schema));
    assert!(jsonschema::is_valid(&schema, &document()));
    let generation = &schema["properties"]["endpoint_generation"];
    assert_eq!(generation["minimum"], json!(MIN_ENDPOINT_GENERATION));
    assert_eq!(generation["maximum"], json!(MAX_ENDPOINT_GENERATION));
}

#[test]
fn values_outside_descriptor_v1_are_rejected() {
    let socket = format!("/run/stateforge-agent/providers/{PROVIDER}.4.sock");
    let cases: [(&str, Value, E); 11] = [
        ("schema_version", json!(null), E::Malformed),
        ("schema_version", json!("2"), E::UnsupportedSchemaVersion),
        ("provider_instance_id", json!(1), E::Malformed),
        (
            "provider_instance_id",
            json!("not-a-uuid"),
            E::InvalidProviderInstanceId,
        ),
        (
            "provider_instance_id",
            json!(PROVIDER.to_uppercase()),
            E::InvalidProviderInstanceId,
        ),
        ("endpoint_generation", json!(true), E::Malformed),
        (
            "endpoint_generation",
            json!(0),
            E::InvalidEndpointGeneration,
        ),
        (
            "endpoint_generation",
            json!(MAX_ENDPOINT_GENERATION + 1),
            E::InvalidEndpointGeneration,
        ),
        (
            "transport",
            json!({"type": "tcp", "socket_path": socket}),
            E::UnsupportedTransport,
        ),
        (
            "transport",
            json!({"type": "unix", "socket_path": 1}),
            E::Malformed,
        ),
        (
            "transport",
            json!({"type": "unix", "socket_path": "relative.sock"}),
            E::InvalidSocketPath,
        ),
    ];
    for (field, value, expected) in cases {
        let mut document = document();
        document[field] = value.clone();
        assert_eq!(parse(&document), Err(expected), "{field} = {value}");
    }
}

#[test]
fn ambiguous_or_unparseable_documents_are_rejected() {
    let mut missing = document();
    missing.as_object_mut().unwrap().remove("transport");
    let mut unknown = document();
    unknown["unexpected"] = json!(true);
    for document in [missing, unknown] {
        assert_eq!(parse(&document), Err(E::Malformed));
    }
    let duplicate = format!(
        r#"{{"schema_version":"1","schema_version":"1","provider_instance_id":"{PROVIDER}","endpoint_generation":4,"transport":{{"type":"unix","socket_path":"/run/p.sock"}}}}"#
    );
    assert_eq!(parse_descriptor(duplicate.as_bytes()), Err(E::Malformed));
    let transport_array = format!(
        r#"{{"schema_version":"1","provider_instance_id":"{PROVIDER}","endpoint_generation":4,"transport":[]}}"#
    );
    for content in [b"not-json".as_slice(), b"[]", transport_array.as_bytes()] {
        assert_eq!(parse_descriptor(content), Err(E::Malformed));
    }
    assert_eq!(parse_descriptor(b""), Err(E::Empty));
    assert_eq!(
        parse_descriptor(&vec![b'x'; MAX_DESCRIPTOR_BYTES + 1]),
        Err(E::TooLarge)
    );
}

#[test]
fn construction_and_serialization_enforce_the_contract() {
    let version_one = Uuid::parse_str("00000000-0000-1000-8000-000000000000").unwrap();
    let cases = [
        (version_one, 4, "/run/p.sock", E::InvalidProviderInstanceId),
        (provider(), 0, "/run/p.sock", E::InvalidEndpointGeneration),
        (provider(), 4, "", E::InvalidSocketPath),
        (provider(), 4, "relative.sock", E::InvalidSocketPath),
        (provider(), 4, "/run/provider\0.sock", E::InvalidSocketPath),
    ];
    for (identity, generation, socket, expected) in cases {
        assert_eq!(
            EndpointDescriptor::new(identity, generation, socket.to_owned()),
            Err(expected),
            "{socket:?}"
        );
    }
    let long = EndpointDescriptor::new(
        provider(),
        4,
        format!("/{}", "x".repeat(MAX_DESCRIPTOR_BYTES)),
    )
    .unwrap();
    assert_eq!(long.to_json_bytes(), Err(E::TooLarge));
}

#[test]
fn file_names_are_derived_from_valid_identities() {
    assert_eq!(
        descriptor_filename(&provider()).unwrap(),
        format!("{PROVIDER}.sfp.json")
    );
    assert_eq!(
        socket_filename(&provider(), 4).unwrap(),
        format!("{PROVIDER}.4.sock")
    );
    assert_eq!(
        provider_instance_id_from_descriptor_filename(&format!("{PROVIDER}.sfp.json")),
        Ok(provider())
    );
    let version_one = Uuid::parse_str("00000000-0000-1000-8000-000000000000").unwrap();
    assert_eq!(
        descriptor_filename(&version_one),
        Err(E::InvalidProviderInstanceId)
    );
    assert_eq!(
        socket_filename(&provider(), 0),
        Err(E::InvalidEndpointGeneration)
    );
    for name in [
        "provider.json".to_owned(),
        format!("{}.sfp.json", PROVIDER.to_uppercase()),
    ] {
        assert_eq!(
            provider_instance_id_from_descriptor_filename(&name),
            Err(E::InvalidFilename)
        );
    }
}

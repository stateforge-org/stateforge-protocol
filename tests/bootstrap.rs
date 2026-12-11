use std::path::Path;

use serde_json::Value;
use stateforge_protocol::sfp::bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS;
use stateforge_protocol::sfp::bootstrap::v1::validation::{
    BootstrapValidationError as E, validate_handshake_request, validate_handshake_response,
};
use stateforge_protocol::sfp::bootstrap::v1::{
    HandshakeRequest, HandshakeResponse, ProtocolVersion,
};
use uuid::Uuid;

type Case<M> = (&'static str, fn(&mut M), E);

fn fixture() -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bootstrap/handshake.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("read handshake fixture"))
        .expect("parse handshake fixture")
}

fn request() -> HandshakeRequest {
    serde_json::from_value(fixture()["request"].clone()).expect("ProtoJSON request")
}

fn response() -> HandshakeResponse {
    serde_json::from_value(fixture()["response"].clone()).expect("ProtoJSON response")
}

#[test]
fn shared_handshake_fixture_is_valid() {
    let request = validate_handshake_request(&request()).expect("valid request");
    let response = validate_handshake_response(&response()).expect("valid response");

    assert_eq!(
        request.agent_runtime_id,
        Uuid::parse_str("d81855f6-79ac-4b49-9f1a-c9f0985e7c58").unwrap()
    );
    assert_eq!(request.expected_endpoint_generation, 4);
    assert_eq!(
        request.supported_sfp_versions,
        [ProtocolVersion { major: 1, minor: 0 }]
    );
    assert_eq!(
        response.provider_instance_id,
        request.expected_provider_instance_id
    );
    assert_eq!(response.session_id, "session-A");
}

#[test]
fn shared_handshake_fixture_round_trips_through_protojson() {
    let fixture = fixture();
    assert_eq!(serde_json::to_value(request()).unwrap(), fixture["request"]);
    assert_eq!(
        serde_json::to_value(response()).unwrap(),
        fixture["response"]
    );
}

#[test]
fn rejects_invalid_handshake_requests() {
    let cases: [Case<HandshakeRequest>; 8] = [
        (
            "missing runtime",
            |r| r.agent_runtime = None,
            E::MissingAgentRuntime,
        ),
        (
            "invalid runtime id",
            |r| r.agent_runtime.as_mut().unwrap().runtime_id = "not-a-uuid".into(),
            E::InvalidAgentRuntimeId,
        ),
        (
            "missing software version",
            |r| r.agent_runtime.as_mut().unwrap().software_version.clear(),
            E::MissingAgentSoftwareVersion,
        ),
        (
            "uppercase provider id",
            |r| r.expected_provider_instance_id = r.expected_provider_instance_id.to_uppercase(),
            E::InvalidExpectedProviderInstanceId,
        ),
        (
            "unallocated generation",
            |r| r.expected_endpoint_generation = 0,
            E::InvalidExpectedEndpointGeneration,
        ),
        (
            "no versions",
            |r| r.supported_sfp_versions.clear(),
            E::MissingSupportedVersions,
        ),
        (
            "duplicate versions",
            |r| {
                r.supported_sfp_versions
                    .push(ProtocolVersion { major: 1, minor: 0 })
            },
            E::DuplicateSupportedVersions,
        ),
        (
            "zero major version",
            |r| r.supported_sfp_versions[0].major = 0,
            E::InvalidSupportedVersion,
        ),
    ];
    for (name, change, expected) in cases {
        let mut request = request();
        change(&mut request);
        assert_eq!(
            validate_handshake_request(&request),
            Err(expected),
            "{name}"
        );
    }
}

#[test]
fn rejects_invalid_handshake_responses() {
    let cases: [Case<HandshakeResponse>; 8] = [
        (
            "invalid provider id",
            |r| r.provider_instance_id = "not-a-uuid".into(),
            E::InvalidProviderInstanceId,
        ),
        (
            "unallocated generation",
            |r| r.endpoint_generation = 0,
            E::InvalidEndpointGeneration,
        ),
        (
            "generation beyond the signed range",
            |r| r.endpoint_generation = u64::MAX,
            E::InvalidEndpointGeneration,
        ),
        (
            "missing version",
            |r| r.selected_sfp_version = None,
            E::MissingSelectedVersion,
        ),
        (
            "zero major version",
            |r| r.selected_sfp_version.as_mut().unwrap().major = 0,
            E::InvalidSelectedVersion,
        ),
        (
            "uppercase runtime id",
            |r| r.provider_runtime_id = r.provider_runtime_id.to_uppercase(),
            E::InvalidProviderRuntimeId,
        ),
        (
            "empty session",
            |r| r.session_id.clear(),
            E::InvalidSessionId,
        ),
        (
            "oversized session",
            |r| r.session_id = "x".repeat(MAX_SESSION_ID_CODE_POINTS + 1),
            E::InvalidSessionId,
        ),
    ];
    for (name, change, expected) in cases {
        let mut response = response();
        change(&mut response);
        assert_eq!(
            validate_handshake_response(&response),
            Err(expected),
            "{name}"
        );
    }
}

#[test]
fn session_limit_counts_code_points_not_bytes() {
    let mut response = response();
    response.session_id = "é".repeat(MAX_SESSION_ID_CODE_POINTS);
    assert!(validate_handshake_response(&response).is_ok());
}

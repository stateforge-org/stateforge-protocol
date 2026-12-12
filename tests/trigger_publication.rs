use std::path::Path;

use pbjson_types::{Duration, Struct};
use serde_json::{Value, json};
use stateforge_protocol::sfp::declared_schema::DeclaredSchema;
use stateforge_protocol::sfp::field::FieldRule;
use stateforge_protocol::sfp::json_value::JsonValueViolation;
use stateforge_protocol::sfp::trigger_publication::v1::contract::{
    MAX_IN_FLIGHT_PUBLICATIONS, MAX_PAYLOAD_CONTAINER_ENTRIES,
    MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS, MAX_PAYLOAD_STRING_CODE_POINTS,
};
use stateforge_protocol::sfp::trigger_publication::v1::stream_triggers_request::Message as Request;
use stateforge_protocol::sfp::trigger_publication::v1::stream_triggers_response::Message as Response;
use stateforge_protocol::sfp::trigger_publication::v1::validation::{
    TriggerPublicationValidationError, TriggerViolation as V, canonical_publication_content,
    compute_publication_content_fingerprint, validate_publication_acknowledgement,
    validate_stream_open_exchange, validate_stream_request, validate_stream_response,
    validate_trigger_acknowledgement, validate_trigger_publication,
};
use stateforge_protocol::sfp::trigger_publication::v1::{
    StreamTriggersRequest, StreamTriggersResponse, TriggerAcknowledgement,
    TriggerAcknowledgementDisposition, TriggerPublication, TriggerRejectionReason,
    TriggerStreamOpen, TriggerStreamReady,
};

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/trigger_publication")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read fixture"))
        .expect("parse fixture")
}

fn request(name: &str) -> StreamTriggersRequest {
    serde_json::from_value(fixture(name)).expect("ProtoJSON request envelope")
}

fn response(name: &str) -> StreamTriggersResponse {
    serde_json::from_value(fixture(name)).expect("ProtoJSON response envelope")
}

fn open() -> TriggerStreamOpen {
    match request("open.json").message {
        Some(Request::Open(open)) => open,
        other => panic!("expected open, found {other:?}"),
    }
}

fn ready() -> TriggerStreamReady {
    match response("ready.json").message {
        Some(Response::Ready(ready)) => ready,
        other => panic!("expected ready, found {other:?}"),
    }
}

fn publication() -> TriggerPublication {
    match response("publication.json").message {
        Some(Response::Publication(publication)) => publication,
        other => panic!("expected publication, found {other:?}"),
    }
}

fn acknowledgement(name: &str) -> TriggerAcknowledgement {
    match request(name).message {
        Some(Request::Acknowledgement(acknowledgement)) => acknowledgement,
        other => panic!("expected acknowledgement, found {other:?}"),
    }
}

fn rejection(result: Result<(), TriggerPublicationValidationError>) -> (String, V) {
    let error = result.expect_err("should be rejected");
    (error.field().to_owned(), *error.violation())
}

fn field(name: &str, rule: FieldRule) -> (String, V) {
    (name.to_owned(), V::Field(rule))
}

fn with_payload(payload: Value) -> TriggerPublication {
    let mut publication = publication();
    publication.payload = Some(serde_json::from_value::<Struct>(payload).unwrap());
    publication
}

#[test]
fn valid_vectors_validate_and_round_trip() {
    for name in [
        "open.json",
        "acknowledgement-accepted-new.json",
        "acknowledgement-accepted-duplicate.json",
        "acknowledgement-rejected.json",
    ] {
        let message = request(name);
        assert_eq!(validate_stream_request(&message), Ok(()), "{name}");
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            fixture(name),
            "{name}"
        );
    }
    for name in ["ready.json", "publication.json"] {
        let message = response(name);
        assert_eq!(validate_stream_response(&message), Ok(()), "{name}");
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            fixture(name),
            "{name}"
        );
    }
    assert_eq!(validate_stream_open_exchange(&open(), &ready()), Ok(()));
    for name in [
        "acknowledgement-accepted-new.json",
        "acknowledgement-accepted-duplicate.json",
        "acknowledgement-rejected.json",
    ] {
        assert_eq!(
            validate_publication_acknowledgement(&publication(), &acknowledgement(name)),
            Ok(()),
            "{name}"
        );
    }
}

#[test]
fn invalid_vectors_are_rejected() {
    assert_eq!(
        rejection(validate_stream_request(&request(
            "invalid/default-open.json"
        ))),
        field(
            "open.sessionBinding.expectedProviderInstanceId",
            FieldRule::Format
        )
    );
    for name in [
        "invalid/accepted-with-rejection.json",
        "invalid/rejected-without-rejection.json",
    ] {
        assert_eq!(
            rejection(validate_stream_request(&request(name))),
            ("acknowledgement.rejection".to_owned(), V::RejectionPresence),
            "{name}"
        );
    }
    // A field outside the contract cannot be decoded at all.
    assert!(
        serde_json::from_value::<StreamTriggersResponse>(fixture(
            "invalid/source-identity-publication.json"
        ))
        .is_err()
    );
}

#[test]
fn default_envelopes_are_not_wildcards() {
    assert_eq!(
        rejection(validate_stream_request(&StreamTriggersRequest::default())),
        ("request".to_owned(), V::EmptyEnvelope)
    );
    assert_eq!(
        rejection(validate_stream_response(&StreamTriggersResponse::default())),
        ("response".to_owned(), V::EmptyEnvelope)
    );
}

#[test]
fn stream_handshake_fields_and_fences_are_checked() {
    type Change<M> = fn(&mut M);
    let open_cases: [(Change<TriggerStreamOpen>, &str, FieldRule); 5] = [
        (
            |o| o.session_binding = None,
            "open.sessionBinding",
            FieldRule::Missing,
        ),
        (
            |o| {
                o.session_binding
                    .as_mut()
                    .unwrap()
                    .expected_provider_instance_id = "not-a-uuid".into()
            },
            "open.sessionBinding.expectedProviderInstanceId",
            FieldRule::Format,
        ),
        (
            |o| {
                o.session_binding
                    .as_mut()
                    .unwrap()
                    .expected_endpoint_generation = 0
            },
            "open.sessionBinding.expectedEndpointGeneration",
            FieldRule::Range,
        ),
        (
            |o| o.requested_max_in_flight_publications = 0,
            "open.requestedMaxInFlightPublications",
            FieldRule::Range,
        ),
        (
            |o| o.requested_max_in_flight_publications = MAX_IN_FLIGHT_PUBLICATIONS as u32 + 1,
            "open.requestedMaxInFlightPublications",
            FieldRule::Range,
        ),
    ];
    for (change, name, rule) in open_cases {
        let mut open = open();
        change(&mut open);
        assert_eq!(
            rejection(validate_stream_open_exchange(&open, &ready())),
            field(name, rule)
        );
    }

    let fences: [(Change<TriggerStreamReady>, &str); 4] = [
        (
            |r| r.provider_instance_id = "68d818de-3671-471d-a0ba-044cf60e2c8e".into(),
            "exchange.providerInstanceId",
        ),
        (
            |r| r.endpoint_generation += 1,
            "exchange.endpointGeneration",
        ),
        (
            |r| r.session_id = "another-session".into(),
            "exchange.sessionId",
        ),
        (
            |r| r.manifest_revision = format!("sha256:{}", "0".repeat(64)),
            "exchange.manifestRevision",
        ),
    ];
    for (change, name) in fences {
        let mut ready = ready();
        change(&mut ready);
        assert_eq!(
            rejection(validate_stream_open_exchange(&open(), &ready)),
            (name.to_owned(), V::Mismatch)
        );
    }
    let mut larger = ready();
    larger.maximum_in_flight_publications = open().requested_max_in_flight_publications + 1;
    assert_eq!(
        rejection(validate_stream_open_exchange(&open(), &larger)).1,
        V::LargerReceiveWindow
    );
}

#[test]
fn publication_payload_is_bounded() {
    let longest = "x".repeat(MAX_PAYLOAD_STRING_CODE_POINTS);
    assert_eq!(
        validate_trigger_publication(&with_payload(json!({"repository": longest}))),
        Ok(())
    );
    let longer = "x".repeat(MAX_PAYLOAD_STRING_CODE_POINTS + 1);
    assert_eq!(
        rejection(validate_trigger_publication(&with_payload(
            json!({"repository": longer})
        ))),
        (
            "publication.payload".to_owned(),
            V::Payload(JsonValueViolation::StringLength)
        )
    );
    let name = "😀".repeat(MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS);
    assert_eq!(
        validate_trigger_publication(&with_payload(json!({name: "value"}))),
        Ok(())
    );
    let name = "😀".repeat(MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS + 1);
    assert_eq!(
        rejection(validate_trigger_publication(&with_payload(
            json!({name: "value"})
        )))
        .1,
        V::Payload(JsonValueViolation::PropertyNameLength)
    );

    let wide: serde_json::Map<String, Value> = (0..=MAX_PAYLOAD_CONTAINER_ENTRIES)
        .map(|i| (format!("key_{i}"), json!(i)))
        .collect();
    assert_eq!(
        rejection(validate_trigger_publication(&with_payload(Value::Object(
            wide
        ))))
        .1,
        V::Payload(JsonValueViolation::Entries)
    );

    let mut missing = publication();
    missing.payload = None;
    assert_eq!(
        rejection(validate_trigger_publication(&missing)),
        field("publication.payload", FieldRule::Missing)
    );
    let mut identifier = publication();
    identifier.trigger_identifier = "not-an-identifier".into();
    assert_eq!(
        rejection(validate_trigger_publication(&identifier)),
        field("publication.triggerIdentifier", FieldRule::Format)
    );
    let mut observed = publication();
    observed.observed_at = None;
    assert_eq!(
        rejection(validate_trigger_publication(&observed)),
        field("publication.observedAt", FieldRule::Missing)
    );
}

#[test]
fn rejection_retry_after_rules() {
    let rejected = || acknowledgement("acknowledgement-rejected.json");
    let mut not_retryable = rejected();
    let rejection_detail = not_retryable.rejection.as_mut().unwrap();
    rejection_detail.retryable = false;
    rejection_detail.retry_after = Some(Duration {
        seconds: 5,
        nanos: 0,
    });
    assert_eq!(
        rejection(validate_trigger_acknowledgement(&not_retryable)).1,
        V::RetryAfterWithoutRetry
    );

    for (duration, valid) in [
        (
            Duration {
                seconds: 0,
                nanos: 500_000_000,
            },
            true,
        ),
        (
            Duration {
                seconds: 0,
                nanos: 1,
            },
            true,
        ),
        (
            Duration {
                seconds: 0,
                nanos: 0,
            },
            false,
        ),
    ] {
        let mut acknowledgement = rejected();
        let detail = acknowledgement.rejection.as_mut().unwrap();
        detail.retryable = true;
        detail.retry_after = Some(duration);
        assert_eq!(
            validate_trigger_acknowledgement(&acknowledgement).is_ok(),
            valid,
            "{duration:?}"
        );
    }

    let mut unspecified = rejected();
    unspecified.rejection.as_mut().unwrap().reason = TriggerRejectionReason::Unspecified as i32;
    assert_eq!(
        rejection(validate_trigger_acknowledgement(&unspecified)),
        field("acknowledgement.rejection.reason", FieldRule::Unsupported)
    );
    let mut disposition = rejected();
    disposition.disposition = TriggerAcknowledgementDisposition::Unspecified as i32;
    assert_eq!(
        rejection(validate_trigger_acknowledgement(&disposition)),
        field("acknowledgement.disposition", FieldRule::Unsupported)
    );
    let mut other = acknowledgement("acknowledgement-accepted-new.json");
    other.publication_id = "22222222-2222-4222-8222-222222222222".into();
    assert_eq!(
        rejection(validate_publication_acknowledgement(&publication(), &other)).1,
        V::Mismatch
    );
}

#[test]
fn every_rejection_reason_is_a_known_value() {
    let cases: Vec<Value> = serde_json::from_value(fixture("rejection-cases.json")).unwrap();
    for case in cases {
        let reason = TriggerRejectionReason::from_str_name(case["reason"].as_str().unwrap())
            .expect("known reason");
        let mut acknowledgement = acknowledgement("acknowledgement-rejected.json");
        let detail = acknowledgement.rejection.as_mut().unwrap();
        detail.reason = reason as i32;
        detail.retryable = case["retryable"].as_bool().unwrap();
        assert_eq!(
            validate_trigger_acknowledgement(&acknowledgement),
            Ok(()),
            "{reason:?}"
        );
    }
}

#[test]
fn content_fingerprint_matches_the_golden_vector() {
    let vector = fixture("content-fingerprint-vector.json");
    let content = canonical_publication_content(&publication()).unwrap();
    assert_eq!(
        std::str::from_utf8(&content).unwrap(),
        vector["canonicalJson"]
    );
    assert_eq!(
        compute_publication_content_fingerprint(&publication()).unwrap(),
        vector["fingerprint"]
    );

    let mut redelivered = publication();
    redelivered.publication_id = "22222222-2222-4222-8222-222222222222".into();
    assert_eq!(
        compute_publication_content_fingerprint(&redelivered),
        compute_publication_content_fingerprint(&publication())
    );

    let original = compute_publication_content_fingerprint(&publication()).unwrap();
    let changes: [fn(&mut TriggerPublication); 3] = [
        |p| p.trigger_identifier = "stateforge.git/reference.deleted@1".into(),
        |p| p.observed_at.as_mut().unwrap().seconds += 60,
        |p| {
            let mut payload = serde_json::to_value(p.payload.take().unwrap()).unwrap();
            payload["ref"] = json!("refs/heads/main");
            p.payload = Some(serde_json::from_value(payload).unwrap());
        },
    ];
    for change in changes {
        let mut changed = publication();
        change(&mut changed);
        assert_ne!(
            compute_publication_content_fingerprint(&changed).unwrap(),
            original
        );
    }
}

#[test]
fn payload_is_checked_against_the_declared_trigger_schema() {
    let declaration = fixture("trigger-declaration.json");
    assert_eq!(
        declaration["triggerIdentifier"],
        json!(publication().trigger_identifier)
    );
    let schema: Struct = serde_json::from_value(declaration["payloadSchema"].clone()).unwrap();
    let declared = DeclaredSchema::compile(&schema).expect("declared schema compiles");

    assert_eq!(
        declared.validate(publication().payload.as_ref().unwrap()),
        Ok(())
    );
    let invalid = with_payload(json!({
        "repository": "stateforge-org/stateforge-protocol",
        "ref": "refs/heads/mvp/implementation",
        "commitSha": "not-a-commit-sha",
    }));
    let violation = declared
        .validate(invalid.payload.as_ref().unwrap())
        .unwrap_err();
    assert_eq!(violation.keyword, "pattern");
    assert!(!violation.to_string().contains("not-a-commit-sha"));
}

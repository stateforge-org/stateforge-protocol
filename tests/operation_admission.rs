use std::path::Path;

use pbjson_types::Duration;
use serde_json::{Value, json};
use stateforge_protocol::sfp::field::FieldRule;
use stateforge_protocol::sfp::json_value::JsonValueViolation;
use stateforge_protocol::sfp::operation_admission::v1::contract::{
    MAX_JSON_CONTAINER_ENTRIES, admission_error_contract,
};
use stateforge_protocol::sfp::operation_admission::v1::validation::{
    AdmissionViolation as V, OperationAdmissionValidationError, canonical_invocation,
    compute_request_fingerprint, validate_admission_error_detail, validate_admission_exchange,
    validate_admission_rejection, validate_start_operation_request,
    validate_start_operation_response,
};
use stateforge_protocol::sfp::operation_admission::v1::{
    AdmissionDisposition, AdmissionErrorReason, AdmissionMode, OperationAdmissionErrorDetail,
    StartOperationRequest, StartOperationResponse,
};
use tonic::Code;

type Change<M> = fn(&mut M);

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/operation_admission")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read fixture"))
        .expect("parse fixture")
}

fn request() -> StartOperationRequest {
    serde_json::from_value(fixture("request.json")).expect("ProtoJSON request")
}

fn accepted() -> StartOperationResponse {
    serde_json::from_value(fixture("response-accepted-new.json")).expect("ProtoJSON response")
}

fn resolved() -> StartOperationResponse {
    serde_json::from_value(fixture("response-resolved-existing.json")).expect("ProtoJSON response")
}

fn rejection<T: std::fmt::Debug>(
    result: Result<T, OperationAdmissionValidationError>,
) -> (String, V) {
    let error = result.expect_err("should be rejected");
    (error.field().to_owned(), *error.violation())
}

fn field(name: &str, rule: FieldRule) -> (String, V) {
    (name.to_owned(), V::Field(rule))
}

fn error_detail(case: &Value) -> OperationAdmissionErrorDetail {
    OperationAdmissionErrorDetail {
        operation_id: "22222222-2222-4222-8222-222222222222".to_owned(),
        reason: AdmissionErrorReason::from_str_name(case["reason"].as_str().unwrap()).unwrap()
            as i32,
        retryable: case["retryable"].as_bool().unwrap(),
        retry_after: None,
        explanation: "Sanitized explanation.".to_owned(),
    }
}

fn reconnected_request() -> StartOperationRequest {
    let mut request = request();
    request
        .session_binding
        .as_mut()
        .unwrap()
        .expected_session_id = resolved().session_id;
    request
}

fn canonical(value: &Value) -> Vec<u8> {
    stateforge_protocol::sfp::canonical_json::to_vec(value, None).unwrap()
}

#[test]
fn shared_vectors_validate_and_round_trip() {
    assert_eq!(validate_start_operation_request(&request()), Ok(()));
    assert_eq!(validate_admission_exchange(&request(), &accepted()), Ok(()));
    assert_eq!(
        validate_admission_exchange(&reconnected_request(), &resolved()),
        Ok(())
    );
    // A retry after reconnecting resolves to the same immutable record.
    assert_eq!(accepted().record, resolved().record);

    // Struct numbers are doubles, so compare canonical bytes: 300.0 and 300 encode alike.
    assert_eq!(
        canonical(&serde_json::to_value(request()).unwrap()),
        canonical(&fixture("request.json"))
    );
    for (name, response) in [
        ("response-accepted-new.json", accepted()),
        ("response-resolved-existing.json", resolved()),
    ] {
        assert_eq!(
            serde_json::to_value(&response).unwrap(),
            fixture(name),
            "{name}"
        );
    }
}

#[test]
fn request_fingerprint_matches_the_golden_vector() {
    let vector = fixture("fingerprint-vector.json");
    let invocation = request().invocation.unwrap();
    let preimage = canonical_invocation(&invocation).unwrap();
    assert_eq!(
        std::str::from_utf8(&preimage).unwrap(),
        vector["canonicalJson"]
    );
    assert_eq!(
        compute_request_fingerprint(&invocation).unwrap(),
        vector["fingerprint"]
    );
}

#[test]
fn every_immutable_change_changes_the_fingerprint_and_controls_do_not() {
    let fingerprint = |request: &StartOperationRequest| {
        compute_request_fingerprint(request.invocation.as_ref().unwrap()).unwrap()
    };
    let original = fingerprint(&request());
    let changes: [Change<StartOperationRequest>; 5] = [
        |r| {
            r.invocation.as_mut().unwrap().operation_id =
                "33333333-3333-4333-8333-333333333333".into()
        },
        |r| {
            r.invocation.as_mut().unwrap().operation_identifier =
                "example.database/maintenance.vacuum@1".into()
        },
        |r| {
            r.invocation
                .as_mut()
                .unwrap()
                .execution_deadline
                .as_mut()
                .unwrap()
                .seconds += 1
        },
        |r| {
            r.invocation
                .as_mut()
                .unwrap()
                .contract
                .as_mut()
                .unwrap()
                .manifest_revision = format!("sha256:{}", "b".repeat(64))
        },
        |r| {
            let invocation = r.invocation.as_mut().unwrap();
            let mut payload = serde_json::to_value(invocation.payload.take().unwrap()).unwrap();
            payload["mode"] = json!("offline");
            invocation.payload = Some(serde_json::from_value(payload).unwrap());
        },
    ];
    for change in changes {
        let mut changed = request();
        change(&mut changed);
        assert_ne!(fingerprint(&changed), original);
    }
    let mut controls = request();
    controls.admission_mode = AdmissionMode::ResolveOnly as i32;
    controls
        .session_binding
        .as_mut()
        .unwrap()
        .expected_endpoint_generation += 1;
    controls
        .session_binding
        .as_mut()
        .unwrap()
        .expected_session_id = "reconnected-session".into();
    assert_eq!(fingerprint(&controls), original);
}

#[test]
fn invalid_requests_are_rejected_by_field() {
    let invalid: StartOperationRequest =
        serde_json::from_value(fixture("invalid/default-request.json")).unwrap();
    assert_eq!(
        rejection(validate_start_operation_request(&invalid)),
        field(
            "request.sessionBinding.expectedProviderInstanceId",
            FieldRule::Format
        )
    );
    assert!(
        serde_json::from_value::<StartOperationRequest>(fixture(
            "invalid/payload-array-request.json"
        ))
        .is_err(),
        "a payload that is not an object cannot be decoded"
    );
    assert_eq!(
        rejection(validate_start_operation_request(
            &StartOperationRequest::default()
        )),
        field("request.sessionBinding", FieldRule::Missing)
    );

    let cases: [(Change<StartOperationRequest>, &str, FieldRule); 9] = [
        (
            |r| {
                r.session_binding
                    .as_mut()
                    .unwrap()
                    .expected_endpoint_generation = 0
            },
            "request.sessionBinding.expectedEndpointGeneration",
            FieldRule::Range,
        ),
        (
            |r| {
                r.session_binding
                    .as_mut()
                    .unwrap()
                    .expected_session_id
                    .clear()
            },
            "request.sessionBinding.expectedSessionId",
            FieldRule::Length,
        ),
        (
            |r| r.admission_mode = AdmissionMode::Unspecified as i32,
            "request.admissionMode",
            FieldRule::Unsupported,
        ),
        (
            |r| r.invocation = None,
            "request.invocation",
            FieldRule::Missing,
        ),
        (
            |r| r.invocation.as_mut().unwrap().operation_id = "not-a-uuid".into(),
            "invocation.operationId",
            FieldRule::Format,
        ),
        (
            |r| r.invocation.as_mut().unwrap().operation_identifier = "not-an-identifier".into(),
            "invocation.operationIdentifier",
            FieldRule::Format,
        ),
        (
            |r| r.invocation.as_mut().unwrap().execution_deadline = None,
            "invocation.executionDeadline",
            FieldRule::Missing,
        ),
        (
            |r| r.invocation.as_mut().unwrap().contract = None,
            "invocation.contract",
            FieldRule::Missing,
        ),
        (
            |r| r.invocation.as_mut().unwrap().execution_context = None,
            "invocation.executionContext",
            FieldRule::Missing,
        ),
    ];
    for (change, name, rule) in cases {
        let mut request = request();
        change(&mut request);
        assert_eq!(
            rejection(validate_start_operation_request(&request)),
            field(name, rule),
            "{name}"
        );
    }

    let mut wide = request();
    let entries: serde_json::Map<String, Value> = (0..=MAX_JSON_CONTAINER_ENTRIES)
        .map(|i| (format!("k{i}"), json!(i)))
        .collect();
    wide.invocation.as_mut().unwrap().payload =
        Some(serde_json::from_value(Value::Object(entries)).unwrap());
    assert_eq!(
        rejection(validate_start_operation_request(&wide)),
        (
            "invocation.payload".to_owned(),
            V::Json(JsonValueViolation::Entries)
        )
    );
}

#[test]
fn response_records_follow_generation_and_expiry_rules() {
    let cases: [(Change<StartOperationResponse>, &str, V); 5] = [
        (
            |r| r.disposition = AdmissionDisposition::Unspecified as i32,
            "response.disposition",
            V::Field(FieldRule::Unsupported),
        ),
        (
            |r| r.record = None,
            "response.record",
            V::Field(FieldRule::Missing),
        ),
        (
            |r| {
                let record = r.record.as_mut().unwrap();
                record.record_expires_at = record.admitted_at;
            },
            "record.recordExpiresAt",
            V::ExpiryNotAfterAdmission,
        ),
        (
            |r| r.record.as_mut().unwrap().admitted_endpoint_generation = r.endpoint_generation + 1,
            "response.record.admittedEndpointGeneration",
            V::FutureAdmissionGeneration,
        ),
        (
            |r| r.record.as_mut().unwrap().admitted_endpoint_generation = r.endpoint_generation - 1,
            "response.record.admittedEndpointGeneration",
            V::NewAdmissionNotCurrent,
        ),
    ];
    for (change, name, violation) in cases {
        let mut response = accepted();
        change(&mut response);
        assert_eq!(
            rejection(validate_start_operation_response(&response)),
            (name.to_owned(), violation),
            "{name}"
        );
    }
    // A resolved record may come from an earlier generation.
    let mut older = resolved();
    older.endpoint_generation += 1;
    assert_eq!(validate_start_operation_response(&older), Ok(()));
}

#[test]
fn every_error_case_matches_its_rejection_contract() {
    let cases: Vec<Value> = serde_json::from_value(fixture("error-cases.json")).unwrap();
    assert_eq!(cases.len(), 10);
    for case in &cases {
        let detail = error_detail(case);
        let status = case["grpcStatus"].as_str().unwrap();
        let code = [
            ("INVALID_ARGUMENT", Code::InvalidArgument),
            ("UNIMPLEMENTED", Code::Unimplemented),
            ("FAILED_PRECONDITION", Code::FailedPrecondition),
            ("RESOURCE_EXHAUSTED", Code::ResourceExhausted),
            ("UNAVAILABLE", Code::Unavailable),
            ("ALREADY_EXISTS", Code::AlreadyExists),
            ("DEADLINE_EXCEEDED", Code::DeadlineExceeded),
        ]
        .into_iter()
        .find_map(|(name, code)| (name == status).then_some(code))
        .expect("known status");
        assert_eq!(
            validate_admission_rejection(&detail, code),
            Ok(()),
            "{status}"
        );
        let other = if code == Code::Unavailable {
            Code::Internal
        } else {
            Code::Unavailable
        };
        assert_eq!(
            rejection(validate_admission_rejection(&detail, other)).1,
            V::RejectionContract
        );
        let mut flipped = detail.clone();
        flipped.retryable = !flipped.retryable;
        flipped.retry_after = None;
        assert_eq!(
            rejection(validate_admission_rejection(&flipped, code)).1,
            V::RejectionContract
        );
    }
    assert!(admission_error_contract(AdmissionErrorReason::Unspecified).is_none());
}

#[test]
fn error_details_follow_retry_and_identity_rules() {
    let base = error_detail(&json!({
        "reason": "ADMISSION_ERROR_REASON_PROVIDER_UNAVAILABLE",
        "retryable": true,
    }));
    let mut zero = base.clone();
    zero.retry_after = Some(Duration {
        seconds: 0,
        nanos: 0,
    });
    assert_eq!(validate_admission_error_detail(&zero), Ok(()));

    let mut not_retryable = base.clone();
    not_retryable.retryable = false;
    not_retryable.retry_after = Some(Duration {
        seconds: 5,
        nanos: 0,
    });
    assert_eq!(
        rejection(validate_admission_error_detail(&not_retryable)).1,
        V::RetryAfterWithoutRetry
    );

    let mut unknown_operation = base.clone();
    unknown_operation.operation_id.clear();
    assert_eq!(validate_admission_error_detail(&unknown_operation), Ok(()));
    let mut malformed = base.clone();
    malformed.operation_id = "not-a-uuid".into();
    assert_eq!(
        rejection(validate_admission_error_detail(&malformed)),
        field("error.operationId", FieldRule::Format)
    );
    let mut silent = base;
    silent.explanation.clear();
    assert_eq!(
        rejection(validate_admission_error_detail(&silent)),
        field("error.explanation", FieldRule::Length)
    );
}

#[test]
fn exchange_fences_and_resolve_only_mode_are_enforced() {
    let mut resolve_only = reconnected_request();
    resolve_only.admission_mode = AdmissionMode::ResolveOnly as i32;
    assert_eq!(
        rejection(validate_admission_exchange(&resolve_only, &accepted())).1,
        V::ResolveOnlyAdmittedNew
    );
    assert_eq!(
        validate_admission_exchange(&resolve_only, &resolved()),
        Ok(())
    );

    let fences: [(Change<StartOperationResponse>, &str); 6] = [
        (
            |r| r.provider_instance_id = "68d818de-3671-471d-a0ba-044cf60e2c8e".into(),
            "exchange.providerInstanceId",
        ),
        (
            |r| {
                r.endpoint_generation += 1;
                r.record.as_mut().unwrap().admitted_endpoint_generation += 1;
            },
            "exchange.endpointGeneration",
        ),
        (
            |r| r.session_id = "another-session".into(),
            "exchange.sessionId",
        ),
        (
            |r| r.manifest_revision = format!("sha256:{}", "c".repeat(64)),
            "exchange.manifestRevision",
        ),
        (
            |r| {
                r.record.as_mut().unwrap().operation_id =
                    "33333333-3333-4333-8333-333333333333".into()
            },
            "exchange.operationId",
        ),
        (
            |r| {
                r.record.as_mut().unwrap().request_fingerprint =
                    format!("sha256:{}", "d".repeat(64))
            },
            "exchange.requestFingerprint",
        ),
    ];
    for (change, name) in fences {
        let mut response = accepted();
        change(&mut response);
        assert_eq!(
            rejection(validate_admission_exchange(&request(), &response)),
            (name.to_owned(), V::Mismatch),
            "{name}"
        );
    }
}

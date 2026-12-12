use std::path::Path;

use pbjson_types::{ListValue, Struct, Value as ProtoValue, value::Kind};
use serde_json::{Value, json};
use stateforge_protocol::sfp::capability_assessment::v1::contract::{
    MAX_CONSTRAINTS_PER_OPERATION, MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES,
    MAX_EXECUTION_CONTEXT_JSON_DEPTH, MAX_OPERATION_IDENTIFIERS, MAX_REASONS_PER_OPERATION,
    MAX_REQUIREMENT_FINDINGS_PER_OPERATION,
};
use stateforge_protocol::sfp::capability_assessment::v1::validation::{
    CapabilityAssessmentValidationError, CapabilityViolation as V,
    validate_assess_capabilities_request, validate_assess_capabilities_response,
    validate_assessment_exchange,
};
use stateforge_protocol::sfp::capability_assessment::v1::{
    AssessCapabilitiesRequest, AssessCapabilitiesResponse, ConstraintDetail, ReasonDetail,
    RequirementFinding, RequirementState, SupportState,
};
use stateforge_protocol::sfp::field::FieldRule;
use stateforge_protocol::sfp::json_value::JsonValueViolation;
use stateforge_protocol::sfp::manifest::v1::GetManifestResponse;
use stateforge_protocol::sfp::manifest::v1::validation::{
    ManifestValidationLimits, validate_manifest_exchange,
};

type Change<M> = fn(&mut M);

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/capability_assessment")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read fixture"))
        .expect("parse fixture")
}

fn request() -> AssessCapabilitiesRequest {
    serde_json::from_value(fixture("request.json")).expect("ProtoJSON request")
}

fn response() -> AssessCapabilitiesResponse {
    serde_json::from_value(fixture("response-mixed-states.json")).expect("ProtoJSON response")
}

fn rejection<T: std::fmt::Debug>(
    result: Result<T, CapabilityAssessmentValidationError>,
) -> (String, V) {
    let error = result.expect_err("should be rejected");
    (error.field().to_owned(), *error.violation())
}

fn field(name: &str, rule: FieldRule) -> (String, V) {
    (name.to_owned(), V::Field(rule))
}

fn context(value: Value) -> Struct {
    serde_json::from_value(value).expect("JSON object")
}

#[test]
fn shared_fixtures_validate_as_one_exchange() {
    assert_eq!(
        validate_assessment_exchange(&request(), &response()),
        Ok(())
    );
}

#[test]
fn fixtures_round_trip_through_protojson() {
    assert_eq!(
        serde_json::to_value(request()).unwrap(),
        fixture("request.json")
    );
    assert_eq!(
        serde_json::to_value(response()).unwrap(),
        fixture("response-mixed-states.json")
    );
}

#[test]
fn exchange_correlates_with_the_accepted_manifest() {
    let manifest: GetManifestResponse =
        serde_json::from_value(fixture("accepted-manifest.json")).expect("ProtoJSON manifest");
    let exchange = validate_manifest_exchange(&manifest, &ManifestValidationLimits::default())
        .expect("accepted manifest");
    let request = request();
    assert_eq!(
        exchange.manifest_key.revision,
        request.expected_manifest_revision
    );
    assert_eq!(
        manifest.provider_instance_id,
        request.expected_provider_instance_id
    );
    let declared = &manifest.manifest.as_ref().unwrap().operations;
    assert!(
        request
            .operation_identifiers
            .iter()
            .all(|id| declared.contains_key(id))
    );
}

#[test]
fn invalid_fixtures_are_rejected() {
    let duplicate: AssessCapabilitiesRequest =
        serde_json::from_value(fixture("invalid/duplicate-operation-request.json")).unwrap();
    assert_eq!(
        rejection(validate_assess_capabilities_request(&duplicate)),
        field("request.operationIdentifiers", FieldRule::Duplicate)
    );
    let invariant: AssessCapabilitiesResponse =
        serde_json::from_value(fixture("invalid/invariant-violation-response.json")).unwrap();
    assert_eq!(
        rejection(validate_assess_capabilities_response(&invariant)).1,
        V::InconsistentSupportState
    );
    let unspecified: AssessCapabilitiesResponse =
        serde_json::from_value(fixture("invalid/unspecified-support-state-response.json")).unwrap();
    assert_eq!(
        rejection(validate_assess_capabilities_response(&unspecified)),
        field("response.findings.supportState", FieldRule::Unsupported)
    );
}

#[test]
fn invalid_requests_are_rejected_by_field() {
    let cases: [(Change<AssessCapabilitiesRequest>, &str, FieldRule); 10] = [
        (
            |r| r.assessment_request_id.clear(),
            "request.assessmentRequestId",
            FieldRule::Format,
        ),
        (
            |r| r.assessment_request_id = "not-a-uuid".into(),
            "request.assessmentRequestId",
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
            |r| r.expected_endpoint_generation = u64::MAX,
            "request.expectedEndpointGeneration",
            FieldRule::Range,
        ),
        (
            |r| r.expected_session_id.clear(),
            "request.expectedSessionId",
            FieldRule::Length,
        ),
        (
            |r| r.expected_manifest_revision = "sha256:bad".into(),
            "request.expectedManifestRevision",
            FieldRule::Format,
        ),
        (
            |r| r.execution_context = None,
            "request.executionContext",
            FieldRule::Missing,
        ),
        (
            |r| r.operation_identifiers.clear(),
            "request.operationIdentifiers",
            FieldRule::Count,
        ),
        (
            |r| {
                r.operation_identifiers = (0..=MAX_OPERATION_IDENTIFIERS)
                    .map(|i| format!("example.vendor/op_{i}@1"))
                    .collect()
            },
            "request.operationIdentifiers",
            FieldRule::Count,
        ),
    ];
    for (change, name, rule) in cases {
        let mut request = request();
        change(&mut request);
        assert_eq!(
            rejection(validate_assess_capabilities_request(&request)),
            field(name, rule)
        );
    }
    let mut undeclared = request();
    undeclared.operation_identifiers = vec!["not-an-identifier".into()];
    assert_eq!(
        rejection(validate_assess_capabilities_request(&undeclared)),
        field("request.operationIdentifiers", FieldRule::Format)
    );
}

#[test]
fn execution_context_is_bounded() {
    let nested = |depth: usize| {
        let mut value = json!({"leaf": true});
        for _ in 1..depth {
            value = json!({"child": value});
        }
        context(value)
    };
    let check = |execution_context: Struct| {
        let mut request = request();
        request.execution_context = Some(execution_context);
        validate_assess_capabilities_request(&request)
    };
    assert_eq!(check(nested(MAX_EXECUTION_CONTEXT_JSON_DEPTH)), Ok(()));
    assert_eq!(
        rejection(check(nested(MAX_EXECUTION_CONTEXT_JSON_DEPTH + 1))).1,
        V::ExecutionContext(JsonValueViolation::Nesting)
    );
    let wide: serde_json::Map<String, Value> = (0..=MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES)
        .map(|i| (format!("key_{i}"), json!("value")))
        .collect();
    assert_eq!(
        rejection(check(context(Value::Object(wide)))).1,
        V::ExecutionContext(JsonValueViolation::Entries)
    );
    assert_eq!(
        rejection(check(context(json!({"huge": "x".repeat(2049)})))).1,
        V::ExecutionContext(JsonValueViolation::StringLength)
    );
    assert_eq!(
        rejection(check(context(json!({"k".repeat(129): 1})))).1,
        V::ExecutionContext(JsonValueViolation::PropertyNameLength)
    );
    let mut infinite = Struct::default();
    infinite.fields.insert(
        "value".to_owned(),
        ProtoValue {
            kind: Some(Kind::ListValue(ListValue {
                values: vec![ProtoValue {
                    kind: Some(Kind::NumberValue(f64::INFINITY)),
                }],
            })),
        },
    );
    assert_eq!(
        rejection(check(infinite)).1,
        V::ExecutionContext(JsonValueViolation::NonFiniteNumber)
    );
}

#[test]
fn invalid_responses_are_rejected_by_field() {
    let cases: [(Change<AssessCapabilitiesResponse>, &str, FieldRule); 16] = [
        (
            |r| r.assessment_id = "not-a-uuid".into(),
            "response.assessmentId",
            FieldRule::Format,
        ),
        (
            |r| r.assessment_id = r.assessment_id.to_uppercase(),
            "response.assessmentId",
            FieldRule::Format,
        ),
        (
            |r| r.session_id.clear(),
            "response.sessionId",
            FieldRule::Length,
        ),
        (
            |r| r.manifest_revision = "sha256:bad".into(),
            "response.manifestRevision",
            FieldRule::Format,
        ),
        (
            |r| r.assessment_timestamp = None,
            "response.assessmentTimestamp",
            FieldRule::Missing,
        ),
        (
            |r| r.assessment_timestamp.as_mut().unwrap().nanos = 1_000_000_000,
            "response.assessmentTimestamp",
            FieldRule::Range,
        ),
        (
            |r| r.findings.clear(),
            "response.findings",
            FieldRule::Count,
        ),
        (
            |r| r.findings[0].operation_identifier = "not-an-identifier".into(),
            "response.findings.operationIdentifier",
            FieldRule::Format,
        ),
        (
            |r| r.findings[0].support_state = SupportState::Unspecified as i32,
            "response.findings.supportState",
            FieldRule::Unsupported,
        ),
        (
            |r| r.findings[1].requirement_findings[0].state = RequirementState::Unspecified as i32,
            "response.findings.requirementFindings.state",
            FieldRule::Unsupported,
        ),
        (
            |r| r.findings[1].requirement_findings[0].requirement_id = "not dotted".into(),
            "response.findings.requirementFindings.requirementId",
            FieldRule::Format,
        ),
        (
            |r| r.findings[1].constraints[0].constraint_id = "Not_Dotted".into(),
            "response.findings.constraints.constraintId",
            FieldRule::Format,
        ),
        (
            |r| r.findings[2].reasons[0].reason_code = "not dotted".into(),
            "response.findings.reasons.reasonCode",
            FieldRule::Format,
        ),
        (
            |r| r.findings[2].reasons[0].explanation = "x".repeat(1025),
            "response.findings.reasons.explanation",
            FieldRule::Length,
        ),
        (
            |r| r.findings[1].requirement_findings[0].description = "x".repeat(2049),
            "response.findings.requirementFindings.description",
            FieldRule::Length,
        ),
        (
            |r| r.findings[1].constraints[0].value = "x".repeat(513),
            "response.findings.constraints.value",
            FieldRule::Length,
        ),
    ];
    for (change, name, rule) in cases {
        let mut response = response();
        change(&mut response);
        assert_eq!(
            rejection(validate_assess_capabilities_response(&response)),
            field(name, rule),
            "{name}"
        );
    }
}

#[test]
fn finding_detail_counts_and_uniqueness_are_enforced() {
    let requirement = |id: &str| RequirementFinding {
        requirement_id: id.to_owned(),
        state: RequirementState::Satisfied as i32,
        description: "Requirement".to_owned(),
        version_constraint: String::new(),
    };
    let reason = |code: &str| ReasonDetail {
        reason_code: code.to_owned(),
        explanation: "Reason".to_owned(),
    };
    let constraint = |id: &str| ConstraintDetail {
        constraint_id: id.to_owned(),
        value: String::new(),
        explanation: "Constraint".to_owned(),
    };
    let check = |change: &dyn Fn(&mut AssessCapabilitiesResponse)| {
        let mut response = response();
        change(&mut response);
        rejection(validate_assess_capabilities_response(&response))
    };
    assert_eq!(
        check(&|r| r.findings[1].requirement_findings = (0
            ..=MAX_REQUIREMENT_FINDINGS_PER_OPERATION)
            .map(|i| requirement(&format!("example.req_{i}")))
            .collect()),
        field("response.findings.requirementFindings", FieldRule::Count)
    );
    assert_eq!(
        check(&|r| r.findings[2].reasons = (0..=MAX_REASONS_PER_OPERATION)
            .map(|i| reason(&format!("example.reason_{i}")))
            .collect()),
        field("response.findings.reasons", FieldRule::Count)
    );
    assert_eq!(
        check(
            &|r| r.findings[1].constraints = (0..=MAX_CONSTRAINTS_PER_OPERATION)
                .map(|i| constraint(&format!("example.constraint_{i}")))
                .collect()
        ),
        field("response.findings.constraints", FieldRule::Count)
    );
    assert_eq!(
        check(&|r| r.findings[1].requirement_findings =
            vec![requirement("example.same"), requirement("example.same")]),
        field(
            "response.findings.requirementFindings.requirementId",
            FieldRule::Duplicate
        )
    );
    assert_eq!(
        check(&|r| r.findings[2].reasons = vec![reason("example.same"), reason("example.same")]),
        field("response.findings.reasons.reasonCode", FieldRule::Duplicate)
    );
    assert_eq!(
        check(&|r| r.findings[1].constraints =
            vec![constraint("example.same"), constraint("example.same")]),
        field(
            "response.findings.constraints.constraintId",
            FieldRule::Duplicate
        )
    );
    assert_eq!(
        check(&|r| {
            let first = r.findings[0].clone();
            r.findings[1] = first;
        }),
        field(
            "response.findings.operationIdentifier",
            FieldRule::Duplicate
        )
    );
}

#[test]
fn support_state_must_agree_with_finding_details() {
    let consistent = |change: &dyn Fn(&mut AssessCapabilitiesResponse)| {
        let mut response = response();
        change(&mut response);
        validate_assess_capabilities_response(&response).map_err(|error| *error.violation())
    };
    let unmet =
        |finding: &mut stateforge_protocol::sfp::capability_assessment::v1::CapabilityFinding| {
            finding.requirement_findings[0].state = RequirementState::Unsatisfied as i32;
        };
    // SUPPORTED cannot carry an unmet requirement.
    assert_eq!(
        consistent(&|r| {
            r.findings[0].requirement_findings = r.findings[1].requirement_findings.clone();
            unmet(&mut r.findings[0]);
        }),
        Err(V::InconsistentSupportState)
    );
    // SUPPORTED_WITH_REQUIREMENTS needs something pending...
    assert_eq!(
        consistent(&|r| {
            for requirement in &mut r.findings[1].requirement_findings {
                requirement.state = RequirementState::Satisfied as i32;
            }
            r.findings[1].constraints.clear();
        }),
        Err(V::InconsistentSupportState)
    );
    // ...and a constraint alone is enough.
    assert_eq!(
        consistent(&|r| {
            for requirement in &mut r.findings[1].requirement_findings {
                requirement.state = RequirementState::Satisfied as i32;
            }
        }),
        Ok(())
    );
    // UNSUPPORTED and INDETERMINATE need a reason.
    for index in [2, 3] {
        assert_eq!(
            consistent(&|r| r.findings[index].reasons.clear()),
            Err(V::InconsistentSupportState)
        );
    }
}

#[test]
fn exchange_fences_and_coverage_are_enforced() {
    let fences: [(Change<AssessCapabilitiesResponse>, &str); 5] = [
        (
            |r| r.assessment_request_id = "68d818de-3671-471d-a0ba-044cf60e2c8e".into(),
            "exchange.assessmentRequestId",
        ),
        (
            |r| r.provider_instance_id = "68d818de-3671-471d-a0ba-044cf60e2c8e".into(),
            "exchange.providerInstanceId",
        ),
        (|r| r.endpoint_generation = 5, "exchange.endpointGeneration"),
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
        let mut response = response();
        change(&mut response);
        assert_eq!(
            rejection(validate_assessment_exchange(&request(), &response)),
            (name.to_owned(), V::Mismatch)
        );
    }

    let mut reused = response();
    reused.assessment_id = reused.assessment_request_id.clone();
    assert_eq!(
        rejection(validate_assessment_exchange(&request(), &reused)).1,
        V::AssessmentIdentityReused
    );

    let mut missing = response();
    missing.findings.pop();
    assert_eq!(
        rejection(validate_assessment_exchange(&request(), &missing)).1,
        V::MissingFindings
    );

    let mut fewer = request();
    fewer.operation_identifiers.pop();
    assert_eq!(
        rejection(validate_assessment_exchange(&fewer, &response())).1,
        V::AdditionalFindings
    );

    let mut reordered = response();
    reordered.findings.swap(0, 1);
    assert_eq!(
        rejection(validate_assessment_exchange(&request(), &reordered)).1,
        V::FindingOrder
    );
}

#[test]
fn errors_name_fields_without_echoing_values() {
    let canary = "sensitive-canary-value";
    let mut request = request();
    request.expected_session_id = canary.repeat(20);
    let error = validate_assess_capabilities_request(&request).unwrap_err();
    assert!(!error.to_string().contains(canary));
    assert_eq!(
        error.to_string(),
        "request.expectedSessionId: has an invalid length"
    );
}

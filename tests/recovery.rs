use std::path::Path;

use serde_json::Value;
use stateforge_protocol::sfp::bootstrap::v1::HandshakeResponse;
use stateforge_protocol::sfp::bootstrap::v1::validation::validate_handshake_response;
use stateforge_protocol::sfp::operation_admission::v1::{
    AdmissionDisposition, AdmissionErrorReason, AdmissionMode,
};
use stateforge_protocol::sfp::operation_lifecycle::v1::validation::validate_watch_exchange;
use stateforge_protocol::sfp::operation_lifecycle::v1::{
    LifecycleErrorReason, OperationSnapshot, WatchOperationRequest, WatchOperationResponse,
};
use stateforge_protocol::sfp::recovery::{
    EndpointSessionIdentity, RecoveryError, RecoveryKind, classify_recovery,
};
use stateforge_protocol::sfp::trigger_publication::v1::{
    TriggerAcknowledgementDisposition, TriggerRejectionReason,
};
use uuid::Uuid;

fn fixture(path: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read fixture"))
        .expect("parse fixture")
}

fn scenarios(name: &str) -> Vec<Value> {
    serde_json::from_value(fixture("disconnection_recovery/scenarios.json")[name].clone()).unwrap()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn previous() -> EndpointSessionIdentity {
    EndpointSessionIdentity::new(
        uuid("11111111-1111-4111-8111-111111111111"),
        42,
        uuid("33333333-3333-4333-8333-333333333333"),
        "session-admission-42".to_owned(),
    )
    .unwrap()
}

fn identity(value: &Value) -> Result<EndpointSessionIdentity, RecoveryError> {
    EndpointSessionIdentity::new(
        uuid(value["providerInstanceId"].as_str().unwrap()),
        value["endpointGeneration"].as_u64().unwrap(),
        uuid(value["providerRuntimeId"].as_str().unwrap()),
        value["sessionId"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn identity_transitions_have_one_canonical_classification() {
    for case in scenarios("identityTransitions") {
        let kind = classify_recovery(&previous(), &identity(&case["current"]).unwrap()).unwrap();
        let name = match kind {
            RecoveryKind::SameProcessReconnect => "same_process_reconnect",
            RecoveryKind::EndpointReplaced => "endpoint_replaced",
            RecoveryKind::ProcessRestarted => "process_restarted",
            RecoveryKind::InstallationReplaced => "installation_replaced",
        };
        assert_eq!(case["expectedKind"], name, "{}", case["id"]);
        assert_eq!(
            case["mayReconcilePreviousState"],
            kind.may_reconcile_previous_state()
        );
        assert_eq!(case["requiresResolveOnly"], kind.requires_resolve_only());
    }
}

#[test]
fn stale_or_impossible_identities_are_not_recovery() {
    let expected = [
        ("reused-session", RecoveryError::ReusedSession),
        (
            "generation-moved-backward",
            RecoveryError::GenerationMovedBackward,
        ),
        (
            "runtime-changed-without-generation",
            RecoveryError::RuntimeChangedWithoutGeneration,
        ),
    ];
    for case in scenarios("invalidIdentityTransitions") {
        let error =
            classify_recovery(&previous(), &identity(&case["current"]).unwrap()).unwrap_err();
        let (_, wanted) = expected
            .iter()
            .find(|(id, _)| case["id"] == *id)
            .expect("known case");
        assert_eq!(error, *wanted, "{}", case["id"]);
    }
}

#[test]
fn session_identity_rejects_values_outside_owning_contracts() {
    let instance = uuid("11111111-1111-4111-8111-111111111111");
    let runtime = uuid("33333333-3333-4333-8333-333333333333");
    let session = "session-admission-42".to_owned();
    let version_one = uuid("00000000-0000-1000-8000-000000000000");
    let wrong_variant = uuid("11111111-1111-4111-0111-111111111111");
    assert_eq!(
        EndpointSessionIdentity::new(instance, 42, version_one, session.clone()),
        Err(RecoveryError::InvalidProviderRuntimeId)
    );
    assert_eq!(
        EndpointSessionIdentity::new(wrong_variant, 42, runtime, session.clone()),
        Err(RecoveryError::InvalidProviderInstanceId)
    );
    assert_eq!(
        EndpointSessionIdentity::new(instance, 0, runtime, session),
        Err(RecoveryError::InvalidEndpointGeneration)
    );
    for session in [String::new(), "x".repeat(256)] {
        assert_eq!(
            EndpointSessionIdentity::new(instance, 42, runtime, session),
            Err(RecoveryError::InvalidSessionId)
        );
    }
}

#[test]
fn identity_comes_directly_from_a_validated_handshake() {
    let response: HandshakeResponse =
        serde_json::from_value(fixture("bootstrap/handshake.json")["response"].clone()).unwrap();
    let validated = validate_handshake_response(&response).unwrap();
    let identity = EndpointSessionIdentity::from(&validated);
    let mut reconnected = response.clone();
    reconnected.session_id = "session-B".into();
    let current =
        EndpointSessionIdentity::from(&validate_handshake_response(&reconnected).unwrap());
    assert_eq!(
        classify_recovery(&identity, &current),
        Ok(RecoveryKind::SameProcessReconnect)
    );
}

#[test]
fn watch_recovery_resumes_from_the_last_validated_cursor() {
    let mut request: WatchOperationRequest =
        serde_json::from_value(fixture("operation_lifecycle/watch-request.json")).unwrap();
    let snapshots: std::collections::HashMap<String, OperationSnapshot> =
        serde_json::from_value(fixture("operation_lifecycle/snapshots.json")).unwrap();
    let succeeded = snapshots["succeeded"].clone();
    for case in scenarios("watchRecovery") {
        let id = case["id"].as_str().unwrap();
        if let Some(reason) = case["expectedReason"].as_str() {
            assert!(
                LifecycleErrorReason::from_str_name(reason).is_some(),
                "{id}"
            );
            assert_eq!(case["outcome"], "indeterminate", "{id}");
        }
        let Some(sequence) = case["responseSequence"].as_u64() else {
            continue;
        };
        assert_eq!(sequence, succeeded.sequence, "{id}");
        request.after_sequence = case["afterSequence"].as_u64().unwrap();
        let snapshot = succeeded.clone();
        let mut response: WatchOperationResponse =
            serde_json::from_value(fixture("operation_lifecycle/watch-terminal.json")).unwrap();
        response.snapshot = Some(snapshot);
        response.updates_skipped = case["updatesSkipped"].as_bool().unwrap_or(false);
        let accepted = validate_watch_exchange(&request, &response, None).is_ok();
        assert_eq!(accepted, case["outcome"] == "current", "{id}");
    }
}

#[test]
fn recovery_matrix_never_turns_uncertainty_into_failure_or_retry() {
    for case in scenarios("admissionRecovery") {
        let id = case["id"].as_str().unwrap();
        let boundary = case["generationBoundary"].as_bool().unwrap();
        let mode = AdmissionMode::from_str_name(case["requiredMode"].as_str().unwrap()).unwrap();
        let expected = if boundary {
            AdmissionMode::ResolveOnly
        } else {
            AdmissionMode::AdmitOrResolve
        };
        assert_eq!(mode, expected, "{id}");
        assert_eq!(
            case["mayDispatchAbsentWork"].as_bool().unwrap(),
            !boundary,
            "{id}"
        );
        if case["retainedRecord"].as_bool().unwrap() {
            let disposition = case["expectedDisposition"].as_str().unwrap();
            assert_eq!(
                AdmissionDisposition::from_str_name(disposition),
                Some(AdmissionDisposition::ResolvedExisting),
                "{id}"
            );
            assert_eq!(case["outcome"], "resolved", "{id}");
        } else {
            let reason =
                AdmissionErrorReason::from_str_name(case["expectedReason"].as_str().unwrap());
            assert!(
                matches!(
                    reason,
                    Some(
                        AdmissionErrorReason::OperationRecordUnavailable
                            | AdmissionErrorReason::OperationRecordExpired
                    )
                ),
                "{id}"
            );
            assert_eq!(case["outcome"], "indeterminate", "{id}");
        }
    }
    for kind in [
        RecoveryKind::EndpointReplaced,
        RecoveryKind::ProcessRestarted,
    ] {
        assert!(kind.requires_resolve_only());
    }
    assert!(!RecoveryKind::SameProcessReconnect.requires_resolve_only());

    for case in scenarios("triggerRecovery") {
        let id = case["id"].as_str().unwrap();
        let new_namespace = !case["sameInstallation"].as_bool().unwrap();
        let identical = case["samePublicationId"].as_bool().unwrap()
            && case["sameCanonicalContent"].as_bool().unwrap();
        assert_eq!(
            case["createsLogicalTrigger"].as_bool().unwrap(),
            new_namespace,
            "{id}"
        );
        if new_namespace || identical {
            let expected = if new_namespace {
                TriggerAcknowledgementDisposition::AcceptedNew
            } else {
                TriggerAcknowledgementDisposition::AcceptedDuplicate
            };
            assert_eq!(
                TriggerAcknowledgementDisposition::from_str_name(
                    case["expectedDisposition"].as_str().unwrap()
                ),
                Some(expected),
                "{id}"
            );
        } else {
            assert_eq!(
                TriggerRejectionReason::from_str_name(case["expectedReason"].as_str().unwrap()),
                Some(TriggerRejectionReason::IdempotencyConflict),
                "{id}"
            );
        }
    }
}

#[test]
fn availability_requires_fresh_session_manifest_and_health() {
    assert_eq!(
        fixture("disconnection_recovery/scenarios.json")["availabilityPrerequisites"],
        serde_json::json!([
            "transportCurrent",
            "sessionCurrent",
            "generationCurrent",
            "manifestAccepted",
            "healthWatchCurrent",
            "healthServing"
        ])
    );
}

use std::collections::HashMap;
use std::path::Path;

use pbjson_types::Struct;
use serde_json::{Value, json};
use stateforge_protocol::sfp::declared_schema::DeclaredSchema;
use stateforge_protocol::sfp::field::FieldRule;
use stateforge_protocol::sfp::json_value::JsonValueViolation;
use stateforge_protocol::sfp::operation_lifecycle::v1::contract::MAX_RESULT_CONTAINER_ENTRIES;
use stateforge_protocol::sfp::operation_lifecycle::v1::operation_snapshot::Outcome;
use stateforge_protocol::sfp::operation_lifecycle::v1::validation::{
    LifecycleViolation as V, OperationLifecycleValidationError, validate_cancel_exchange,
    validate_lifecycle_error_detail, validate_operation_snapshot, validate_snapshot_transition,
    validate_terminal_replay, validate_watch_exchange, validate_watch_operation_request,
};
use stateforge_protocol::sfp::operation_lifecycle::v1::{
    CancelOperationRequest, CancelOperationResponse, CancellationDisposition,
    OperationLifecycleErrorDetail, OperationSnapshot, OperationState, OperationSuccess,
    WatchOperationRequest, WatchOperationResponse,
};

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/operation_lifecycle")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read fixture"))
        .expect("parse fixture")
}

fn snapshots() -> HashMap<String, OperationSnapshot> {
    serde_json::from_value(fixture("snapshots.json")).expect("ProtoJSON snapshots")
}

fn snapshot(name: &str) -> OperationSnapshot {
    snapshots().remove(name).expect("named snapshot")
}

fn watch_request() -> WatchOperationRequest {
    serde_json::from_value(fixture("watch-request.json")).unwrap()
}

fn watch_response(snapshot: OperationSnapshot, updates_skipped: bool) -> WatchOperationResponse {
    let mut response: WatchOperationResponse =
        serde_json::from_value(fixture("watch-terminal.json")).unwrap();
    response.snapshot = Some(snapshot);
    response.updates_skipped = updates_skipped;
    response
}

fn cancel_request() -> CancelOperationRequest {
    serde_json::from_value(fixture("cancel-request.json")).unwrap()
}

fn cancel_response(
    snapshot: OperationSnapshot,
    disposition: CancellationDisposition,
) -> CancelOperationResponse {
    let mut response: CancelOperationResponse =
        serde_json::from_value(fixture("cancel-requested.json")).unwrap();
    response.snapshot = Some(snapshot);
    response.disposition = disposition as i32;
    response
}

fn state(snapshot: &OperationSnapshot) -> OperationState {
    OperationState::try_from(snapshot.state).unwrap()
}

fn terminal(snapshot: &OperationSnapshot) -> bool {
    matches!(
        state(snapshot),
        OperationState::Succeeded | OperationState::Failed | OperationState::Cancelled
    )
}

fn rejection(result: Result<(), OperationLifecycleValidationError>) -> (String, V) {
    let error = result.expect_err("should be rejected");
    (error.field().to_owned(), *error.violation())
}

fn canonical(value: &Value) -> Vec<u8> {
    stateforge_protocol::sfp::canonical_json::to_vec(value, None).unwrap()
}

#[test]
fn wire_fixtures_validate_and_round_trip() {
    assert_eq!(validate_watch_operation_request(&watch_request()), Ok(()));
    let terminal: WatchOperationResponse =
        serde_json::from_value(fixture("watch-terminal.json")).unwrap();
    // The terminal fixture is a later response that skips commits after ACCEPTED.
    assert_eq!(
        validate_watch_exchange(&watch_request(), &terminal, Some(1)),
        Ok(())
    );
    assert!(validate_watch_exchange(&watch_request(), &terminal, None).is_err());
    let requested: CancelOperationResponse =
        serde_json::from_value(fixture("cancel-requested.json")).unwrap();
    assert_eq!(
        validate_cancel_exchange(&cancel_request(), &requested),
        Ok(())
    );
    for (name, value) in [
        (
            "watch-request.json",
            serde_json::to_value(watch_request()).unwrap(),
        ),
        (
            "cancel-request.json",
            serde_json::to_value(cancel_request()).unwrap(),
        ),
        (
            "watch-terminal.json",
            serde_json::to_value(&terminal).unwrap(),
        ),
        (
            "cancel-requested.json",
            serde_json::to_value(&requested).unwrap(),
        ),
    ] {
        // Result structs carry doubles, so compare canonical bytes.
        assert_eq!(canonical(&value), canonical(&fixture(name)), "{name}");
    }
}

#[test]
fn every_named_snapshot_is_valid() {
    for (name, snapshot) in snapshots() {
        assert_eq!(validate_operation_snapshot(&snapshot), Ok(()), "{name}");
    }
}

#[test]
fn traces_match_the_committed_transition_table() {
    let snapshots = snapshots();
    let traces: Vec<Value> = serde_json::from_value(fixture("traces.json")).unwrap();
    for trace in traces {
        let names: Vec<&str> = trace["snapshots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        let valid = names.windows(2).all(|pair| {
            validate_snapshot_transition(&snapshots[pair[0]], &snapshots[pair[1]]).is_ok()
        });
        assert_eq!(
            valid,
            trace["valid"].as_bool().unwrap(),
            "{}",
            trace["name"]
        );
    }
}

#[test]
fn transition_table_exhausts_wire_states() {
    let table = fixture("transitions.json");
    let states = [
        "ACCEPTED",
        "RUNNING",
        "CANCELLATION_REQUESTED",
        "SUCCEEDED",
        "FAILED",
        "CANCELLED",
    ];
    assert_eq!(table.as_object().unwrap().len(), states.len());
    for terminal in ["SUCCEEDED", "FAILED", "CANCELLED"] {
        assert_eq!(table[terminal], json!([]));
    }
}

#[test]
fn watch_transcripts_follow_cursor_and_gap_rules() {
    let snapshots = snapshots();
    let cases: Vec<Value> = serde_json::from_value(fixture("watch-cases.json")).unwrap();
    for case in cases {
        let mut request = watch_request();
        request.after_sequence = case["cursor"].as_str().unwrap().parse().unwrap();
        let names = case["snapshots"].as_array().unwrap();
        let skipped = case["skipped"].as_array().unwrap();
        let mut previous = None;
        let mut seen_terminal = false;
        let mut valid = true;
        for (name, skipped) in names.iter().zip(skipped) {
            let snapshot = snapshots[name.as_str().unwrap()].clone();
            let sequence = snapshot.sequence;
            let after_terminal = seen_terminal;
            seen_terminal = terminal(&snapshot);
            let response = watch_response(snapshot, skipped.as_bool().unwrap());
            valid &=
                !after_terminal && validate_watch_exchange(&request, &response, previous).is_ok();
            previous = Some(sequence);
        }
        // Transcript rules owned by the observing runtime.
        valid &= case["status"] != "OK" || seen_terminal;
        assert_eq!(
            case["evidence"],
            if seen_terminal {
                "terminal"
            } else {
                "indeterminate"
            },
            "{}",
            case["name"]
        );
        assert_eq!(valid, case["valid"].as_bool().unwrap(), "{}", case["name"]);
    }
}

#[test]
fn cancellation_decisions_match_the_snapshot_state() {
    let snapshots = snapshots();
    let cases: Vec<Value> = serde_json::from_value(fixture("cancel-cases.json")).unwrap();
    for case in cases {
        let before = &snapshots[case["before"].as_str().unwrap()];
        let after = snapshots[case["after"].as_str().unwrap()].clone();
        let disposition = CancellationDisposition::from_str_name(&format!(
            "CANCELLATION_DISPOSITION_{}",
            case["disposition"].as_str().unwrap()
        ))
        .unwrap();
        if disposition == CancellationDisposition::Requested {
            assert_eq!(
                validate_snapshot_transition(before, &after),
                Ok(()),
                "{}",
                case["name"]
            );
        } else {
            assert_eq!(before, &after, "{}", case["name"]);
        }
        let mut response = cancel_response(after, disposition);
        // Requests are answered on the request's own session envelope.
        let reference: CancelOperationResponse =
            serde_json::from_value(fixture("cancel-requested.json")).unwrap();
        response.session_id = reference.session_id;
        assert_eq!(
            validate_cancel_exchange(&cancel_request(), &response),
            Ok(()),
            "{}",
            case["name"]
        );
    }

    for disposition in [
        CancellationDisposition::Unsupported,
        CancellationDisposition::AlreadyTerminal,
    ] {
        let response = cancel_response(snapshot("requested"), disposition);
        assert_eq!(
            rejection(validate_cancel_exchange(&cancel_request(), &response)).1,
            V::DispositionState
        );
    }
}

#[test]
fn terminal_replay_must_be_identical() {
    let retained = snapshot("succeeded");
    assert_eq!(
        validate_terminal_replay(&retained, &retained.clone()),
        Ok(())
    );
    let mut changed = retained.clone();
    if let Some(Outcome::Success(success)) = &mut changed.outcome {
        let mut result = serde_json::to_value(success.result.take().unwrap()).unwrap();
        result["reclaimedBytes"] = json!(8192);
        success.result = Some(serde_json::from_value(result).unwrap());
    }
    assert_eq!(
        rejection(validate_terminal_replay(&retained, &changed)).1,
        V::TerminalReplay
    );
    let running = snapshot("running");
    assert_eq!(
        rejection(validate_terminal_replay(&running, &running)).1,
        V::TerminalReplay
    );
}

#[test]
fn snapshot_rules_are_enforced() {
    type Change = fn(&mut OperationSnapshot);
    let cases: [(&str, Change, (&str, V)); 9] = [
        (
            "running",
            |s| s.state = OperationState::Unspecified as i32,
            ("snapshot.state", V::Field(FieldRule::Unsupported)),
        ),
        (
            "running",
            |s| s.sequence = 0,
            ("snapshot.sequence", V::Field(FieldRule::Range)),
        ),
        (
            "running",
            |s| {
                s.outcome = Some(Outcome::Success(OperationSuccess {
                    result: Some(Struct::default()),
                }))
            },
            ("snapshot.outcome", V::OutcomeState),
        ),
        (
            "succeeded",
            |s| s.outcome = None,
            ("snapshot.outcome", V::OutcomeState),
        ),
        (
            "accepted",
            |s| s.progress = snapshot("progress-25").progress,
            ("snapshot.sequence", V::SequenceState),
        ),
        (
            "accepted",
            |s| s.updated_at.as_mut().unwrap().seconds += 1,
            ("snapshot.updatedAt", V::AcceptedTime),
        ),
        (
            "running",
            |s| s.sequence = 1,
            ("snapshot.sequence", V::SequenceState),
        ),
        (
            "progress-25",
            |s| s.progress.as_mut().unwrap().percentage = Some(100.5),
            ("snapshot.progress.percentage", V::Field(FieldRule::Range)),
        ),
        (
            "progress-25",
            |s| s.progress.as_mut().unwrap().sequence = s.sequence + 1,
            ("snapshot.progress", V::Progress),
        ),
    ];
    for (name, change, (field, violation)) in cases {
        let mut snapshot = snapshot(name);
        change(&mut snapshot);
        assert_eq!(
            rejection(validate_operation_snapshot(&snapshot)),
            (field.to_owned(), violation),
            "{name} {field}"
        );
    }

    let mut silent = snapshot("progress-25");
    let progress = silent.progress.as_mut().unwrap();
    progress.percentage = None;
    progress.message.clear();
    assert_eq!(
        rejection(validate_operation_snapshot(&silent)).0,
        "snapshot.progress.message"
    );

    let mut invalid_record = snapshot("running");
    invalid_record
        .admission_record
        .as_mut()
        .unwrap()
        .operation_id = "not-a-uuid".into();
    assert_eq!(
        rejection(validate_operation_snapshot(&invalid_record)).1,
        V::AdmissionRecord
    );
}

#[test]
fn transitions_reject_identity_changes_gaps_and_stale_progress() {
    let before = snapshot("progress-100");
    let after = snapshot("succeeded");
    assert_eq!(validate_snapshot_transition(&before, &after), Ok(()));

    let mut pinned = after.clone();
    pinned.manifest_revision = format!("sha256:{}", "b".repeat(64));
    assert_eq!(
        rejection(validate_snapshot_transition(&before, &pinned)).1,
        V::ImmutableChanged
    );

    assert_eq!(
        rejection(validate_snapshot_transition(&snapshot("running"), &after)).1,
        V::SequenceGap
    );
    assert_eq!(
        rejection(validate_snapshot_transition(&after, &after)).1,
        V::SequenceGap
    );
    let mut repeated = snapshot("progress-25");
    repeated.sequence += 1;
    assert_eq!(
        rejection(validate_snapshot_transition(
            &snapshot("progress-25"),
            &repeated
        ))
        .1,
        V::Progress
    );
}

#[test]
fn success_results_are_bounded_and_checked_against_the_result_schema() {
    let schema: Struct = serde_json::from_value(fixture("result-schema.json")).unwrap();
    let declared = DeclaredSchema::compile(&schema).expect("result schema compiles");
    let Some(Outcome::Success(success)) = snapshot("succeeded").outcome else {
        panic!("succeeded snapshot carries a success");
    };
    assert_eq!(declared.validate(success.result.as_ref().unwrap()), Ok(()));
    assert!(declared.validate(&Struct::default()).is_err());

    let mut wide = snapshot("succeeded");
    let entries: serde_json::Map<String, Value> = (0..=MAX_RESULT_CONTAINER_ENTRIES)
        .map(|i| (format!("k{i}"), json!(i)))
        .collect();
    wide.outcome = Some(Outcome::Success(OperationSuccess {
        result: Some(serde_json::from_value(Value::Object(entries)).unwrap()),
    }));
    assert_eq!(
        rejection(validate_operation_snapshot(&wide)),
        (
            "snapshot.success.result".to_owned(),
            V::Result(JsonValueViolation::Entries)
        )
    );
}

#[test]
fn every_error_case_is_a_valid_transport_detail() {
    let cases: Vec<Value> = serde_json::from_value(fixture("error-cases.json")).unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let detail: OperationLifecycleErrorDetail =
            serde_json::from_value(case["detail"].clone()).unwrap();
        assert_eq!(
            validate_lifecycle_error_detail(&detail),
            Ok(()),
            "{}",
            case["name"]
        );
        assert_eq!(case["dispatches"], 0);
    }
}

#[test]
fn watch_fences_detect_another_session_or_operation() {
    type Change = fn(&mut WatchOperationResponse);
    let cases: [(Change, &str); 4] = [
        (
            |r| r.session_id = "another-active-session".into(),
            "exchange.sessionId",
        ),
        (
            |r| r.provider_instance_id = "33333333-3333-4333-8333-333333333333".into(),
            "exchange.providerInstanceId",
        ),
        (
            |r| r.endpoint_generation += 1,
            "exchange.endpointGeneration",
        ),
        (
            |r| {
                r.snapshot
                    .as_mut()
                    .unwrap()
                    .admission_record
                    .as_mut()
                    .unwrap()
                    .request_fingerprint = format!("sha256:{}", "b".repeat(64))
            },
            "exchange.requestFingerprint",
        ),
    ];
    for (change, field) in cases {
        let mut response: WatchOperationResponse =
            serde_json::from_value(fixture("watch-terminal.json")).unwrap();
        change(&mut response);
        assert_eq!(
            rejection(validate_watch_exchange(
                &watch_request(),
                &response,
                Some(1)
            )),
            (field.to_owned(), V::Mismatch)
        );
    }
}

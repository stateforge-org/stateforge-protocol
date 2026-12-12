//! Semantic validation for Operation Lifecycle v1 messages.

use std::fmt;

use prost::Message;

use super::contract::{
    MAX_ERROR_DETAIL_BYTES, MAX_EXPLANATION_CODE_POINTS, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES,
    MAX_RESULT_CONTAINER_ENTRIES, MAX_RESULT_JSON_DEPTH, MAX_RESULT_PROPERTY_NAME_CODE_POINTS,
    MAX_RESULT_STRING_CODE_POINTS, MAX_SNAPSHOT_BYTES,
};
use super::operation_snapshot::Outcome;
use super::{
    CancelOperationRequest, CancelOperationResponse, CancellationDisposition, CleanupState,
    LifecycleErrorReason, OperationEffects, OperationLifecycleErrorDetail, OperationSnapshot,
    OperationState, SideEffectState, WatchOperationRequest, WatchOperationResponse,
};
use crate::sfp::field::{self, FieldError, FieldRule};
use crate::sfp::json_value::{JsonValueLimits, JsonValueViolation, check_struct};
use crate::sfp::operation_admission::v1::OperationSessionBinding;
use crate::sfp::operation_admission::v1::validation::validate_admission_record;
use crate::sfp::primitives::{is_dotted_identifier, is_sha256_digest, is_versioned_identifier};

const RESULT_LIMITS: JsonValueLimits = JsonValueLimits {
    max_depth: MAX_RESULT_JSON_DEPTH,
    max_entries: MAX_RESULT_CONTAINER_ENTRIES,
    max_property_name_code_points: MAX_RESULT_PROPERTY_NAME_CODE_POINTS,
    max_string_code_points: MAX_RESULT_STRING_CODE_POINTS,
};
const FIRST_NON_ACCEPTED_SEQUENCE: u64 = 2;
const FIRST_PROGRESS_SEQUENCE: u64 = 3;

/// Lifecycle data violates the v1 contract. Results are never echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationLifecycleValidationError {
    field: &'static str,
    violation: LifecycleViolation,
}

impl OperationLifecycleValidationError {
    fn new(field: &'static str, violation: LifecycleViolation) -> Self {
        Self { field, violation }
    }

    /// The rejected field, such as `snapshot.sequence`.
    pub fn field(&self) -> &str {
        self.field
    }

    pub fn violation(&self) -> &LifecycleViolation {
        &self.violation
    }
}

impl From<FieldError> for OperationLifecycleValidationError {
    fn from(error: FieldError) -> Self {
        Self::new(error.field, LifecycleViolation::Field(error.rule))
    }
}

impl fmt::Display for OperationLifecycleValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.violation)
    }
}

impl std::error::Error for OperationLifecycleValidationError {}

/// The rule a lifecycle message, transition, or exchange violated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleViolation {
    Field(FieldRule),
    Result(JsonValueViolation),
    SerializedMessageLimit,
    /// The embedded admission record is invalid.
    AdmissionRecord,
    /// The outcome does not match the state: success, failure, or
    /// cancellation exactly for its terminal state, nothing otherwise.
    OutcomeState,
    /// The sequence is impossible for the state.
    SequenceState,
    /// The ACCEPTED time differs from the admission time.
    AcceptedTime,
    /// Progress lies outside the retained history or contradicts the snapshot.
    Progress,
    /// The cancellation disposition contradicts the snapshot state.
    DispositionState,
    /// A response value differs from the request it answers.
    Mismatch,
    /// The Watch cursor or `updates_skipped` is inconsistent.
    Cursor,
    /// An immutable snapshot field changed.
    ImmutableChanged,
    /// The adjacent sequence did not increase by exactly one.
    SequenceGap,
    /// The state change is not allowed.
    Transition,
    /// A terminal snapshot changed or is not terminal.
    TerminalReplay,
}

impl fmt::Display for LifecycleViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Field(rule) => return rule.fmt(formatter),
            Self::Result(violation) => return violation.fmt(formatter),
            Self::SerializedMessageLimit => "serialized message exceeds the protocol limit",
            Self::AdmissionRecord => "admission record is invalid",
            Self::OutcomeState => "outcome does not match the state",
            Self::SequenceState => "sequence is impossible for the state",
            Self::AcceptedTime => "ACCEPTED time must equal the admission time",
            Self::Progress => "progress contradicts the retained history",
            Self::DispositionState => "disposition contradicts the snapshot state",
            Self::Mismatch => "does not match the request",
            Self::Cursor => "cursor or updates_skipped is inconsistent",
            Self::ImmutableChanged => "immutable field changed",
            Self::SequenceGap => "adjacent sequence must increase by one",
            Self::Transition => "state change is not allowed",
            Self::TerminalReplay => "terminal snapshot changed or is not terminal",
        };
        formatter.write_str(message)
    }
}

type Result<T = ()> = std::result::Result<T, OperationLifecycleValidationError>;

fn fail(field: &'static str, violation: LifecycleViolation) -> Result {
    Err(OperationLifecycleValidationError::new(field, violation))
}

fn bounded_size(message: &impl Message, maximum: usize, field: &'static str) -> Result {
    if message.encoded_len() > maximum {
        return fail(field, LifecycleViolation::SerializedMessageLimit);
    }
    Ok(())
}

fn state(snapshot: &OperationSnapshot) -> Option<OperationState> {
    OperationState::try_from(snapshot.state).ok()
}

fn is_terminal(state: Option<OperationState>) -> bool {
    matches!(
        state,
        Some(OperationState::Succeeded | OperationState::Failed | OperationState::Cancelled)
    )
}

/// Validate one request to observe an admitted operation.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] naming the rejected field.
pub fn validate_watch_operation_request(request: &WatchOperationRequest) -> Result {
    bounded_size(request, MAX_REQUEST_BYTES, "request")?;
    session_binding(request.session_binding.as_ref())?;
    field::uuid("request.operationId", &request.operation_id)?;
    field::format(
        "request.expectedRequestFingerprint",
        is_sha256_digest(&request.expected_request_fingerprint),
    )?;
    Ok(())
}

/// Validate one idempotent cooperative cancellation request.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] naming the rejected field.
pub fn validate_cancel_operation_request(request: &CancelOperationRequest) -> Result {
    bounded_size(request, MAX_REQUEST_BYTES, "request")?;
    session_binding(request.session_binding.as_ref())?;
    field::uuid("request.operationId", &request.operation_id)?;
    field::format(
        "request.expectedRequestFingerprint",
        is_sha256_digest(&request.expected_request_fingerprint),
    )?;
    Ok(())
}

/// Validate one complete current-state Watch response.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] naming the rejected field.
pub fn validate_watch_operation_response(response: &WatchOperationResponse) -> Result {
    bounded_size(response, MAX_RESPONSE_BYTES, "response")?;
    response_envelope(
        &response.provider_instance_id,
        response.endpoint_generation,
        &response.session_id,
    )?;
    validate_operation_snapshot(field::present(
        "response.snapshot",
        response.snapshot.as_ref(),
    )?)
}

/// Validate one atomic cancellation decision and its current snapshot.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] naming the rejected field.
pub fn validate_cancel_operation_response(response: &CancelOperationResponse) -> Result {
    bounded_size(response, MAX_RESPONSE_BYTES, "response")?;
    response_envelope(
        &response.provider_instance_id,
        response.endpoint_generation,
        &response.session_id,
    )?;
    field::known(
        "response.disposition",
        response.disposition,
        CancellationDisposition::Unspecified,
    )?;
    let snapshot = field::present("response.snapshot", response.snapshot.as_ref())?;
    validate_operation_snapshot(snapshot)?;
    let state = state(snapshot);
    let consistent = match CancellationDisposition::try_from(response.disposition) {
        Ok(CancellationDisposition::Requested | CancellationDisposition::AlreadyRequested) => {
            state == Some(OperationState::CancellationRequested)
        }
        Ok(CancellationDisposition::Unsupported) => {
            matches!(
                state,
                Some(OperationState::Accepted | OperationState::Running)
            )
        }
        Ok(CancellationDisposition::AlreadyTerminal) => is_terminal(state),
        _ => false,
    };
    if !consistent {
        return fail("response.disposition", LifecycleViolation::DispositionState);
    }
    Ok(())
}

/// Validate one structured lifecycle transport failure.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] naming the rejected field.
pub fn validate_lifecycle_error_detail(detail: &OperationLifecycleErrorDetail) -> Result {
    bounded_size(detail, MAX_ERROR_DETAIL_BYTES, "error")?;
    if !detail.operation_id.is_empty() {
        field::uuid("error.operationId", &detail.operation_id)?;
    }
    field::known(
        "error.reason",
        detail.reason,
        LifecycleErrorReason::Unspecified,
    )?;
    field::length(
        "error.explanation",
        &detail.explanation,
        1,
        MAX_EXPLANATION_CODE_POINTS,
    )?;
    Ok(())
}

/// Validate one self-contained immutable operation snapshot.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] naming the rejected field.
pub fn validate_operation_snapshot(snapshot: &OperationSnapshot) -> Result {
    bounded_size(snapshot, MAX_SNAPSHOT_BYTES, "snapshot")?;
    let record = field::present(
        "snapshot.admissionRecord",
        snapshot.admission_record.as_ref(),
    )?;
    if validate_admission_record(record).is_err() {
        return fail(
            "snapshot.admissionRecord",
            LifecycleViolation::AdmissionRecord,
        );
    }
    field::format(
        "snapshot.operationIdentifier",
        is_versioned_identifier(&snapshot.operation_identifier),
    )?;
    field::format(
        "snapshot.manifestRevision",
        is_sha256_digest(&snapshot.manifest_revision),
    )?;
    field::require(
        "snapshot.sequence",
        snapshot.sequence != 0,
        FieldRule::Range,
    )?;
    field::known(
        "snapshot.state",
        snapshot.state,
        OperationState::Unspecified,
    )?;
    field::timestamp("snapshot.updatedAt", snapshot.updated_at.as_ref())?;
    let state = state(snapshot);

    let outcome_matches = matches!(
        (&snapshot.outcome, state),
        (
            None,
            Some(
                OperationState::Accepted
                    | OperationState::Running
                    | OperationState::CancellationRequested
            )
        ) | (Some(Outcome::Success(_)), Some(OperationState::Succeeded))
            | (Some(Outcome::Failure(_)), Some(OperationState::Failed))
            | (
                Some(Outcome::Cancellation(_)),
                Some(OperationState::Cancelled)
            )
    );
    if !outcome_matches {
        return fail("snapshot.outcome", LifecycleViolation::OutcomeState);
    }
    match &snapshot.outcome {
        Some(Outcome::Success(success)) => {
            let result = field::present("snapshot.success.result", success.result.as_ref())?;
            check_struct(result, &RESULT_LIMITS).map_err(|violation| {
                OperationLifecycleValidationError::new(
                    "snapshot.success.result",
                    LifecycleViolation::Result(violation),
                )
            })?;
        }
        Some(Outcome::Failure(failure)) => {
            field::format("snapshot.failure.code", is_dotted_identifier(&failure.code))?;
            field::length(
                "snapshot.failure.explanation",
                &failure.explanation,
                1,
                MAX_EXPLANATION_CODE_POINTS,
            )?;
            effects(failure.effects.as_ref(), "snapshot.failure.effects")?;
        }
        Some(Outcome::Cancellation(cancellation)) => {
            effects(
                cancellation.effects.as_ref(),
                "snapshot.cancellation.effects",
            )?;
        }
        None => {}
    }

    if state == Some(OperationState::Accepted) {
        if snapshot.sequence != 1 || snapshot.progress.is_some() {
            return fail("snapshot.sequence", LifecycleViolation::SequenceState);
        }
        if snapshot.updated_at != record.admitted_at {
            return fail("snapshot.updatedAt", LifecycleViolation::AcceptedTime);
        }
    } else if snapshot.sequence < FIRST_NON_ACCEPTED_SEQUENCE {
        return fail("snapshot.sequence", LifecycleViolation::SequenceState);
    }
    if matches!(
        state,
        Some(OperationState::Succeeded | OperationState::Cancelled)
    ) && snapshot.sequence < FIRST_PROGRESS_SEQUENCE
    {
        return fail("snapshot.sequence", LifecycleViolation::SequenceState);
    }

    if let Some(progress) = &snapshot.progress {
        field::require(
            "snapshot.progress.sequence",
            progress.sequence != 0,
            FieldRule::Range,
        )?;
        field::timestamp("snapshot.progress.updatedAt", progress.updated_at.as_ref())?;
        field::length(
            "snapshot.progress.message",
            &progress.message,
            0,
            MAX_EXPLANATION_CODE_POINTS,
        )?;
        match progress.percentage {
            Some(percentage) => field::require(
                "snapshot.progress.percentage",
                (0.0..=100.0).contains(&percentage),
                FieldRule::Range,
            )?,
            None => field::length(
                "snapshot.progress.message",
                &progress.message,
                1,
                MAX_EXPLANATION_CODE_POINTS,
            )?,
        }
        let within_history =
            (FIRST_PROGRESS_SEQUENCE..=snapshot.sequence).contains(&progress.sequence);
        let current_time_matches =
            progress.sequence != snapshot.sequence || progress.updated_at == snapshot.updated_at;
        let precedes_terminal = !is_terminal(state) || progress.sequence < snapshot.sequence;
        if !(within_history && current_time_matches && precedes_terminal) {
            return fail("snapshot.progress", LifecycleViolation::Progress);
        }
    }
    Ok(())
}

/// Validate an initial replay, or a later response when `previous_sequence`
/// is the last sequence the observer received on this Watch.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] for the first violation.
pub fn validate_watch_exchange(
    request: &WatchOperationRequest,
    response: &WatchOperationResponse,
    previous_sequence: Option<u64>,
) -> Result {
    validate_watch_operation_request(request)?;
    validate_watch_operation_response(response)?;
    let snapshot = field::present("response.snapshot", response.snapshot.as_ref())?;
    correlate(
        request.session_binding.as_ref(),
        &request.operation_id,
        &request.expected_request_fingerprint,
        (
            &response.provider_instance_id,
            response.endpoint_generation,
            &response.session_id,
        ),
        snapshot,
    )?;
    let sequence = snapshot.sequence;
    let cursor = match previous_sequence {
        None if sequence >= request.after_sequence => request.after_sequence,
        Some(previous) if previous > 0 && sequence > previous => previous,
        _ => return fail("exchange.sequence", LifecycleViolation::Cursor),
    };
    let expected_skipped = cursor > 0 && sequence > cursor.saturating_add(1);
    if response.updates_skipped != expected_skipped {
        return fail("exchange.updatesSkipped", LifecycleViolation::Cursor);
    }
    Ok(())
}

/// Validate a cancellation response against its active request.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] for the first violation.
pub fn validate_cancel_exchange(
    request: &CancelOperationRequest,
    response: &CancelOperationResponse,
) -> Result {
    validate_cancel_operation_request(request)?;
    validate_cancel_operation_response(response)?;
    correlate(
        request.session_binding.as_ref(),
        &request.operation_id,
        &request.expected_request_fingerprint,
        (
            &response.provider_instance_id,
            response.endpoint_generation,
            &response.session_id,
        ),
        field::present("response.snapshot", response.snapshot.as_ref())?,
    )
}

/// Validate one adjacent committed transition, which may not coalesce commits.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] for the first violation.
pub fn validate_snapshot_transition(
    before: &OperationSnapshot,
    after: &OperationSnapshot,
) -> Result {
    validate_operation_snapshot(before)?;
    validate_operation_snapshot(after)?;
    if before.admission_record != after.admission_record
        || before.operation_identifier != after.operation_identifier
        || before.manifest_revision != after.manifest_revision
    {
        return fail("transition", LifecycleViolation::ImmutableChanged);
    }
    if before.sequence.checked_add(1) != Some(after.sequence) {
        return fail("transition.sequence", LifecycleViolation::SequenceGap);
    }
    let (from, to) = (state(before), state(after));
    use OperationState as S;
    let allowed = match from {
        Some(S::Accepted) => matches!(to, Some(S::Running | S::CancellationRequested | S::Failed)),
        Some(S::Running) => matches!(
            to,
            Some(S::Running | S::CancellationRequested | S::Succeeded | S::Failed)
        ),
        Some(S::CancellationRequested) => matches!(
            to,
            Some(S::CancellationRequested | S::Succeeded | S::Failed | S::Cancelled)
        ),
        _ => false,
    };
    if !allowed {
        return fail("transition.state", LifecycleViolation::Transition);
    }
    let progress_valid = if from == to {
        after.progress.as_ref().is_some_and(|progress| {
            Some(progress) != before.progress.as_ref() && progress.sequence == after.sequence
        })
    } else {
        after.progress == before.progress
    };
    if !progress_valid {
        return fail("transition.progress", LifecycleViolation::Progress);
    }
    Ok(())
}

/// Require a replayed terminal snapshot to equal the retained one exactly.
///
/// # Errors
///
/// Returns an [`OperationLifecycleValidationError`] for the first violation.
pub fn validate_terminal_replay(
    retained: &OperationSnapshot,
    replayed: &OperationSnapshot,
) -> Result {
    validate_operation_snapshot(retained)?;
    validate_operation_snapshot(replayed)?;
    if !is_terminal(state(retained)) || replayed != retained {
        return fail("replay", LifecycleViolation::TerminalReplay);
    }
    Ok(())
}

fn session_binding(binding: Option<&OperationSessionBinding>) -> Result {
    let binding = field::present("request.sessionBinding", binding)?;
    field::uuid(
        "request.sessionBinding.expectedProviderInstanceId",
        &binding.expected_provider_instance_id,
    )?;
    field::require(
        "request.sessionBinding.expectedEndpointGeneration",
        binding.expected_endpoint_generation != 0,
        FieldRule::Range,
    )?;
    field::session(
        "request.sessionBinding.expectedSessionId",
        &binding.expected_session_id,
    )?;
    Ok(())
}

fn response_envelope(
    provider_instance_id: &str,
    endpoint_generation: u64,
    session_id: &str,
) -> Result {
    field::uuid("response.providerInstanceId", provider_instance_id)?;
    field::require(
        "response.endpointGeneration",
        endpoint_generation != 0,
        FieldRule::Range,
    )?;
    field::session("response.sessionId", session_id)?;
    Ok(())
}

fn effects(effects: Option<&OperationEffects>, name: &'static str) -> Result {
    let effects = field::present(name, effects)?;
    field::known(name, effects.side_effects, SideEffectState::Unspecified)?;
    field::known(name, effects.cleanup, CleanupState::Unspecified)?;
    field::length(name, &effects.explanation, 1, MAX_EXPLANATION_CODE_POINTS)?;
    Ok(())
}

fn correlate(
    binding: Option<&OperationSessionBinding>,
    operation_id: &str,
    expected_fingerprint: &str,
    (provider_instance_id, endpoint_generation, session_id): (&str, u64, &str),
    snapshot: &OperationSnapshot,
) -> Result {
    let binding = field::present("request.sessionBinding", binding)?;
    let record = field::present(
        "snapshot.admissionRecord",
        snapshot.admission_record.as_ref(),
    )?;
    let fences = [
        (
            binding.expected_provider_instance_id == provider_instance_id,
            "exchange.providerInstanceId",
        ),
        (
            binding.expected_endpoint_generation == endpoint_generation,
            "exchange.endpointGeneration",
        ),
        (
            binding.expected_session_id == session_id,
            "exchange.sessionId",
        ),
        (operation_id == record.operation_id, "exchange.operationId"),
        (
            expected_fingerprint == record.request_fingerprint,
            "exchange.requestFingerprint",
        ),
    ];
    for (matches, name) in fences {
        if !matches {
            return fail(name, LifecycleViolation::Mismatch);
        }
    }
    Ok(())
}

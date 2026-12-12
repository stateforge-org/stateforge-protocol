//! Semantic validation for Operation Admission v1 messages.

use std::fmt;

use prost::Message;
use tonic::Code;

use super::contract::{
    MAX_ERROR_DETAIL_BYTES, MAX_EXECUTION_CONTEXT_JSON_DEPTH, MAX_JSON_CONTAINER_ENTRIES,
    MAX_PAYLOAD_JSON_DEPTH, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, admission_error_contract,
};
use super::{
    AdmissionDisposition, AdmissionErrorReason, AdmissionMode, OperationAdmissionErrorDetail,
    OperationAdmissionRecord, OperationInvocation, StartOperationRequest, StartOperationResponse,
};
use crate::sfp::canonical_json::{self, CanonicalJsonError};
use crate::sfp::field::{self, FieldError, FieldRule};
use crate::sfp::fingerprint::sha256_fingerprint;
use crate::sfp::json_value::{JsonValueLimits, JsonValueViolation, check_struct};
use crate::sfp::primitives::{is_sha256_digest, is_versioned_identifier};
use crate::sfp::timestamp::Timestamp;

const PAYLOAD_LIMITS: JsonValueLimits = JsonValueLimits {
    max_depth: MAX_PAYLOAD_JSON_DEPTH,
    max_entries: MAX_JSON_CONTAINER_ENTRIES,
    max_property_name_code_points: 128,
    max_string_code_points: 65_536,
};
const EXECUTION_CONTEXT_LIMITS: JsonValueLimits = JsonValueLimits {
    max_depth: MAX_EXECUTION_CONTEXT_JSON_DEPTH,
    ..PAYLOAD_LIMITS
};

/// Admission data violates the v1 contract. Payloads are never echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationAdmissionValidationError {
    field: &'static str,
    violation: AdmissionViolation,
}

impl OperationAdmissionValidationError {
    fn new(field: &'static str, violation: AdmissionViolation) -> Self {
        Self { field, violation }
    }

    /// The rejected field, such as `request.invocation.payload`.
    pub fn field(&self) -> &str {
        self.field
    }

    pub fn violation(&self) -> &AdmissionViolation {
        &self.violation
    }
}

impl From<FieldError> for OperationAdmissionValidationError {
    fn from(error: FieldError) -> Self {
        Self::new(error.field, AdmissionViolation::Field(error.rule))
    }
}

impl fmt::Display for OperationAdmissionValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.violation)
    }
}

impl std::error::Error for OperationAdmissionValidationError {}

/// The rule an admission message or exchange violated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionViolation {
    Field(FieldRule),
    Json(JsonValueViolation),
    SerializedMessageLimit,
    NonInteroperableJson,
    /// The record expires no later than it was admitted.
    ExpiryNotAfterAdmission,
    /// The record claims a newer endpoint generation than the response.
    FutureAdmissionGeneration,
    /// A new admission was not recorded at the current endpoint generation.
    NewAdmissionNotCurrent,
    /// `retry_after` is set on a rejection that is not retryable.
    RetryAfterWithoutRetry,
    /// The gRPC status or retryability differs from the reason's contract.
    RejectionContract,
    /// A resolve-only request was answered with new work.
    ResolveOnlyAdmittedNew,
    /// A response value differs from the request it answers.
    Mismatch,
}

impl fmt::Display for AdmissionViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(rule) => rule.fmt(formatter),
            Self::Json(violation) => violation.fmt(formatter),
            Self::SerializedMessageLimit => {
                formatter.write_str("serialized message exceeds the protocol limit")
            }
            Self::NonInteroperableJson => formatter.write_str("is not interoperable JSON"),
            Self::ExpiryNotAfterAdmission => {
                formatter.write_str("expiry must be later than admission")
            }
            Self::FutureAdmissionGeneration => {
                formatter.write_str("admission generation is newer than the endpoint")
            }
            Self::NewAdmissionNotCurrent => {
                formatter.write_str("new admission must use the current generation")
            }
            Self::RetryAfterWithoutRetry => {
                formatter.write_str("retry_after requires a retryable rejection")
            }
            Self::RejectionContract => {
                formatter.write_str("gRPC status or retryability does not match the reason")
            }
            Self::ResolveOnlyAdmittedNew => {
                formatter.write_str("resolve-only request cannot admit new work")
            }
            Self::Mismatch => formatter.write_str("does not match the request"),
        }
    }
}

type Result<T = ()> = std::result::Result<T, OperationAdmissionValidationError>;

fn fail(field: &'static str, violation: AdmissionViolation) -> Result {
    Err(OperationAdmissionValidationError::new(field, violation))
}

fn bounded_size(message: &impl Message, maximum: usize, field: &'static str) -> Result {
    if message.encoded_len() > maximum {
        return fail(field, AdmissionViolation::SerializedMessageLimit);
    }
    Ok(())
}

/// Validate every context-independent admission request obligation.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] naming the rejected field.
pub fn validate_start_operation_request(request: &StartOperationRequest) -> Result {
    bounded_size(request, MAX_REQUEST_BYTES, "request")?;
    let binding = field::present("request.sessionBinding", request.session_binding.as_ref())?;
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
    field::known(
        "request.admissionMode",
        request.admission_mode,
        AdmissionMode::Unspecified,
    )?;
    let invocation = field::present("request.invocation", request.invocation.as_ref())?;
    canonical_invocation(invocation).map(drop)
}

/// Validate every context-independent admission response obligation.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] naming the rejected field.
pub fn validate_start_operation_response(response: &StartOperationResponse) -> Result {
    bounded_size(response, MAX_RESPONSE_BYTES, "response")?;
    field::uuid(
        "response.providerInstanceId",
        &response.provider_instance_id,
    )?;
    field::require(
        "response.endpointGeneration",
        response.endpoint_generation != 0,
        FieldRule::Range,
    )?;
    field::session("response.sessionId", &response.session_id)?;
    field::format(
        "response.manifestRevision",
        is_sha256_digest(&response.manifest_revision),
    )?;
    field::known(
        "response.disposition",
        response.disposition,
        AdmissionDisposition::Unspecified,
    )?;
    let record = field::present("response.record", response.record.as_ref())?;
    validate_admission_record(record)?;
    if record.admitted_endpoint_generation > response.endpoint_generation {
        return fail(
            "response.record.admittedEndpointGeneration",
            AdmissionViolation::FutureAdmissionGeneration,
        );
    }
    if response.disposition == AdmissionDisposition::AcceptedNew as i32
        && record.admitted_endpoint_generation != response.endpoint_generation
    {
        return fail(
            "response.record.admittedEndpointGeneration",
            AdmissionViolation::NewAdmissionNotCurrent,
        );
    }
    Ok(())
}

/// Validate one immutable retained admission record.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] naming the rejected field.
pub fn validate_admission_record(record: &OperationAdmissionRecord) -> Result {
    field::uuid("record.operationId", &record.operation_id)?;
    field::format(
        "record.requestFingerprint",
        is_sha256_digest(&record.request_fingerprint),
    )?;
    field::timestamp("record.admittedAt", record.admitted_at.as_ref())?;
    field::timestamp("record.recordExpiresAt", record.record_expires_at.as_ref())?;
    field::require(
        "record.admittedEndpointGeneration",
        record.admitted_endpoint_generation != 0,
        FieldRule::Range,
    )?;
    let instant =
        |timestamp: Option<&Timestamp>| timestamp.map(|value| (value.seconds, value.nanos));
    if instant(record.record_expires_at.as_ref()) <= instant(record.admitted_at.as_ref()) {
        return fail(
            "record.recordExpiresAt",
            AdmissionViolation::ExpiryNotAfterAdmission,
        );
    }
    Ok(())
}

/// Validate one structured non-OK admission detail.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] naming the rejected field.
pub fn validate_admission_error_detail(detail: &OperationAdmissionErrorDetail) -> Result {
    bounded_size(detail, MAX_ERROR_DETAIL_BYTES, "error")?;
    if !detail.operation_id.is_empty() {
        field::uuid("error.operationId", &detail.operation_id)?;
    }
    field::known(
        "error.reason",
        detail.reason,
        AdmissionErrorReason::Unspecified,
    )?;
    field::length("error.explanation", &detail.explanation, 1, 1024)?;
    if let Some(retry_after) = &detail.retry_after {
        if !detail.retryable {
            return fail(
                "error.retryAfter",
                AdmissionViolation::RetryAfterWithoutRetry,
            );
        }
        field::non_negative_duration("error.retryAfter", retry_after)?;
    }
    Ok(())
}

/// Validate a structured rejection together with the gRPC status it travels with.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] for the first violation.
pub fn validate_admission_rejection(
    detail: &OperationAdmissionErrorDetail,
    grpc_status: Code,
) -> Result {
    validate_admission_error_detail(detail)?;
    let contract = AdmissionErrorReason::try_from(detail.reason)
        .ok()
        .and_then(admission_error_contract);
    match contract {
        Some(contract)
            if contract.grpc_status == grpc_status && contract.retryable == detail.retryable =>
        {
            Ok(())
        }
        _ => fail("error.reason", AdmissionViolation::RejectionContract),
    }
}

/// Validate a successful response against the immutable request it answers.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] for the first violation.
pub fn validate_admission_exchange(
    request: &StartOperationRequest,
    response: &StartOperationResponse,
) -> Result {
    validate_start_operation_request(request)?;
    validate_start_operation_response(response)?;
    if request.admission_mode == AdmissionMode::ResolveOnly as i32
        && response.disposition != AdmissionDisposition::ResolvedExisting as i32
    {
        return fail(
            "exchange.disposition",
            AdmissionViolation::ResolveOnlyAdmittedNew,
        );
    }
    let binding = field::present("request.sessionBinding", request.session_binding.as_ref())?;
    let invocation = field::present("request.invocation", request.invocation.as_ref())?;
    let record = field::present("response.record", response.record.as_ref())?;
    let manifest_revision = invocation
        .contract
        .as_ref()
        .map(|contract| contract.manifest_revision.as_str());
    let fences = [
        (
            binding.expected_provider_instance_id == response.provider_instance_id,
            "exchange.providerInstanceId",
        ),
        (
            binding.expected_endpoint_generation == response.endpoint_generation,
            "exchange.endpointGeneration",
        ),
        (
            binding.expected_session_id == response.session_id,
            "exchange.sessionId",
        ),
        (
            manifest_revision == Some(response.manifest_revision.as_str()),
            "exchange.manifestRevision",
        ),
        (
            invocation.operation_id == record.operation_id,
            "exchange.operationId",
        ),
        (
            compute_request_fingerprint(invocation)? == record.request_fingerprint,
            "exchange.requestFingerprint",
        ),
    ];
    for (matches, name) in fences {
        if !matches {
            return fail(name, AdmissionViolation::Mismatch);
        }
    }
    Ok(())
}

/// Validate an invocation and return its canonical RFC 8785 bytes, the
/// preimage of its idempotency fingerprint.
///
/// # Errors
///
/// Returns an [`OperationAdmissionValidationError`] naming the rejected field.
pub fn canonical_invocation(invocation: &OperationInvocation) -> Result<Vec<u8>> {
    bounded_size(invocation, MAX_REQUEST_BYTES, "invocation")?;
    field::uuid("invocation.operationId", &invocation.operation_id)?;
    field::format(
        "invocation.operationIdentifier",
        is_versioned_identifier(&invocation.operation_identifier),
    )?;
    let payload = field::present("invocation.payload", invocation.payload.as_ref())?;
    check_struct(payload, &PAYLOAD_LIMITS).map_err(|violation| {
        OperationAdmissionValidationError::new(
            "invocation.payload",
            AdmissionViolation::Json(violation),
        )
    })?;
    field::timestamp(
        "invocation.executionDeadline",
        invocation.execution_deadline.as_ref(),
    )?;
    let contract = field::present("invocation.contract", invocation.contract.as_ref())?;
    field::format(
        "invocation.contract.manifestRevision",
        is_sha256_digest(&contract.manifest_revision),
    )?;
    let context = field::present(
        "invocation.executionContext",
        invocation.execution_context.as_ref(),
    )?;
    check_struct(context, &EXECUTION_CONTEXT_LIMITS).map_err(|violation| {
        OperationAdmissionValidationError::new(
            "invocation.executionContext",
            AdmissionViolation::Json(violation),
        )
    })?;
    let projected = serde_json::to_value(invocation).map_err(|_| {
        OperationAdmissionValidationError::new(
            "invocation",
            AdmissionViolation::NonInteroperableJson,
        )
    })?;
    canonical_json::to_vec(&projected, None).map_err(|error| {
        OperationAdmissionValidationError::new(
            "invocation",
            match error {
                CanonicalJsonError::OutputLimit | CanonicalJsonError::InvalidValue => {
                    AdmissionViolation::NonInteroperableJson
                }
            },
        )
    })
}

/// Return the idempotency fingerprint of one immutable invocation.
///
/// # Errors
///
/// Returns the same errors as [`canonical_invocation`].
pub fn compute_request_fingerprint(invocation: &OperationInvocation) -> Result<String> {
    canonical_invocation(invocation).map(|preimage| sha256_fingerprint(&preimage))
}

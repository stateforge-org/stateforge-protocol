//! Semantic validation for Trigger Publication v1 messages.

use std::fmt;

use prost::Message;

use super::contract::{
    MAX_CANONICAL_PAYLOAD_BYTES, MAX_EXPLANATION_CODE_POINTS, MAX_IN_FLIGHT_PUBLICATIONS,
    MAX_PAYLOAD_CONTAINER_ENTRIES, MAX_PAYLOAD_JSON_DEPTH, MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS,
    MAX_PAYLOAD_STRING_CODE_POINTS, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES,
};
use super::stream_triggers_request::Message as RequestMessage;
use super::stream_triggers_response::Message as ResponseMessage;
use super::{
    StreamTriggersRequest, StreamTriggersResponse, TriggerAcknowledgement,
    TriggerAcknowledgementDisposition, TriggerPublication, TriggerRejectionReason,
    TriggerStreamOpen, TriggerStreamReady,
};
use crate::sfp::canonical_json::{self, CanonicalJsonError};
use crate::sfp::field::{self, FieldError, FieldRule};
use crate::sfp::fingerprint::sha256_fingerprint;
use crate::sfp::json_value::{JsonValueLimits, JsonValueViolation, check_struct};
use crate::sfp::primitives::{is_sha256_digest, is_versioned_identifier};

const PAYLOAD_LIMITS: JsonValueLimits = JsonValueLimits {
    max_depth: MAX_PAYLOAD_JSON_DEPTH,
    max_entries: MAX_PAYLOAD_CONTAINER_ENTRIES,
    max_property_name_code_points: MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS,
    max_string_code_points: MAX_PAYLOAD_STRING_CODE_POINTS,
};

/// Trigger Publication data violates the v1 contract. Payloads are never echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerPublicationValidationError {
    field: &'static str,
    violation: TriggerViolation,
}

impl TriggerPublicationValidationError {
    fn new(field: &'static str, violation: TriggerViolation) -> Self {
        Self { field, violation }
    }

    /// The rejected field, such as `publication.payload`.
    pub fn field(&self) -> &str {
        self.field
    }

    pub fn violation(&self) -> &TriggerViolation {
        &self.violation
    }
}

impl From<FieldError> for TriggerPublicationValidationError {
    fn from(error: FieldError) -> Self {
        Self::new(error.field, TriggerViolation::Field(error.rule))
    }
}

impl fmt::Display for TriggerPublicationValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.violation)
    }
}

impl std::error::Error for TriggerPublicationValidationError {}

/// The rule a Trigger Publication message or exchange violated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerViolation {
    Field(FieldRule),
    Payload(JsonValueViolation),
    SerializedMessageLimit,
    CanonicalLimit,
    NonInteroperableJson,
    /// A stream envelope selects no message.
    EmptyEnvelope,
    /// A rejection is present exactly when the disposition is not REJECTED.
    RejectionPresence,
    /// `retry_after` is set on a rejection that is not retryable.
    RetryAfterWithoutRetry,
    /// A ready fence differs from the session the stream was opened for.
    Mismatch,
    /// The Provider selected a larger receive window than the Agent requested.
    LargerReceiveWindow,
}

impl fmt::Display for TriggerViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(rule) => rule.fmt(formatter),
            Self::Payload(violation) => violation.fmt(formatter),
            Self::SerializedMessageLimit => {
                formatter.write_str("serialized message exceeds the protocol limit")
            }
            Self::CanonicalLimit => formatter.write_str("canonical JSON limit exceeded"),
            Self::NonInteroperableJson => formatter.write_str("is not interoperable JSON"),
            Self::EmptyEnvelope => formatter.write_str("envelope selects no message"),
            Self::RejectionPresence => {
                formatter.write_str("rejection must be present exactly when rejected")
            }
            Self::RetryAfterWithoutRetry => {
                formatter.write_str("retry_after requires a retryable rejection")
            }
            Self::Mismatch => formatter.write_str("does not match the opened stream"),
            Self::LargerReceiveWindow => {
                formatter.write_str("exceeds the requested receive window")
            }
        }
    }
}

type Result<T = ()> = std::result::Result<T, TriggerPublicationValidationError>;

fn fail(field: &'static str, violation: TriggerViolation) -> Result {
    Err(TriggerPublicationValidationError::new(field, violation))
}

/// Validate one Agent-to-Provider stream envelope.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] naming the rejected field.
pub fn validate_stream_request(request: &StreamTriggersRequest) -> Result {
    if request.encoded_len() > MAX_REQUEST_BYTES {
        return fail("request", TriggerViolation::SerializedMessageLimit);
    }
    match &request.message {
        None => fail("request", TriggerViolation::EmptyEnvelope),
        Some(RequestMessage::Open(open)) => validate_stream_open(open),
        Some(RequestMessage::Acknowledgement(acknowledgement)) => {
            validate_trigger_acknowledgement(acknowledgement)
        }
    }
}

/// Validate one Provider-to-Agent stream envelope.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] naming the rejected field.
pub fn validate_stream_response(response: &StreamTriggersResponse) -> Result {
    if response.encoded_len() > MAX_RESPONSE_BYTES {
        return fail("response", TriggerViolation::SerializedMessageLimit);
    }
    match &response.message {
        None => fail("response", TriggerViolation::EmptyEnvelope),
        Some(ResponseMessage::Ready(ready)) => validate_stream_ready(ready),
        Some(ResponseMessage::Publication(publication)) => {
            validate_trigger_publication(publication)
        }
    }
}

/// Validate a stream opening and its complete session binding.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] naming the rejected field.
pub fn validate_stream_open(open: &TriggerStreamOpen) -> Result {
    let binding = field::present("open.sessionBinding", open.session_binding.as_ref())?;
    field::uuid(
        "open.sessionBinding.expectedProviderInstanceId",
        &binding.expected_provider_instance_id,
    )?;
    field::require(
        "open.sessionBinding.expectedEndpointGeneration",
        binding.expected_endpoint_generation != 0,
        FieldRule::Range,
    )?;
    field::session(
        "open.sessionBinding.expectedSessionId",
        &binding.expected_session_id,
    )?;
    field::format(
        "open.sessionBinding.expectedManifestRevision",
        is_sha256_digest(&binding.expected_manifest_revision),
    )?;
    receive_window(
        "open.requestedMaxInFlightPublications",
        open.requested_max_in_flight_publications,
    )
}

/// Validate a Provider's stream-ready response.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] naming the rejected field.
pub fn validate_stream_ready(ready: &TriggerStreamReady) -> Result {
    field::uuid("ready.providerInstanceId", &ready.provider_instance_id)?;
    field::require(
        "ready.endpointGeneration",
        ready.endpoint_generation != 0,
        FieldRule::Range,
    )?;
    field::session("ready.sessionId", &ready.session_id)?;
    field::format(
        "ready.manifestRevision",
        is_sha256_digest(&ready.manifest_revision),
    )?;
    receive_window(
        "ready.maximumInFlightPublications",
        ready.maximum_in_flight_publications,
    )
}

/// Validate that a ready response answers the stream that was opened.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] for the first violation.
pub fn validate_stream_open_exchange(
    open: &TriggerStreamOpen,
    ready: &TriggerStreamReady,
) -> Result {
    validate_stream_open(open)?;
    validate_stream_ready(ready)?;
    let binding = field::present("open.sessionBinding", open.session_binding.as_ref())?;
    let fences = [
        (
            binding.expected_provider_instance_id == ready.provider_instance_id,
            "exchange.providerInstanceId",
        ),
        (
            binding.expected_endpoint_generation == ready.endpoint_generation,
            "exchange.endpointGeneration",
        ),
        (
            binding.expected_session_id == ready.session_id,
            "exchange.sessionId",
        ),
        (
            binding.expected_manifest_revision == ready.manifest_revision,
            "exchange.manifestRevision",
        ),
    ];
    for (matches, name) in fences {
        if !matches {
            return fail(name, TriggerViolation::Mismatch);
        }
    }
    if ready.maximum_in_flight_publications > open.requested_max_in_flight_publications {
        return fail(
            "exchange.maximumInFlightPublications",
            TriggerViolation::LargerReceiveWindow,
        );
    }
    Ok(())
}

/// Validate one immutable Provider-originated publication.
///
/// Checking the payload against the trigger's declared schema needs the
/// accepted manifest; use [`crate::sfp::declared_schema::DeclaredSchema`].
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] naming the rejected field.
pub fn validate_trigger_publication(publication: &TriggerPublication) -> Result {
    field::uuid("publication.publicationId", &publication.publication_id)?;
    field::format(
        "publication.triggerIdentifier",
        is_versioned_identifier(&publication.trigger_identifier),
    )?;
    field::timestamp("publication.observedAt", publication.observed_at.as_ref())?;
    let payload = field::present("publication.payload", publication.payload.as_ref())?;
    check_struct(payload, &PAYLOAD_LIMITS).map_err(|violation| {
        TriggerPublicationValidationError::new(
            "publication.payload",
            TriggerViolation::Payload(violation),
        )
    })?;
    let payload = serde_json::to_value(payload).map_err(|_| {
        TriggerPublicationValidationError::new(
            "publication.payload",
            TriggerViolation::NonInteroperableJson,
        )
    })?;
    canonicalize(&payload, MAX_CANONICAL_PAYLOAD_BYTES, "publication.payload")?;
    canonical_publication_content(publication).map(drop)
}

/// Validate one terminal acknowledgement decision.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] naming the rejected field.
pub fn validate_trigger_acknowledgement(acknowledgement: &TriggerAcknowledgement) -> Result {
    field::uuid(
        "acknowledgement.publicationId",
        &acknowledgement.publication_id,
    )?;
    field::known(
        "acknowledgement.disposition",
        acknowledgement.disposition,
        TriggerAcknowledgementDisposition::Unspecified,
    )?;
    let rejected =
        acknowledgement.disposition == TriggerAcknowledgementDisposition::Rejected as i32;
    let Some(rejection) = &acknowledgement.rejection else {
        return if rejected {
            fail(
                "acknowledgement.rejection",
                TriggerViolation::RejectionPresence,
            )
        } else {
            Ok(())
        };
    };
    if !rejected {
        return fail(
            "acknowledgement.rejection",
            TriggerViolation::RejectionPresence,
        );
    }
    field::known(
        "acknowledgement.rejection.reason",
        rejection.reason,
        TriggerRejectionReason::Unspecified,
    )?;
    field::length(
        "acknowledgement.rejection.explanation",
        &rejection.explanation,
        1,
        MAX_EXPLANATION_CODE_POINTS,
    )?;
    if let Some(retry_after) = &rejection.retry_after {
        if !rejection.retryable {
            return fail(
                "acknowledgement.rejection.retryAfter",
                TriggerViolation::RetryAfterWithoutRetry,
            );
        }
        field::positive_duration("acknowledgement.rejection.retryAfter", retry_after)?;
    }
    Ok(())
}

/// Validate a publication and an acknowledgement that answers it.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] for the first violation.
pub fn validate_publication_acknowledgement(
    publication: &TriggerPublication,
    acknowledgement: &TriggerAcknowledgement,
) -> Result {
    validate_trigger_publication(publication)?;
    validate_trigger_acknowledgement(acknowledgement)?;
    if acknowledgement.publication_id != publication.publication_id {
        return fail("acknowledgement.publicationId", TriggerViolation::Mismatch);
    }
    Ok(())
}

/// Return the canonical logical content of a publication: its ProtoJSON
/// projection without the delivery identity `publicationId`.
///
/// # Errors
///
/// Returns a [`TriggerPublicationValidationError`] if the content is not
/// interoperable JSON or exceeds the response limit.
pub fn canonical_publication_content(publication: &TriggerPublication) -> Result<Vec<u8>> {
    let mut projected = serde_json::to_value(publication).map_err(|_| {
        TriggerPublicationValidationError::new(
            "publication",
            TriggerViolation::NonInteroperableJson,
        )
    })?;
    if let Some(object) = projected.as_object_mut() {
        object.remove("publicationId");
    }
    canonicalize(&projected, MAX_RESPONSE_BYTES, "publication")
}

/// Return the digest used to detect conflicting reuse of a publication identity.
///
/// # Errors
///
/// Returns the same errors as [`canonical_publication_content`].
pub fn compute_publication_content_fingerprint(publication: &TriggerPublication) -> Result<String> {
    canonical_publication_content(publication).map(|content| sha256_fingerprint(&content))
}

fn receive_window(name: &'static str, value: u32) -> Result {
    field::require(
        name,
        (1..=MAX_IN_FLIGHT_PUBLICATIONS).contains(&(value as usize)),
        FieldRule::Range,
    )?;
    Ok(())
}

fn canonicalize(
    value: &serde_json::Value,
    maximum_bytes: usize,
    name: &'static str,
) -> Result<Vec<u8>> {
    canonical_json::to_vec(value, Some(maximum_bytes)).map_err(|error| {
        TriggerPublicationValidationError::new(
            name,
            match error {
                CanonicalJsonError::OutputLimit => TriggerViolation::CanonicalLimit,
                CanonicalJsonError::InvalidValue => TriggerViolation::NonInteroperableJson,
            },
        )
    })
}

//! Classification of identity continuity across a reconnect.
//!
//! After a disconnect the Agent negotiates a new session, then compares the
//! new identity with the previous one to decide what retained state it may
//! reconcile and whether uncertain admissions must be resolved without new
//! dispatch.

use std::fmt;

use uuid::Uuid;

use crate::sfp::bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS;
use crate::sfp::bootstrap::v1::validation::ValidatedHandshakeResponse;
use crate::sfp::endpoint_discovery::v1::contract::is_allocated_endpoint_generation;
use crate::sfp::primitives::is_uuid4;

/// An impossible or stale identity, or a reconnect that is not recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryError {
    InvalidProviderInstanceId,
    InvalidProviderRuntimeId,
    InvalidEndpointGeneration,
    InvalidSessionId,
    /// A recovered channel reused the previous session identity.
    ReusedSession,
    /// The endpoint generation moved backward.
    GenerationMovedBackward,
    /// One endpoint generation identified two Provider runtimes.
    RuntimeChangedWithoutGeneration,
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidProviderInstanceId => "provider_instance_id must be a canonical UUIDv4",
            Self::InvalidProviderRuntimeId => "provider_runtime_id must be a canonical UUIDv4",
            Self::InvalidEndpointGeneration => "endpoint_generation must be allocated",
            Self::InvalidSessionId => "session_id is outside the SFP v1 contract",
            Self::ReusedSession => "a recovered channel must negotiate a new session identity",
            Self::GenerationMovedBackward => "a recovered endpoint generation cannot move backward",
            Self::RuntimeChangedWithoutGeneration => {
                "one endpoint generation cannot identify two runtimes"
            }
        })
    }
}

impl std::error::Error for RecoveryError {}

/// The identity of one validated session on one Provider endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointSessionIdentity {
    provider_instance_id: Uuid,
    endpoint_generation: u64,
    provider_runtime_id: Uuid,
    session_id: String,
}

impl EndpointSessionIdentity {
    /// # Errors
    ///
    /// Returns a [`RecoveryError`] for a value outside its owning contract.
    pub fn new(
        provider_instance_id: Uuid,
        endpoint_generation: u64,
        provider_runtime_id: Uuid,
        session_id: String,
    ) -> Result<Self, RecoveryError> {
        if !is_uuid4(&provider_instance_id) {
            return Err(RecoveryError::InvalidProviderInstanceId);
        }
        if !is_uuid4(&provider_runtime_id) {
            return Err(RecoveryError::InvalidProviderRuntimeId);
        }
        if !is_allocated_endpoint_generation(endpoint_generation) {
            return Err(RecoveryError::InvalidEndpointGeneration);
        }
        if !(1..=MAX_SESSION_ID_CODE_POINTS).contains(&session_id.chars().count()) {
            return Err(RecoveryError::InvalidSessionId);
        }
        Ok(Self {
            provider_instance_id,
            endpoint_generation,
            provider_runtime_id,
            session_id,
        })
    }
}

impl From<&ValidatedHandshakeResponse> for EndpointSessionIdentity {
    fn from(response: &ValidatedHandshakeResponse) -> Self {
        Self {
            provider_instance_id: response.provider_instance_id,
            endpoint_generation: response.endpoint_generation,
            provider_runtime_id: response.provider_runtime_id,
            session_id: response.session_id.clone(),
        }
    }
}

/// How a new session relates to the previous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryKind {
    SameProcessReconnect,
    EndpointReplaced,
    ProcessRestarted,
    InstallationReplaced,
}

impl RecoveryKind {
    /// Whether the new endpoint may prove state retained from the previous one.
    pub fn may_reconcile_previous_state(self) -> bool {
        self != Self::InstallationReplaced
    }

    /// Whether an uncertain admission crossed a generation boundary and must be
    /// resolved without dispatching new work.
    pub fn requires_resolve_only(self) -> bool {
        matches!(self, Self::EndpointReplaced | Self::ProcessRestarted)
    }
}

/// Classify a new session without treating a stale identity as recovery.
///
/// # Errors
///
/// Returns a [`RecoveryError`] when the transition is impossible.
pub fn classify_recovery(
    previous: &EndpointSessionIdentity,
    current: &EndpointSessionIdentity,
) -> Result<RecoveryKind, RecoveryError> {
    if current.provider_instance_id != previous.provider_instance_id {
        return Ok(RecoveryKind::InstallationReplaced);
    }
    if current.session_id == previous.session_id {
        return Err(RecoveryError::ReusedSession);
    }
    match current
        .endpoint_generation
        .cmp(&previous.endpoint_generation)
    {
        std::cmp::Ordering::Less => Err(RecoveryError::GenerationMovedBackward),
        std::cmp::Ordering::Equal
            if current.provider_runtime_id != previous.provider_runtime_id =>
        {
            Err(RecoveryError::RuntimeChangedWithoutGeneration)
        }
        std::cmp::Ordering::Equal => Ok(RecoveryKind::SameProcessReconnect),
        std::cmp::Ordering::Greater
            if current.provider_runtime_id == previous.provider_runtime_id =>
        {
            Ok(RecoveryKind::EndpointReplaced)
        }
        std::cmp::Ordering::Greater => Ok(RecoveryKind::ProcessRestarted),
    }
}

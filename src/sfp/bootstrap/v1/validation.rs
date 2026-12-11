//! Semantic validation for Bootstrap v1 messages.
//!
//! An Agent validates its own request and the Provider's response, then
//! compares them before binding the session:
//!
//! ```
//! use stateforge_protocol::sfp::bootstrap::v1::validation::{
//!     validate_handshake_request, validate_handshake_response,
//! };
//! use stateforge_protocol::sfp::bootstrap::v1::{
//!     AgentRuntime, HandshakeRequest, HandshakeResponse, ProtocolVersion,
//! };
//!
//! let version = ProtocolVersion { major: 1, minor: 0 };
//! let request = HandshakeRequest {
//!     agent_runtime: Some(AgentRuntime {
//!         runtime_id: "d81855f6-79ac-4b49-9f1a-c9f0985e7c58".into(),
//!         software_version: "0.1.0".into(),
//!     }),
//!     expected_provider_instance_id: "7f7db7d8-68b4-4f71-9769-065b5c4f941c".into(),
//!     expected_endpoint_generation: 4,
//!     supported_sfp_versions: vec![version],
//! };
//! let response = HandshakeResponse {
//!     provider_instance_id: "7f7db7d8-68b4-4f71-9769-065b5c4f941c".into(),
//!     endpoint_generation: 4,
//!     selected_sfp_version: Some(version),
//!     provider_runtime_id: "68d818de-3671-471d-a0ba-044cf60e2c8e".into(),
//!     session_id: "session-A".into(),
//! };
//!
//! let offered = validate_handshake_request(&request)?;
//! let accepted = validate_handshake_response(&response)?;
//! assert_eq!(accepted.provider_instance_id, offered.expected_provider_instance_id);
//! assert_eq!(accepted.endpoint_generation, offered.expected_endpoint_generation);
//! assert!(offered.supported_sfp_versions.contains(&accepted.selected_sfp_version));
//! # Ok::<(), stateforge_protocol::sfp::bootstrap::v1::validation::BootstrapValidationError>(())
//! ```

use std::fmt;

use uuid::Uuid;

use super::contract::MAX_SESSION_ID_CODE_POINTS;
use super::{HandshakeRequest, HandshakeResponse, ProtocolVersion};
use crate::sfp::endpoint_discovery::v1::contract::is_allocated_endpoint_generation;
use crate::sfp::primitives::parse_canonical_uuid4;

/// Bootstrap data violates the SFP semantic contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapValidationError {
    InvalidMajorVersion,
    MissingAgentRuntime,
    InvalidAgentRuntimeId,
    MissingAgentSoftwareVersion,
    InvalidExpectedProviderInstanceId,
    InvalidExpectedEndpointGeneration,
    MissingSupportedVersions,
    InvalidSupportedVersion,
    DuplicateSupportedVersions,
    InvalidProviderInstanceId,
    InvalidEndpointGeneration,
    MissingSelectedVersion,
    InvalidSelectedVersion,
    InvalidProviderRuntimeId,
    InvalidSessionId,
}

impl fmt::Display for BootstrapValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidMajorVersion => "SFP major version must be a positive uint32",
            Self::MissingAgentRuntime => "agent_runtime is required",
            Self::InvalidAgentRuntimeId => "agent_runtime.runtime_id must be a canonical UUIDv4",
            Self::MissingAgentSoftwareVersion => "agent_runtime.software_version is required",
            Self::InvalidExpectedProviderInstanceId => {
                "expected_provider_instance_id must be a canonical UUIDv4"
            }
            Self::InvalidExpectedEndpointGeneration => {
                "expected_endpoint_generation must be an allocated generation"
            }
            Self::MissingSupportedVersions => {
                "supported_sfp_versions must contain at least one version"
            }
            Self::InvalidSupportedVersion => {
                "supported_sfp_versions contains an invalid wire version"
            }
            Self::DuplicateSupportedVersions => {
                "supported_sfp_versions must not contain duplicates"
            }
            Self::InvalidProviderInstanceId => "provider_instance_id must be a canonical UUIDv4",
            Self::InvalidEndpointGeneration => {
                "endpoint_generation must be an allocated generation"
            }
            Self::MissingSelectedVersion => "selected_sfp_version is required",
            Self::InvalidSelectedVersion => {
                "selected_sfp_version must have a positive major version"
            }
            Self::InvalidProviderRuntimeId => "provider_runtime_id must be a canonical UUIDv4",
            Self::InvalidSessionId => {
                return write!(
                    formatter,
                    "session_id must contain 1-{MAX_SESSION_ID_CODE_POINTS} Unicode code points"
                );
            }
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for BootstrapValidationError {}

/// Canonical values from a valid Handshake request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedHandshakeRequest {
    pub agent_runtime_id: Uuid,
    pub agent_software_version: String,
    pub expected_provider_instance_id: Uuid,
    pub expected_endpoint_generation: u64,
    pub supported_sfp_versions: Vec<ProtocolVersion>,
}

/// Canonical values from a valid Handshake response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedHandshakeResponse {
    pub provider_instance_id: Uuid,
    pub endpoint_generation: u64,
    pub selected_sfp_version: ProtocolVersion,
    pub provider_runtime_id: Uuid,
    pub session_id: String,
}

/// Validate a wire version independently of runtime-supported versions.
///
/// # Errors
///
/// Returns [`BootstrapValidationError::InvalidMajorVersion`] when `major` is zero.
pub fn validate_protocol_version(
    version: &ProtocolVersion,
) -> Result<(), BootstrapValidationError> {
    if version.major == 0 {
        return Err(BootstrapValidationError::InvalidMajorVersion);
    }
    Ok(())
}

/// Validate every context-independent Handshake request obligation.
///
/// # Errors
///
/// Returns the first [`BootstrapValidationError`] the request violates.
pub fn validate_handshake_request(
    request: &HandshakeRequest,
) -> Result<ValidatedHandshakeRequest, BootstrapValidationError> {
    use BootstrapValidationError as E;

    let runtime = request
        .agent_runtime
        .as_ref()
        .ok_or(E::MissingAgentRuntime)?;
    let agent_runtime_id =
        parse_canonical_uuid4(&runtime.runtime_id).map_err(|_| E::InvalidAgentRuntimeId)?;
    if runtime.software_version.is_empty() {
        return Err(E::MissingAgentSoftwareVersion);
    }
    let expected_provider_instance_id =
        parse_canonical_uuid4(&request.expected_provider_instance_id)
            .map_err(|_| E::InvalidExpectedProviderInstanceId)?;
    if !is_allocated_endpoint_generation(request.expected_endpoint_generation) {
        return Err(E::InvalidExpectedEndpointGeneration);
    }
    let versions = &request.supported_sfp_versions;
    if versions.is_empty() {
        return Err(E::MissingSupportedVersions);
    }
    for (index, version) in versions.iter().enumerate() {
        validate_protocol_version(version).map_err(|_| E::InvalidSupportedVersion)?;
        if versions[..index].contains(version) {
            return Err(E::DuplicateSupportedVersions);
        }
    }
    Ok(ValidatedHandshakeRequest {
        agent_runtime_id,
        agent_software_version: runtime.software_version.clone(),
        expected_provider_instance_id,
        expected_endpoint_generation: request.expected_endpoint_generation,
        supported_sfp_versions: versions.clone(),
    })
}

/// Validate every context-independent Handshake response obligation.
///
/// # Errors
///
/// Returns the first [`BootstrapValidationError`] the response violates.
pub fn validate_handshake_response(
    response: &HandshakeResponse,
) -> Result<ValidatedHandshakeResponse, BootstrapValidationError> {
    use BootstrapValidationError as E;

    let provider_instance_id = parse_canonical_uuid4(&response.provider_instance_id)
        .map_err(|_| E::InvalidProviderInstanceId)?;
    if !is_allocated_endpoint_generation(response.endpoint_generation) {
        return Err(E::InvalidEndpointGeneration);
    }
    let selected_sfp_version = response
        .selected_sfp_version
        .ok_or(E::MissingSelectedVersion)?;
    validate_protocol_version(&selected_sfp_version).map_err(|_| E::InvalidSelectedVersion)?;
    let provider_runtime_id = parse_canonical_uuid4(&response.provider_runtime_id)
        .map_err(|_| E::InvalidProviderRuntimeId)?;
    let code_points = response.session_id.chars().count();
    if !(1..=MAX_SESSION_ID_CODE_POINTS).contains(&code_points) {
        return Err(E::InvalidSessionId);
    }
    Ok(ValidatedHandshakeResponse {
        provider_instance_id,
        endpoint_generation: response.endpoint_generation,
        selected_sfp_version,
        provider_runtime_id,
        session_id: response.session_id.clone(),
    })
}

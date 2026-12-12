//! The endpoint descriptor a Provider publishes for one endpoint generation.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::contract::{
    DESCRIPTOR_SUFFIX, MAX_DESCRIPTOR_BYTES, SCHEMA_VERSION, TRANSPORT_TYPE,
    is_allocated_endpoint_generation,
};
use crate::sfp::primitives::{is_uuid4, parse_canonical_uuid4};

/// A descriptor or descriptor file name falls outside descriptor v1.
/// Rejected values are never echoed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointDescriptorError {
    Empty,
    TooLarge,
    /// The bytes are not one JSON object with exactly the descriptor fields.
    Malformed,
    UnsupportedSchemaVersion,
    InvalidProviderInstanceId,
    InvalidEndpointGeneration,
    UnsupportedTransport,
    InvalidSocketPath,
    InvalidFilename,
}

impl fmt::Display for EndpointDescriptorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::TooLarge => {
                return write!(
                    formatter,
                    "Provider descriptor exceeds {MAX_DESCRIPTOR_BYTES} bytes"
                );
            }
            Self::Empty => "Provider descriptor is empty",
            Self::Malformed => "Provider descriptor is not a descriptor v1 JSON object",
            Self::UnsupportedSchemaVersion => "unsupported Provider descriptor schema_version",
            Self::InvalidProviderInstanceId => "provider_instance_id must be a canonical UUIDv4",
            Self::InvalidEndpointGeneration => "endpoint_generation is not an allocated generation",
            Self::UnsupportedTransport => "unsupported Provider endpoint transport",
            Self::InvalidSocketPath => "socket_path must be a non-empty absolute Unix path",
            Self::InvalidFilename => "not a canonical Provider descriptor file name",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for EndpointDescriptorError {}

type Result<T> = std::result::Result<T, EndpointDescriptorError>;

/// Validated data published for one Provider endpoint generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointDescriptor {
    provider_instance_id: Uuid,
    endpoint_generation: u64,
    socket_path: String,
}

impl EndpointDescriptor {
    /// # Errors
    ///
    /// Returns an [`EndpointDescriptorError`] for a value descriptor v1 cannot carry.
    pub fn new(
        provider_instance_id: Uuid,
        endpoint_generation: u64,
        socket_path: String,
    ) -> Result<Self> {
        if !is_uuid4(&provider_instance_id) {
            return Err(EndpointDescriptorError::InvalidProviderInstanceId);
        }
        if !is_allocated_endpoint_generation(endpoint_generation) {
            return Err(EndpointDescriptorError::InvalidEndpointGeneration);
        }
        if !socket_path.starts_with('/') || socket_path.contains('\0') {
            return Err(EndpointDescriptorError::InvalidSocketPath);
        }
        Ok(Self {
            provider_instance_id,
            endpoint_generation,
            socket_path,
        })
    }

    pub fn provider_instance_id(&self) -> Uuid {
        self.provider_instance_id
    }

    pub fn endpoint_generation(&self) -> u64 {
        self.endpoint_generation
    }

    pub fn socket_path(&self) -> &str {
        &self.socket_path
    }

    /// Serialize the deterministic descriptor document: two-space indented
    /// JSON in field order, UTF-8 without escaping, and a trailing newline.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointDescriptorError::TooLarge`] past the descriptor size limit.
    pub fn to_json_bytes(&self) -> Result<Vec<u8>> {
        let document = Document {
            schema_version: SCHEMA_VERSION.to_owned(),
            provider_instance_id: self.provider_instance_id.to_string(),
            endpoint_generation: self.endpoint_generation,
            transport: Transport {
                kind: TRANSPORT_TYPE.to_owned(),
                socket_path: self.socket_path.clone(),
            },
        };
        let mut content =
            serde_json::to_vec_pretty(&document).map_err(|_| EndpointDescriptorError::Malformed)?;
        content.push(b'\n');
        if content.len() > MAX_DESCRIPTOR_BYTES {
            return Err(EndpointDescriptorError::TooLarge);
        }
        Ok(content)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: String,
    provider_instance_id: String,
    endpoint_generation: u64,
    transport: Transport,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transport {
    #[serde(rename = "type")]
    kind: String,
    socket_path: String,
}

/// Parse and validate one complete descriptor v1 document.
///
/// Duplicate, unknown, and missing fields are rejected, as are values of the
/// wrong JSON type.
///
/// # Errors
///
/// Returns the first [`EndpointDescriptorError`] the document violates.
pub fn parse_descriptor(content: &[u8]) -> Result<EndpointDescriptor> {
    if content.is_empty() {
        return Err(EndpointDescriptorError::Empty);
    }
    if content.len() > MAX_DESCRIPTOR_BYTES {
        return Err(EndpointDescriptorError::TooLarge);
    }
    let document: Document =
        serde_json::from_slice(content).map_err(|_| EndpointDescriptorError::Malformed)?;
    if document.schema_version != SCHEMA_VERSION {
        return Err(EndpointDescriptorError::UnsupportedSchemaVersion);
    }
    let provider_instance_id = parse_canonical_uuid4(&document.provider_instance_id)
        .map_err(|_| EndpointDescriptorError::InvalidProviderInstanceId)?;
    if document.transport.kind != TRANSPORT_TYPE {
        return Err(EndpointDescriptorError::UnsupportedTransport);
    }
    EndpointDescriptor::new(
        provider_instance_id,
        document.endpoint_generation,
        document.transport.socket_path,
    )
}

/// Return the stable descriptor file name for one Provider installation.
///
/// # Errors
///
/// Returns [`EndpointDescriptorError::InvalidProviderInstanceId`] for a non-UUIDv4.
pub fn descriptor_filename(provider_instance_id: &Uuid) -> Result<String> {
    if !is_uuid4(provider_instance_id) {
        return Err(EndpointDescriptorError::InvalidProviderInstanceId);
    }
    Ok(format!("{provider_instance_id}{DESCRIPTOR_SUFFIX}"))
}

/// Return the Unix socket file name for one Provider endpoint generation.
///
/// # Errors
///
/// Returns an [`EndpointDescriptorError`] for an invalid identity or generation.
pub fn socket_filename(provider_instance_id: &Uuid, endpoint_generation: u64) -> Result<String> {
    if !is_uuid4(provider_instance_id) {
        return Err(EndpointDescriptorError::InvalidProviderInstanceId);
    }
    if !is_allocated_endpoint_generation(endpoint_generation) {
        return Err(EndpointDescriptorError::InvalidEndpointGeneration);
    }
    Ok(format!("{provider_instance_id}.{endpoint_generation}.sock"))
}

/// Parse the Provider identity from a canonical descriptor file name.
///
/// # Errors
///
/// Returns [`EndpointDescriptorError::InvalidFilename`] for any other name.
pub fn provider_instance_id_from_descriptor_filename(filename: &str) -> Result<Uuid> {
    filename
        .strip_suffix(DESCRIPTOR_SUFFIX)
        .and_then(|identity| parse_canonical_uuid4(identity).ok())
        .ok_or(EndpointDescriptorError::InvalidFilename)
}

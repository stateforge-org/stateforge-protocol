//! Endpoint descriptor v1 constants.

pub const SCHEMA_VERSION: &str = "1";
pub const DESCRIPTOR_SUFFIX: &str = ".sfp.json";
pub const TRANSPORT_TYPE: &str = "unix";

/// Permissions the publishing runtime applies; directory trust stays with runtimes.
pub const DESCRIPTOR_MODE: u32 = 0o640;
pub const SOCKET_MODE: u32 = 0o660;

pub const MAX_DESCRIPTOR_BYTES: usize = 4 * 1024;
pub const MIN_ENDPOINT_GENERATION: u64 = 1;
pub const MAX_ENDPOINT_GENERATION: u64 = i64::MAX as u64;

/// Whether `generation` is one a Provider can allocate to an endpoint.
pub fn is_allocated_endpoint_generation(generation: u64) -> bool {
    (MIN_ENDPOINT_GENERATION..=MAX_ENDPOINT_GENERATION).contains(&generation)
}

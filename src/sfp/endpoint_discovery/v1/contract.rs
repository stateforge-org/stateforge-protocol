//! Endpoint descriptor v1 limits.

pub const MIN_ENDPOINT_GENERATION: u64 = 1;
pub const MAX_ENDPOINT_GENERATION: u64 = i64::MAX as u64;

/// Whether `generation` is one a Provider can allocate to an endpoint.
pub fn is_allocated_endpoint_generation(generation: u64) -> bool {
    (MIN_ENDPOINT_GENERATION..=MAX_ENDPOINT_GENERATION).contains(&generation)
}

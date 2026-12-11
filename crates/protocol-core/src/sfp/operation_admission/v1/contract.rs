//! Normative Operation Admission v1 limits.

pub const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
pub const MAX_ERROR_DETAIL_BYTES: usize = 4 * 1024;

pub const MAX_PAYLOAD_JSON_DEPTH: usize = 64;
pub const MAX_EXECUTION_CONTEXT_JSON_DEPTH: usize = 64;
pub const MAX_JSON_CONTAINER_ENTRIES: usize = 256;

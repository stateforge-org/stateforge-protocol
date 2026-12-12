//! Normative Operation Lifecycle v1 limits.

pub const MAX_REQUEST_BYTES: usize = 8 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_SNAPSHOT_BYTES: usize = 7 * 1024 * 1024;
pub const MAX_ERROR_DETAIL_BYTES: usize = 4 * 1024;

pub const MAX_RESULT_JSON_DEPTH: usize = 64;
pub const MAX_RESULT_CONTAINER_ENTRIES: usize = 256;
pub const MAX_RESULT_PROPERTY_NAME_CODE_POINTS: usize = 128;
pub const MAX_RESULT_STRING_CODE_POINTS: usize = 65_536;

pub const MAX_EXPLANATION_CODE_POINTS: usize = 1_024;
pub const MAX_PENDING_SNAPSHOTS_PER_OBSERVER: usize = 1;
pub const MAX_IN_FLIGHT_RESPONSES_PER_OBSERVER: usize = 1;
pub const MAX_OBSERVERS_PER_OPERATION: usize = 16;
pub const MAX_STALLED_DELIVERY_SECONDS: u64 = 30;

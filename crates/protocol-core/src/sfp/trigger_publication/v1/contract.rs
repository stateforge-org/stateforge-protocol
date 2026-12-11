//! Normative Trigger Publication v1 limits.

pub use crate::sfp::bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS;

pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

pub const MAX_CANONICAL_PAYLOAD_BYTES: usize = 1024 * 1024;
pub const MAX_PAYLOAD_JSON_DEPTH: usize = 64;
pub const MAX_PAYLOAD_CONTAINER_ENTRIES: usize = 256;
pub const MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS: usize = 128;
pub const MAX_PAYLOAD_STRING_CODE_POINTS: usize = 65_536;

pub const MAX_TRIGGER_IDENTIFIER_CODE_POINTS: usize = 255;
pub const MAX_EXPLANATION_CODE_POINTS: usize = 1_024;
pub const MAX_RETRY_AFTER_SECONDS: u64 = 24 * 60 * 60;
pub const MAX_IN_FLIGHT_PUBLICATIONS: usize = 1_024;

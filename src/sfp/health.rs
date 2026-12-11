//! StateForge limits for the standard gRPC Health service.

pub const MAX_REQUEST_BYTES: usize = 4 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 64;
pub const MAX_DIAGNOSTIC_CODE_POINTS: usize = 1_024;

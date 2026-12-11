//! Normative Capability Assessment v1 limits and reason codes.

pub const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

pub const MAX_EXECUTION_CONTEXT_JSON_DEPTH: usize = 64;
pub const MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES: usize = 32;

pub const MAX_OPERATION_IDENTIFIERS: usize = 64;
pub const MAX_REQUIREMENT_FINDINGS_PER_OPERATION: usize = 64;
pub const MAX_REASONS_PER_OPERATION: usize = 16;
pub const MAX_CONSTRAINTS_PER_OPERATION: usize = 32;

pub const REASON_CODE_ACCESS_DENIED: &str = "stateforge.capability_assessment.v1.access_denied";
pub const REASON_CODE_PERMISSION_UNCERTAIN: &str =
    "stateforge.capability_assessment.v1.permission_uncertain";
pub const REASON_CODE_UNSUPPORTED_VENDOR_STATE: &str =
    "stateforge.capability_assessment.v1.unsupported_vendor_state";
pub const REASON_CODE_INSUFFICIENT_EVIDENCE: &str =
    "stateforge.capability_assessment.v1.insufficient_evidence";
pub const REASON_CODE_REQUIREMENT_UNMET: &str =
    "stateforge.capability_assessment.v1.requirement_unmet";

//! Normative Operation Admission v1 limits and rejection semantics.

use tonic::Code;

use super::AdmissionErrorReason;

pub const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
pub const MAX_ERROR_DETAIL_BYTES: usize = 4 * 1024;

pub const MAX_PAYLOAD_JSON_DEPTH: usize = 64;
pub const MAX_EXECUTION_CONTEXT_JSON_DEPTH: usize = 64;
pub const MAX_JSON_CONTAINER_ENTRIES: usize = 256;

/// The transport semantics bound to one structured rejection reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionErrorContract {
    pub grpc_status: Code,
    pub retryable: bool,
}

/// Return the gRPC status and retryability a rejection reason must carry.
pub fn admission_error_contract(reason: AdmissionErrorReason) -> Option<AdmissionErrorContract> {
    use AdmissionErrorReason as Reason;
    let (grpc_status, retryable) = match reason {
        Reason::Unspecified => return None,
        Reason::InvalidOperationRequest => (Code::InvalidArgument, false),
        Reason::OperationNotDeclared => (Code::Unimplemented, false),
        Reason::OperationIncompatible => (Code::FailedPrecondition, false),
        Reason::OperationPreconditionFailed => (Code::FailedPrecondition, true),
        Reason::ProviderCapacityExhausted => (Code::ResourceExhausted, true),
        Reason::ProviderUnavailable => (Code::Unavailable, true),
        Reason::IdempotencyConflict => (Code::AlreadyExists, false),
        Reason::OperationDeadlineExpired => (Code::DeadlineExceeded, false),
        Reason::OperationRecordUnavailable | Reason::OperationRecordExpired => {
            (Code::FailedPrecondition, false)
        }
    };
    Some(AdmissionErrorContract {
        grpc_status,
        retryable,
    })
}

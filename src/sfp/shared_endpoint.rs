//! Message limits for every service hosted on a Provider's shared endpoint.

use crate::sfp::{
    bootstrap, capability_assessment, health, manifest, operation_admission, operation_lifecycle,
    trigger_publication,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcedureTransportLimits {
    pub service_name: &'static str,
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
}

const fn limits(
    service_name: &'static str,
    max_request_bytes: usize,
    max_response_bytes: usize,
) -> ProcedureTransportLimits {
    ProcedureTransportLimits {
        service_name,
        max_request_bytes,
        max_response_bytes,
    }
}

pub const PROCEDURE_LIMITS: [ProcedureTransportLimits; 7] = [
    limits(
        health::SFP_SERVICE_NAMES[0],
        bootstrap::v1::contract::MAX_REQUEST_BYTES,
        bootstrap::v1::contract::MAX_RESPONSE_BYTES,
    ),
    limits(
        health::STANDARD_HEALTH_SERVICE,
        health::MAX_REQUEST_BYTES,
        health::MAX_RESPONSE_BYTES,
    ),
    limits(
        health::SFP_SERVICE_NAMES[1],
        manifest::v1::contract::MAX_REQUEST_BYTES,
        manifest::v1::contract::MAX_RESPONSE_BYTES,
    ),
    limits(
        health::SFP_SERVICE_NAMES[2],
        capability_assessment::v1::contract::MAX_REQUEST_BYTES,
        capability_assessment::v1::contract::MAX_RESPONSE_BYTES,
    ),
    limits(
        health::SFP_SERVICE_NAMES[3],
        operation_admission::v1::contract::MAX_REQUEST_BYTES,
        operation_admission::v1::contract::MAX_RESPONSE_BYTES,
    ),
    limits(
        health::SFP_SERVICE_NAMES[4],
        operation_lifecycle::v1::contract::MAX_REQUEST_BYTES,
        operation_lifecycle::v1::contract::MAX_RESPONSE_BYTES,
    ),
    limits(
        health::SFP_SERVICE_NAMES[5],
        trigger_publication::v1::contract::MAX_REQUEST_BYTES,
        trigger_publication::v1::contract::MAX_RESPONSE_BYTES,
    ),
];

/// Largest message a Provider receives on the shared endpoint (Agent send ceiling).
pub const MAX_PROVIDER_RECEIVE_BYTES: usize = largest(true);
/// Largest message a Provider sends on the shared endpoint (Agent receive ceiling).
pub const MAX_PROVIDER_SEND_BYTES: usize = largest(false);

const fn largest(requests: bool) -> usize {
    let mut maximum = 0;
    let mut index = 0;
    while index < PROCEDURE_LIMITS.len() {
        let procedure = PROCEDURE_LIMITS[index];
        let bytes = if requests {
            procedure.max_request_bytes
        } else {
            procedure.max_response_bytes
        };
        if bytes > maximum {
            maximum = bytes;
        }
        index += 1;
    }
    maximum
}

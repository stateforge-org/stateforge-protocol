//! StateForge's use of the standard `grpc.health.v1.Health` service.
//!
//! SFP defines no health protobuf. Providers serve the standard service on the
//! shared endpoint, and the Agent watches the empty, Provider-wide key.

use crate::sfp::{
    bootstrap, capability_assessment, manifest, operation_admission, operation_lifecycle,
    trigger_publication,
};

pub const STANDARD_HEALTH_SERVICE: &str = "grpc.health.v1.Health";
pub const PROVIDER_HEALTH_SERVICE: &str = "";
/// Named SFP keys are diagnostic; only this key drives operational eligibility.
pub const AUTHORITATIVE_WATCH_SERVICE: &str = PROVIDER_HEALTH_SERVICE;

pub const SFP_SERVICE_NAMES: [&str; 6] = [
    bootstrap::v1::bootstrap_service_server::SERVICE_NAME,
    manifest::v1::manifest_service_server::SERVICE_NAME,
    capability_assessment::v1::capability_assessment_service_server::SERVICE_NAME,
    operation_admission::v1::operation_admission_service_server::SERVICE_NAME,
    operation_lifecycle::v1::operation_lifecycle_service_server::SERVICE_NAME,
    trigger_publication::v1::trigger_publication_service_server::SERVICE_NAME,
];

pub const HEALTH_STATUS_NAMES: [&str; 4] = ["UNKNOWN", "SERVING", "NOT_SERVING", "SERVICE_UNKNOWN"];

pub const MAX_REQUEST_BYTES: usize = 4 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 64;
pub const MAX_DIAGNOSTIC_CODE_POINTS: usize = 1_024;

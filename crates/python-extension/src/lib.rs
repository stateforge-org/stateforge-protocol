mod errors;
mod sfp;

#[pyo3::pymodule]
mod _native {
    #[pymodule_export]
    use super::errors::{CanonicalJsonLimitError, ProtocolValidationError};

    #[pymodule_export]
    use super::sfp::bootstrap::v1::{bootstrap_v1, validate_protocol_version};

    #[pymodule_export]
    use super::sfp::capability_assessment::v1::capability_assessment_v1;

    #[pymodule_export]
    use super::sfp::canonical_json::canonicalize_json;

    #[pymodule_export]
    use super::sfp::fingerprint::sha256_fingerprint;

    #[pymodule_export]
    use super::sfp::health::health;

    #[pymodule_export]
    use super::sfp::json_budget::require_bounded_json;

    #[pymodule_export]
    use super::sfp::manifest::v1::manifest_v1;

    #[pymodule_export]
    use super::sfp::operation_admission::v1::operation_admission_v1;

    #[pymodule_export]
    use super::sfp::operation_lifecycle::v1::operation_lifecycle_v1;

    #[pymodule_export]
    use super::sfp::primitives::{is_uuid4, parse_canonical_uuid4};

    #[pymodule_export]
    use super::sfp::schema::PySchemaValidator;

    #[pymodule_export]
    use super::sfp::trigger_publication::v1::trigger_publication_v1;

    #[pymodule_export]
    const PROTOBUF_UINT32_MAX: u32 = u32::MAX;

    #[pymodule_export]
    const CANONICAL_UUID_VERSION: u8 =
        stateforge_protocol_core::sfp::primitives::CANONICAL_UUID_VERSION;
}

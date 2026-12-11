//! Capability Assessment v1 Python bindings.

#[pyo3::pymodule(submodule)]
pub(crate) mod capability_assessment_v1 {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::capability_assessment::v1::contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_EXECUTION_CONTEXT_JSON_DEPTH,
                MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES,
                MAX_OPERATION_IDENTIFIERS,
                MAX_REQUIREMENT_FINDINGS_PER_OPERATION,
                MAX_REASONS_PER_OPERATION,
                MAX_CONSTRAINTS_PER_OPERATION,
                REASON_CODE_ACCESS_DENIED,
                REASON_CODE_PERMISSION_UNCERTAIN,
                REASON_CODE_UNSUPPORTED_VENDOR_STATE,
                REASON_CODE_INSUFFICIENT_EVIDENCE,
                REASON_CODE_REQUIREMENT_UNMET,
            ]
        )
    }
}

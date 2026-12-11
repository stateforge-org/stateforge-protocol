//! Operation Admission v1 Python bindings.

#[pyo3::pymodule(submodule)]
pub(crate) mod operation_admission_v1 {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::operation_admission::v1::contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_ERROR_DETAIL_BYTES,
                MAX_PAYLOAD_JSON_DEPTH,
                MAX_EXECUTION_CONTEXT_JSON_DEPTH,
                MAX_JSON_CONTAINER_ENTRIES,
            ]
        )
    }
}

//! Operation Lifecycle v1 Python bindings.

#[pyo3::pymodule(submodule)]
pub(crate) mod operation_lifecycle_v1 {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::operation_lifecycle::v1::contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_SNAPSHOT_BYTES,
                MAX_ERROR_DETAIL_BYTES,
                MAX_RESULT_JSON_DEPTH,
                MAX_RESULT_CONTAINER_ENTRIES,
                MAX_RESULT_PROPERTY_NAME_CODE_POINTS,
                MAX_RESULT_STRING_CODE_POINTS,
                MAX_EXPLANATION_CODE_POINTS,
                MAX_PENDING_SNAPSHOTS_PER_OBSERVER,
                MAX_IN_FLIGHT_RESPONSES_PER_OBSERVER,
                MAX_OBSERVERS_PER_OPERATION,
                MAX_STALLED_DELIVERY_SECONDS,
            ]
        )
    }
}

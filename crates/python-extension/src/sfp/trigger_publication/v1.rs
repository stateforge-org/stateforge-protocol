//! Trigger Publication v1 Python bindings.

#[pyo3::pymodule(submodule)]
pub(crate) mod trigger_publication_v1 {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::trigger_publication::v1::contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_CANONICAL_PAYLOAD_BYTES,
                MAX_PAYLOAD_JSON_DEPTH,
                MAX_PAYLOAD_CONTAINER_ENTRIES,
                MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS,
                MAX_PAYLOAD_STRING_CODE_POINTS,
                MAX_TRIGGER_IDENTIFIER_CODE_POINTS,
                MAX_SESSION_ID_CODE_POINTS,
                MAX_EXPLANATION_CODE_POINTS,
                MAX_RETRY_AFTER_SECONDS,
                MAX_IN_FLIGHT_PUBLICATIONS,
            ]
        )
    }
}

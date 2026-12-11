//! Standard gRPC Health limits for Python.

#[pyo3::pymodule(submodule)]
pub(crate) mod health {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::health as contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_DIAGNOSTIC_CODE_POINTS
            ]
        )
    }
}

//! Bootstrap v1 Python bindings.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use stateforge_protocol_core::sfp::bootstrap::v1::{ProtocolVersion, validation};

use crate::errors::validation_error;

/// Validate an existing Python protobuf ProtocolVersion through the Rust core.
#[pyfunction]
pub(crate) fn validate_protocol_version(version: &Bound<'_, PyAny>) -> PyResult<()> {
    let bootstrap = version
        .py()
        .import("stateforge_protocol.sfp.bootstrap.v1.bootstrap_pb2")?;
    if !version.is_instance(&bootstrap.getattr("ProtocolVersion")?)? {
        return Err(PyTypeError::new_err("version must be a ProtocolVersion"));
    }
    let wire_version = ProtocolVersion {
        major: version.getattr("major")?.extract()?,
        minor: version.getattr("minor")?.extract()?,
    };
    validation::validate_protocol_version(&wire_version).map_err(validation_error)
}

#[pyo3::pymodule(submodule)]
pub(crate) mod bootstrap_v1 {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::bootstrap::v1::contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_SESSION_ID_CODE_POINTS,
            ]
        )
    }
}

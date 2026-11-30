//! Translate Rust contract rejections at the Python binding boundary.

use std::error::Error;

use pyo3::exceptions::PyValueError;
use pyo3::{PyErr, create_exception};

create_exception!(
    stateforge_protocol._native,
    ProtocolValidationError,
    PyValueError,
    "The Rust Protocol core rejected a value."
);

create_exception!(
    stateforge_protocol._native,
    CanonicalJsonLimitError,
    ProtocolValidationError,
    "The canonical JSON output exceeded its caller-supplied limit."
);

pub(crate) fn validation_error(error: impl Error) -> PyErr {
    ProtocolValidationError::new_err(error.to_string())
}

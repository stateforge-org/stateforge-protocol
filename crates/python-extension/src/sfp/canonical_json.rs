//! Translate Python JSON values for the Rust canonical encoder.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
use stateforge_protocol_core::sfp::canonical_json::{self, CanonicalJsonError, Encoder};

use crate::errors::{CanonicalJsonLimitError, validation_error};

#[pyfunction]
pub(crate) fn canonicalize_json<'py>(
    value: &Bound<'py, PyAny>,
    maximum_bytes: Option<usize>,
) -> PyResult<Bound<'py, PyBytes>> {
    let bytes = canonical_json::encode(maximum_bytes, |encoder| write_json(encoder, value))
        .map_err(|error| match error {
            CanonicalJsonError::OutputLimit => CanonicalJsonLimitError::new_err(error.to_string()),
            CanonicalJsonError::InvalidValue => validation_error(error),
        })?;
    Ok(PyBytes::new(value.py(), &bytes))
}

fn write_json(encoder: &mut Encoder, value: &Bound<'_, PyAny>) -> Result<(), CanonicalJsonError> {
    use CanonicalJsonError::InvalidValue;

    if value.is_none() {
        encoder.null()
    } else if let Ok(boolean) = value.cast::<PyBool>() {
        encoder.boolean(boolean.is_true())
    } else if let Ok(integer) = value.cast::<PyInt>() {
        encoder.integer(integer.extract::<i64>().map_err(|_| InvalidValue)?)
    } else if let Ok(float) = value.cast::<PyFloat>() {
        encoder.float(float.value())
    } else if let Ok(text) = value.cast::<PyString>() {
        encoder.string(text.to_str().map_err(|_| InvalidValue)?)
    } else if let Ok(list) = value.cast::<PyList>() {
        encoder.array(list.iter(), |encoder, item| write_json(encoder, &item))
    } else if let Ok(tuple) = value.cast::<PyTuple>() {
        encoder.array(tuple.iter(), |encoder, item| write_json(encoder, &item))
    } else if let Ok(dict) = value.cast::<PyDict>() {
        // Snapshot the entries before iterating; the original can be mutated
        // on free-threaded Python.
        let fields = dict.copy().map_err(|_| InvalidValue)?;
        encoder.object(
            fields.iter().map(|(key, item)| {
                let key = key.cast::<PyString>().map_err(|_| InvalidValue)?;
                let key = key.to_str().map_err(|_| InvalidValue)?.to_owned();
                Ok((key, item))
            }),
            |encoder, item| write_json(encoder, &item),
        )
    } else {
        Err(InvalidValue)
    }
}

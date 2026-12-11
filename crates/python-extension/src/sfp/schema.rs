//! Adapt Python JSON values to a compiled Rust Schema validator.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};
use serde_json::{Number, Value};
use stateforge_protocol_core::sfp::schema::SchemaValidator;

use crate::errors::validation_error;

#[pyclass(
    name = "SchemaValidator",
    module = "stateforge_protocol._native",
    frozen
)]
pub(crate) struct PySchemaValidator(SchemaValidator);

#[pymethods]
impl PySchemaValidator {
    #[new]
    fn new(document: &str, definition: &str) -> PyResult<Self> {
        SchemaValidator::compile(document, definition)
            .map(Self)
            .map_err(validation_error)
    }

    fn first_violation(&self, value: &Bound<'_, PyAny>) -> Option<String> {
        match json_value(value, 0) {
            Some(value) => self.0.first_violation(&value),
            None => Some("type".to_owned()),
        }
    }

    fn is_valid(&self, value: &Bound<'_, PyAny>) -> bool {
        json_value(value, 0).is_some_and(|value| self.0.is_valid(&value))
    }
}

fn json_value(value: &Bound<'_, PyAny>, depth: usize) -> Option<Value> {
    // Protocol procedures enforce their own lower limits. This also guards
    // the native stack when a caller supplies a cyclic Python container.
    if depth > 256 {
        return None;
    }
    if value.is_none() {
        Some(Value::Null)
    } else if let Ok(boolean) = value.cast::<PyBool>() {
        Some(Value::Bool(boolean.is_true()))
    } else if let Ok(integer) = value.cast::<PyInt>() {
        if let Ok(value) = integer.extract::<i64>() {
            Some(Value::from(value))
        } else if let Ok(value) = integer.extract::<u64>() {
            Some(Value::from(value))
        } else {
            integer
                .str()
                .ok()?
                .to_str()
                .ok()?
                .parse::<Number>()
                .ok()
                .map(Value::Number)
        }
    } else if let Ok(float) = value.cast::<PyFloat>() {
        Number::from_f64(float.value()).map(Value::Number)
    } else if let Ok(text) = value.cast::<PyString>() {
        Some(Value::String(text.to_str().ok()?.to_owned()))
    } else if let Ok(list) = value.cast::<PyList>() {
        list.iter()
            .map(|item| json_value(&item, depth + 1))
            .collect::<Option<_>>()
            .map(Value::Array)
    } else if let Ok(dict) = value.cast::<PyDict>() {
        dict.copy()
            .ok()?
            .iter()
            .map(|(key, item)| {
                let key = key.cast::<PyString>().ok()?.to_str().ok()?.to_owned();
                Some((key, json_value(&item, depth + 1)?))
            })
            .collect::<Option<_>>()
            .map(Value::Object)
    } else {
        None
    }
}

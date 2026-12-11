//! Traverse projected Python JSON using Protocol core's resource budget.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyList, PyString};
use stateforge_protocol_core::sfp::json_budget::JsonBudget;

use crate::errors::{ProtocolValidationError, validation_error};

#[pyfunction]
pub(crate) fn require_bounded_json(
    value: &Bound<'_, PyAny>,
    maximum_depth: usize,
    maximum_nodes: usize,
    maximum_bytes: usize,
) -> PyResult<()> {
    let mut budget = JsonBudget::new(maximum_depth, maximum_nodes, maximum_bytes);
    let mut pending = vec![(value.clone(), 0)];
    while let Some((item, depth)) = pending.pop() {
        budget.node().map_err(validation_error)?;
        if let Ok(dict) = item.cast::<PyDict>() {
            let depth = depth + 1;
            budget
                .container(depth, dict.len())
                .map_err(validation_error)?;
            let dict = dict.copy()?;
            for (key, child) in dict.iter() {
                if !key.is_instance_of::<PyString>() {
                    return Err(ProtocolValidationError::new_err(
                        "JSON keys must be strings",
                    ));
                }
                pending.push((key, depth));
                pending.push((child, depth));
            }
        } else if let Ok(list) = item.cast::<PyList>() {
            let depth = depth + 1;
            budget
                .container(depth, list.len())
                .map_err(validation_error)?;
            pending.extend(list.iter().map(|child| (child, depth)));
        } else if let Ok(text) = item.cast::<PyString>() {
            budget
                .check_minimum_bytes(text.len()?)
                .map_err(validation_error)?;
            let utf8_bytes = text
                .to_str()
                .map_err(|_| ProtocolValidationError::new_err("invalid Unicode"))?
                .len();
            budget.string(utf8_bytes).map_err(validation_error)?;
        } else if item.is_none()
            || item.is_instance_of::<PyInt>()
            || item.is_instance_of::<PyFloat>()
        {
            budget.scalar().map_err(validation_error)?;
        } else {
            return Err(ProtocolValidationError::new_err("non-JSON value"));
        }
    }
    Ok(())
}

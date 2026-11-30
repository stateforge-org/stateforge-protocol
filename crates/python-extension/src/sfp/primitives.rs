//! Python bindings for SFP scalar validation.

use pyo3::prelude::*;
use stateforge_protocol_core::sfp::primitives;
use uuid::Uuid;

use crate::errors::validation_error;

#[pyfunction]
pub(crate) fn parse_canonical_uuid4(value: &str) -> PyResult<Uuid> {
    primitives::parse_canonical_uuid4(value).map_err(validation_error)
}

/// Share UUID validation with Python recovery until that procedure is migrated.
#[pyfunction]
pub(crate) fn is_uuid4(value: Uuid) -> bool {
    primitives::is_uuid4(&value)
}

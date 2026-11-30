//! Expose the Rust implementation of SFP fingerprinting to Python.

use pyo3::prelude::*;

#[pyfunction]
pub(crate) fn sha256_fingerprint(preimage: &[u8]) -> String {
    stateforge_protocol_core::sfp::fingerprint::sha256_fingerprint(preimage)
}

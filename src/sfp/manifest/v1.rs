//! Provider manifest v1 wire types, limits, and semantic validation.

tonic::include_proto!("stateforge.sfp.manifest.v1");

#[allow(clippy::useless_borrows_in_formatting)]
mod protojson {
    use super::*;
    include!(concat!(
        env!("OUT_DIR"),
        "/stateforge.sfp.manifest.v1.serde.rs"
    ));
}

pub mod contract;
mod presentation;
mod schema_inspection;
mod structure;
pub mod validation;

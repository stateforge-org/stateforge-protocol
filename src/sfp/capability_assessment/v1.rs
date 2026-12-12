//! Capability assessment v1 wire types, limits, and semantic validation.

tonic::include_proto!("stateforge.sfp.capability_assessment.v1");

#[allow(clippy::useless_borrows_in_formatting)]
mod protojson {
    use super::*;
    include!(concat!(
        env!("OUT_DIR"),
        "/stateforge.sfp.capability_assessment.v1.serde.rs"
    ));
}

pub mod contract;
pub mod validation;

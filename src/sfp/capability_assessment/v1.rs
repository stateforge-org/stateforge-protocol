//! Capability assessment v1 wire types and normative limits.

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

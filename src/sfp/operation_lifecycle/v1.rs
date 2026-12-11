//! Operation lifecycle v1 wire types and normative limits.

tonic::include_proto!("stateforge.sfp.operation_lifecycle.v1");

#[allow(clippy::useless_borrows_in_formatting)]
mod protojson {
    use super::*;
    include!(concat!(
        env!("OUT_DIR"),
        "/stateforge.sfp.operation_lifecycle.v1.serde.rs"
    ));
}

pub mod contract;

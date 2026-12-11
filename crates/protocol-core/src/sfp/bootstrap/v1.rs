//! Bootstrap v1 wire types, limits, and semantic validation.

tonic::include_proto!("stateforge.sfp.bootstrap.v1");

pub mod contract;
pub mod validation;

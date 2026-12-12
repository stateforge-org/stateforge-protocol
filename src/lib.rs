//! StateForge Protocol (SFP) contracts for Agents and Providers.
//!
//! Wire types are generated from the `.proto` sources in `proto/`, which are
//! authoritative. Each procedure lives in `sfp::<procedure>::v1` with its
//! generated messages, its `contract` limits, and any semantic validation.
//! Shared mechanics such as canonical JSON, fingerprints, JSON budgets, and
//! schema validation live directly under [`sfp`].
//!
//! The crates whose types appear in this API are re-exported, so a consumer
//! uses the same versions without declaring them itself.

pub use {pbjson_types, prost, tonic, uuid};

pub mod sfp;

//! Python bindings for versioned SFP procedures.

pub(crate) mod bootstrap;
pub(crate) mod canonical_json;
pub(crate) mod capability_assessment;
pub(crate) mod fingerprint;
pub(crate) mod health;
pub(crate) mod json_budget;
pub(crate) mod manifest;
pub(crate) mod operation_admission;
pub(crate) mod operation_lifecycle;
pub(crate) mod primitives;
pub(crate) mod schema;
pub(crate) mod trigger_publication;

macro_rules! add_constants {
    ($module:expr, $source:ident, [$($name:ident),+ $(,)?]) => {{
        $($module.add(stringify!($name), $source::$name)?;)+
        Ok(())
    }};
}

pub(crate) use add_constants;

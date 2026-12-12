//! Bounds on JSON content carried in `google.protobuf.Struct` fields.

use std::fmt;

use pbjson_types::value::Kind;
use pbjson_types::{Struct, Value};

/// Per-procedure limits for one `Struct` tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonValueLimits {
    /// Deepest container nesting; the root object is depth 1.
    pub max_depth: usize,
    /// Most entries in one object or array.
    pub max_entries: usize,
    pub max_property_name_code_points: usize,
    pub max_string_code_points: usize,
}

/// Why a `Struct` tree falls outside its limits or outside JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonValueViolation {
    Nesting,
    Entries,
    PropertyNameLength,
    StringLength,
    /// A number is NaN or infinite, which JSON cannot represent.
    NonFiniteNumber,
    /// A value sets no kind, which JSON cannot represent.
    EmptyValue,
}

impl fmt::Display for JsonValueViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Nesting => "nesting limit exceeded",
            Self::Entries => "container limit exceeded",
            Self::PropertyNameLength => "property name limit exceeded",
            Self::StringLength => "string limit exceeded",
            Self::NonFiniteNumber => "number is not finite",
            Self::EmptyValue => "value has no kind",
        })
    }
}

impl std::error::Error for JsonValueViolation {}

/// Check every container and scalar in an object tree against `limits`.
///
/// # Errors
///
/// Returns the first [`JsonValueViolation`] found.
pub fn check_struct(root: &Struct, limits: &JsonValueLimits) -> Result<(), JsonValueViolation> {
    let mut pending: Vec<(Container<'_>, usize)> = vec![(Container::Object(root), 1)];
    while let Some((container, depth)) = pending.pop() {
        if depth > limits.max_depth {
            return Err(JsonValueViolation::Nesting);
        }
        let values: Vec<&Value> = match container {
            Container::Object(object) => {
                if object.fields.len() > limits.max_entries {
                    return Err(JsonValueViolation::Entries);
                }
                for name in object.fields.keys() {
                    if name.chars().count() > limits.max_property_name_code_points {
                        return Err(JsonValueViolation::PropertyNameLength);
                    }
                }
                object.fields.values().collect()
            }
            Container::Array(items) => {
                if items.len() > limits.max_entries {
                    return Err(JsonValueViolation::Entries);
                }
                items.iter().collect()
            }
        };
        for value in values {
            match &value.kind {
                None => return Err(JsonValueViolation::EmptyValue),
                Some(Kind::NumberValue(number)) if !number.is_finite() => {
                    return Err(JsonValueViolation::NonFiniteNumber);
                }
                Some(Kind::StringValue(text))
                    if text.chars().count() > limits.max_string_code_points =>
                {
                    return Err(JsonValueViolation::StringLength);
                }
                Some(Kind::StructValue(object)) => {
                    pending.push((Container::Object(object), depth + 1))
                }
                Some(Kind::ListValue(list)) => {
                    pending.push((Container::Array(&list.values), depth + 1))
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

enum Container<'a> {
    Object(&'a Struct),
    Array(&'a [Value]),
}

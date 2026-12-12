//! Structural rules shared by every procedure's typed message checks.
//!
//! Each check names the field it checks and returns a [`FieldError`] on
//! failure. Rejected values are never part of the error.

use std::collections::HashSet;
use std::fmt;
use std::hash::Hash;

use pbjson_types::Duration;

use crate::sfp::timestamp::Timestamp;

use crate::sfp::bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS;
use crate::sfp::endpoint_discovery::v1::contract::is_allocated_endpoint_generation;
use crate::sfp::primitives::parse_canonical_uuid4;

/// The structural rule a message field breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldRule {
    Missing,
    Length,
    Format,
    Count,
    Duplicate,
    Range,
    Unsupported,
}

impl fmt::Display for FieldRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Missing => "is required",
            Self::Length => "has an invalid length",
            Self::Format => "has an invalid format",
            Self::Count => "has an invalid number of entries",
            Self::Duplicate => "contains duplicates",
            Self::Range => "is out of range",
            Self::Unsupported => "has an unsupported value",
        })
    }
}

/// A named message field broke a structural rule.
///
/// Every procedure error converts from this, so checks compose with `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldError {
    pub field: &'static str,
    pub rule: FieldRule,
}

impl fmt::Display for FieldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.rule)
    }
}

impl std::error::Error for FieldError {}

pub(crate) type Check = Result<(), FieldError>;

pub(crate) fn require(field: &'static str, condition: bool, rule: FieldRule) -> Check {
    if condition {
        Ok(())
    } else {
        Err(FieldError { field, rule })
    }
}

pub(crate) fn present<'a, T>(
    field: &'static str,
    value: Option<&'a T>,
) -> Result<&'a T, FieldError> {
    value.ok_or(FieldError {
        field,
        rule: FieldRule::Missing,
    })
}

/// Require a string of `minimum..=maximum` Unicode code points.
pub(crate) fn length(field: &'static str, value: &str, minimum: usize, maximum: usize) -> Check {
    require(
        field,
        (minimum..=maximum).contains(&value.chars().count()),
        FieldRule::Length,
    )
}

pub(crate) fn count(field: &'static str, entries: usize, minimum: usize, maximum: usize) -> Check {
    require(
        field,
        (minimum..=maximum).contains(&entries),
        FieldRule::Count,
    )
}

pub(crate) fn format(field: &'static str, valid: bool) -> Check {
    require(field, valid, FieldRule::Format)
}

pub(crate) fn unique<T: Eq + Hash>(
    field: &'static str,
    items: impl IntoIterator<Item = T>,
) -> Check {
    let mut seen = HashSet::new();
    require(
        field,
        items.into_iter().all(|item| seen.insert(item)),
        FieldRule::Duplicate,
    )
}

pub(crate) fn uuid(field: &'static str, value: &str) -> Check {
    format(field, parse_canonical_uuid4(value).is_ok())
}

pub(crate) fn session(field: &'static str, value: &str) -> Check {
    length(field, value, 1, MAX_SESSION_ID_CODE_POINTS)
}

pub(crate) fn allocated_generation(field: &'static str, value: u64) -> Check {
    require(
        field,
        is_allocated_endpoint_generation(value),
        FieldRule::Range,
    )
}

/// Require a known, non-default value of a protobuf enum.
pub(crate) fn known<E: TryFrom<i32> + PartialEq>(
    field: &'static str,
    raw: i32,
    unspecified: E,
) -> Check {
    require(
        field,
        E::try_from(raw).is_ok_and(|value| value != unspecified),
        FieldRule::Unsupported,
    )
}

/// Require a timestamp ProtoJSON can represent: years 1 through 9999.
pub(crate) fn timestamp(field: &'static str, value: Option<&Timestamp>) -> Check {
    const MINIMUM_SECONDS: i64 = -62_135_596_800;
    const MAXIMUM_SECONDS: i64 = 253_402_300_799;
    let value = present(field, value)?;
    require(
        field,
        (MINIMUM_SECONDS..=MAXIMUM_SECONDS).contains(&value.seconds)
            && (0..1_000_000_000).contains(&value.nanos),
        FieldRule::Range,
    )
}

/// Require a non-negative duration that ProtoJSON can represent.
pub(crate) fn non_negative_duration(field: &'static str, value: &Duration) -> Check {
    const MAXIMUM_SECONDS: i64 = 315_576_000_000;
    require(
        field,
        (0..=MAXIMUM_SECONDS).contains(&value.seconds) && (0..1_000_000_000).contains(&value.nanos),
        FieldRule::Range,
    )
}

/// Require a strictly positive duration that ProtoJSON can represent.
pub(crate) fn positive_duration(field: &'static str, value: &Duration) -> Check {
    non_negative_duration(field, value)?;
    require(
        field,
        (value.seconds, value.nanos) != (0, 0),
        FieldRule::Range,
    )
}

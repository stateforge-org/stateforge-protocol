//! Scalar semantics shared by SFP procedures.

use std::fmt;

use uuid::{Uuid, Variant, Version};

/// UUID version required for SFP identities.
pub const CANONICAL_UUID_VERSION: u8 = Version::Random as u8;

/// A string does not represent a canonical SFP UUIDv4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCanonicalUuid4;

impl fmt::Display for InvalidCanonicalUuid4 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("value must be a canonical UUIDv4")
    }
}

impl std::error::Error for InvalidCanonicalUuid4 {}

/// Check the variant and version of a UUID whose text has already been parsed.
pub fn is_uuid4(identifier: &Uuid) -> bool {
    identifier.get_variant() == Variant::RFC4122
        && identifier.get_version() == Some(Version::Random)
}

/// Parse a lowercase, hyphenated SFP UUIDv4 without normalizing its input.
///
/// # Errors
///
/// Returns [`InvalidCanonicalUuid4`] for malformed or noncanonical values.
pub fn parse_canonical_uuid4(value: &str) -> Result<Uuid, InvalidCanonicalUuid4> {
    let identifier = Uuid::try_parse(value).map_err(|_| InvalidCanonicalUuid4)?;
    if is_uuid4(&identifier)
        && identifier
            .hyphenated()
            .encode_lower(&mut Uuid::encode_buffer())
            == value
    {
        Ok(identifier)
    } else {
        Err(InvalidCanonicalUuid4)
    }
}

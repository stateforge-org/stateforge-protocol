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

/// Whether `value` is a lowercase name segment such as `stateforge` or `x86_64`.
pub fn is_lower_token(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

/// Whether `value` is a dotted namespace with at least two segments, such as
/// `stateforge.git`.
pub fn is_dotted_identifier(value: &str) -> bool {
    (3..=255).contains(&value.len()) && is_dotted(value, 2)
}

/// Whether `value` is a versioned identifier such as
/// `stateforge.git/reference.resolve@1`.
pub fn is_versioned_identifier(value: &str) -> bool {
    let Some((name, version)) = value.rsplit_once('@') else {
        return false;
    };
    let Some((namespace, local)) = name.split_once('/') else {
        return false;
    };
    (3..=255).contains(&value.len())
        && is_dotted(namespace, 2)
        && is_dotted(local, 1)
        && is_positive_decimal(version)
}

/// Whether `value` is an SFP SHA-256 digest: `sha256:` and 64 lowercase hex digits.
pub fn is_sha256_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

/// Whether `value` is a Semantic Versioning 2.0.0 version of 5 to 128 bytes.
pub fn is_semantic_version(value: &str) -> bool {
    if !(5..=128).contains(&value.len()) {
        return false;
    }
    let (rest, build) = match value.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (value, None),
    };
    let (core, prerelease) = match rest.split_once('-') {
        Some((core, prerelease)) => (core, Some(prerelease)),
        None => (rest, None),
    };
    let core_valid = core.split('.').count() == 3 && core.split('.').all(is_unprefixed_number);
    let prerelease_valid = prerelease.is_none_or(|identifiers| {
        identifiers.split('.').all(|identifier| {
            is_unprefixed_number(identifier)
                || (!identifier.is_empty()
                    && identifier
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                    && identifier.bytes().any(|byte| !byte.is_ascii_digit()))
        })
    });
    let build_valid = build.is_none_or(|identifiers| {
        identifiers.split('.').all(|identifier| {
            !identifier.is_empty()
                && identifier
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    });
    core_valid && prerelease_valid && build_valid
}

/// Whether `value` is a non-empty RFC 6901 JSON pointer of at most 2048 code points.
pub fn is_json_pointer(value: &str) -> bool {
    value.starts_with('/')
        && value.chars().count() <= 2048
        && value
            .split('~')
            .skip(1)
            .all(|escaped| escaped.starts_with(['0', '1']))
}

fn is_dotted(value: &str, minimum_segments: usize) -> bool {
    value.split('.').count() >= minimum_segments && value.split('.').all(is_lower_token)
}

fn is_positive_decimal(value: &str) -> bool {
    value.starts_with(|first: char| ('1'..='9').contains(&first))
        && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_unprefixed_number(value: &str) -> bool {
    value == "0" || is_positive_decimal(value)
}

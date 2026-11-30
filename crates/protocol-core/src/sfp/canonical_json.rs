//! RFC 8785 canonical encoding for SFP fingerprint preimages.

use std::error::Error;
use std::fmt;
use std::io::{self, Write};

use serde_json::Value;

const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;
// Guard recursive traversal, including cyclic inputs from language bindings.
// Versioned procedure limits remain separate.
const MAX_VALUE_DEPTH: usize = 256;

/// Why a value could not be encoded as an SFP preimage.
#[derive(Debug, PartialEq, Eq)]
pub enum CanonicalJsonError {
    /// The value cannot be represented interoperably.
    InvalidValue,
    /// The output would exceed the caller's byte budget.
    OutputLimit,
}

impl fmt::Display for CanonicalJsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidValue => "value is not interoperable JSON",
            Self::OutputLimit => "canonical JSON output exceeds the byte limit",
        })
    }
}

impl Error for CanonicalJsonError {}

/// Encode a JSON value using RFC 8785 and the existing SFP safe-integer range.
///
/// # Errors
///
/// Returns [`CanonicalJsonError::InvalidValue`] for an unsafe integer or
/// excessive nesting, or [`CanonicalJsonError::OutputLimit`] if the canonical
/// byte length exceeds the optional maximum.
pub fn to_vec(value: &Value, maximum_bytes: Option<usize>) -> Result<Vec<u8>, CanonicalJsonError> {
    encode(maximum_bytes, |encoder| write_value(encoder, value))
}

/// Encode one value from a language adapter without materializing a Rust JSON tree.
///
/// The callback must write exactly one value and propagate any encoder error.
///
/// # Errors
///
/// Returns the callback's error if the value cannot be encoded.
pub fn encode(
    maximum_bytes: Option<usize>,
    write_value: impl FnOnce(&mut Encoder) -> Result<(), CanonicalJsonError>,
) -> Result<Vec<u8>, CanonicalJsonError> {
    let mut encoder = Encoder {
        output: Output {
            bytes: Vec::new(),
            maximum_bytes: maximum_bytes.unwrap_or(usize::MAX),
        },
        depth: 0,
    };
    write_value(&mut encoder)?;
    Ok(encoder.output.bytes)
}

fn write_value(encoder: &mut Encoder, value: &Value) -> Result<(), CanonicalJsonError> {
    match value {
        Value::Null => encoder.null(),
        Value::Bool(value) => encoder.boolean(*value),
        Value::Number(number) if number.is_f64() => {
            encoder.float(number.as_f64().ok_or(CanonicalJsonError::InvalidValue)?)
        }
        Value::Number(number) => {
            encoder.integer(number.as_i64().ok_or(CanonicalJsonError::InvalidValue)?)
        }
        Value::String(text) => encoder.string(text),
        Value::Array(items) => encoder.array(items, write_value),
        Value::Object(fields) => encoder.object(fields.iter().map(Ok), write_value),
    }
}

/// Incrementally encode a canonical JSON value into a caller-bounded buffer.
///
/// Write methods return an error for unrepresentable input or if appending
/// output would exceed the byte limit. Each container callback writes one value.
pub struct Encoder {
    output: Output,
    depth: usize,
}

impl Encoder {
    /// Write a JSON null.
    pub fn null(&mut self) -> Result<(), CanonicalJsonError> {
        self.output.append(b"null")
    }

    /// Write a JSON boolean.
    pub fn boolean(&mut self, value: bool) -> Result<(), CanonicalJsonError> {
        self.output.append(if value { b"true" } else { b"false" })
    }

    /// Write an integer in the SFP safe-integer range.
    pub fn integer(&mut self, value: i64) -> Result<(), CanonicalJsonError> {
        if !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&value) {
            return Err(CanonicalJsonError::InvalidValue);
        }
        self.output.append(value.to_string().as_bytes())
    }

    /// Write a finite binary64 value in ECMAScript notation.
    pub fn float(&mut self, value: f64) -> Result<(), CanonicalJsonError> {
        if !value.is_finite() {
            return Err(CanonicalJsonError::InvalidValue);
        }
        let mut buffer = ryu_js::Buffer::new();
        let text = if value == 0.0 {
            "0"
        } else {
            buffer.format_finite(value)
        };
        self.output.append(text.as_bytes())
    }

    /// Write a UTF-8 JSON string without escaping non-ASCII characters.
    pub fn string(&mut self, text: &str) -> Result<(), CanonicalJsonError> {
        // Only the bounded writer can cause string serialization to fail.
        serde_json::to_writer(&mut self.output, text).map_err(|_| CanonicalJsonError::OutputLimit)
    }

    /// Write an array, visiting items in their original order.
    pub fn array<T>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        write_item: impl Fn(&mut Self, T) -> Result<(), CanonicalJsonError>,
    ) -> Result<(), CanonicalJsonError> {
        self.container(|encoder| {
            encoder.output.append(b"[")?;
            for (index, item) in items.into_iter().enumerate() {
                if index != 0 {
                    encoder.output.append(b",")?;
                }
                write_item(encoder, item)?;
            }
            encoder.output.append(b"]")
        })
    }

    /// Write an object with unique keys, sorted by their raw UTF-16 code units.
    pub fn object<K: AsRef<str>, V>(
        &mut self,
        fields: impl IntoIterator<Item = Result<(K, V), CanonicalJsonError>>,
        write_value: impl Fn(&mut Self, V) -> Result<(), CanonicalJsonError>,
    ) -> Result<(), CanonicalJsonError> {
        self.container(|encoder| {
            encoder.output.append(b"{")?;
            let mut fields = fields.into_iter().collect::<Result<Vec<_>, _>>()?;
            fields.sort_unstable_by(|(left, _), (right, _)| {
                left.as_ref()
                    .encode_utf16()
                    .cmp(right.as_ref().encode_utf16())
            });
            for (index, (key, value)) in fields.into_iter().enumerate() {
                if index != 0 {
                    encoder.output.append(b",")?;
                }
                encoder.string(key.as_ref())?;
                encoder.output.append(b":")?;
                write_value(encoder, value)?;
            }
            encoder.output.append(b"}")
        })
    }

    fn container(
        &mut self,
        write: impl FnOnce(&mut Self) -> Result<(), CanonicalJsonError>,
    ) -> Result<(), CanonicalJsonError> {
        if self.depth >= MAX_VALUE_DEPTH {
            return Err(CanonicalJsonError::InvalidValue);
        }
        self.depth += 1;
        let result = write(self);
        self.depth -= 1;
        result
    }
}

struct Output {
    bytes: Vec<u8>,
    maximum_bytes: usize,
}

impl Output {
    fn append(&mut self, bytes: &[u8]) -> Result<(), CanonicalJsonError> {
        if bytes.len() > self.maximum_bytes - self.bytes.len() {
            return Err(CanonicalJsonError::OutputLimit);
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.append(bytes).map_err(io::Error::other)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

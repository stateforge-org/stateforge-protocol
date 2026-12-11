//! Offline Draft 2020-12 validation against Protocol's packaged definitions.

use std::error::Error;
use std::fmt;
use std::io;

use jsonschema::{Retrieve, Uri, Validator};
use serde_json::{Value, json};

/// Why a packaged JSON Schema definition could not be compiled.
#[derive(Debug, PartialEq, Eq)]
pub enum SchemaError {
    /// The packaged document is not JSON or has no definition map.
    InvalidDocument,
    /// The definition is not present in the packaged document.
    MissingDefinition,
    /// The definition cannot be compiled using local resources.
    InvalidDefinition,
}

impl fmt::Display for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidDocument => "invalid packaged JSON Schema document",
            Self::MissingDefinition => "unknown packaged JSON Schema definition",
            Self::InvalidDefinition => "invalid packaged JSON Schema definition",
        })
    }
}

impl Error for SchemaError {}

/// A compiled validator for one definition in a Protocol schema document.
pub struct SchemaValidator(Validator);

impl SchemaValidator {
    /// Compile a named definition and resolve references within its document.
    ///
    /// Format annotations are not assertions. External references are not
    /// loaded from the network or filesystem.
    ///
    /// # Errors
    ///
    /// Returns a [`SchemaError`] if the document or selected definition is invalid.
    pub fn compile(document: &str, definition: &str) -> Result<Self, SchemaError> {
        let document: Value =
            serde_json::from_str(document).map_err(|_| SchemaError::InvalidDocument)?;
        let definitions = document
            .get("$defs")
            .and_then(Value::as_object)
            .ok_or(SchemaError::InvalidDocument)?;
        if !definitions.contains_key(definition) {
            return Err(SchemaError::MissingDefinition);
        }
        let pointer_token = definition.replace('~', "~0").replace('/', "~1");
        let schema = json!({ "$ref": format!("#/$defs/{pointer_token}"), "$defs": definitions });
        jsonschema::draft202012::options()
            .should_validate_formats(false)
            .with_retriever(NoExternalResources)
            .build(&schema)
            .map(Self)
            .map_err(|_| SchemaError::InvalidDefinition)
    }

    /// Return the first violated keyword without returning the rejected input.
    pub fn first_violation(&self, instance: &Value) -> Option<String> {
        self.0
            .validate(instance)
            .err()
            .map(|error| error.kind().keyword().to_owned())
    }

    /// Return whether the JSON instance satisfies the compiled definition.
    pub fn is_valid(&self, instance: &Value) -> bool {
        self.0.is_valid(instance)
    }
}

struct NoExternalResources;

impl Retrieve for NoExternalResources {
    fn retrieve(&self, _: &Uri<String>) -> Result<Value, Box<dyn Error + Send + Sync>> {
        Err(io::Error::other("external schema retrieval is disabled").into())
    }
}

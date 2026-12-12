//! Validation of JSON content against a schema a Provider declared.
//!
//! Operation inputs and results and trigger payloads are checked against the
//! JSON Schemas in the accepted manifest. Those schemas have already passed
//! `manifest::v1::validation::validate_schema`, so compilation here is offline:
//! formats are annotations and nothing is retrieved.

use std::error::Error;
use std::fmt;
use std::io;

use jsonschema::{Retrieve, Uri, Validator};
use pbjson_types::Struct;
use serde_json::Value;

/// A compiled Provider-declared JSON Schema.
pub struct DeclaredSchema(Validator);

/// A declared schema could not be compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDeclaredSchema;

impl fmt::Display for InvalidDeclaredSchema {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("declared schema cannot be compiled")
    }
}

impl Error for InvalidDeclaredSchema {}

/// Content does not satisfy its declared schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredSchemaViolation {
    /// The violated JSON Schema keyword, such as `required`.
    pub keyword: String,
}

impl fmt::Display for DeclaredSchemaViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "violates the declared {} constraint",
            self.keyword
        )
    }
}

impl Error for DeclaredSchemaViolation {}

impl DeclaredSchema {
    /// Compile a declared schema carried as a `google.protobuf.Struct`.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidDeclaredSchema`] if the schema does not compile.
    pub fn compile(schema: &Struct) -> Result<Self, InvalidDeclaredSchema> {
        let schema = serde_json::to_value(schema).map_err(|_| InvalidDeclaredSchema)?;
        jsonschema::draft202012::options()
            .should_validate_formats(false)
            .with_retriever(NoRetrieval)
            .build(&schema)
            .map(Self)
            .map_err(|_| InvalidDeclaredSchema)
    }

    /// Validate content carried as a `google.protobuf.Struct`.
    ///
    /// # Errors
    ///
    /// Returns the first violated keyword; the content itself is never echoed.
    pub fn validate(&self, content: &Struct) -> Result<(), DeclaredSchemaViolation> {
        let content = serde_json::to_value(content).map_err(|_| DeclaredSchemaViolation {
            keyword: "type".to_owned(),
        })?;
        self.validate_json(&content)
    }

    /// Validate JSON content.
    ///
    /// # Errors
    ///
    /// Returns the first violated keyword; the content itself is never echoed.
    pub fn validate_json(&self, content: &Value) -> Result<(), DeclaredSchemaViolation> {
        self.0
            .validate(content)
            .map_err(|error| DeclaredSchemaViolation {
                keyword: error.kind().keyword().to_owned(),
            })
    }
}

struct NoRetrieval;

impl Retrieve for NoRetrieval {
    fn retrieve(&self, _: &Uri<String>) -> Result<Value, Box<dyn Error + Send + Sync>> {
        Err(io::Error::other("schema retrieval is disabled").into())
    }
}

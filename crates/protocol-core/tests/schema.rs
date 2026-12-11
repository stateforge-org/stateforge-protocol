use std::path::Path;

use serde_json::Value;
use stateforge_protocol_core::sfp::schema::{SchemaError, SchemaValidator};

#[test]
fn packaged_manifest_schema_matches_shared_vectors() {
    let root = Path::new(env!("STATEFORGE_PROTOCOL_REPOSITORY_ROOT"));
    let source = std::fs::read_to_string(
        root.join("schemas/stateforge_protocol/sfp/manifest/v1/manifest.schema.json"),
    )
    .expect("read the packaged Manifest schema");
    let fixture =
        std::fs::read_to_string(root.join("tests/fixtures/conformance/schema-validation.json"))
            .expect("read shared schema vectors");
    let cases: Vec<Value> = serde_json::from_str(&fixture).unwrap();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let expected = case["violation"].as_str();
        let validator = SchemaValidator::compile(&source, case["definition"].as_str().unwrap())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(
            validator.first_violation(&case["value"]).as_deref(),
            expected,
            "{name}"
        );
        assert_eq!(
            validator.is_valid(&case["value"]),
            expected.is_none(),
            "{name}"
        );
    }
}

#[test]
fn schema_compile_denies_external_resources() {
    for uri in [
        "https://unused.invalid/schema",
        "file:///unused/schema.json",
    ] {
        let schema = format!(r#"{{"$defs":{{"validator":{{"$ref":"{uri}"}}}}}}"#);
        assert!(matches!(
            SchemaValidator::compile(&schema, "validator"),
            Err(SchemaError::InvalidDefinition)
        ));
    }
}

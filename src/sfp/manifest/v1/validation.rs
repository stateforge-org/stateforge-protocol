//! Semantic validation for Provider Manifest v1 exchanges.
//!
//! Manifest and presentation documents are validated as their ProtoJSON
//! projections, because the packaged schema and the revision preimages are
//! defined over that projection.

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use prost::Message;
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::contract::{
    MAX_CANONICAL_REVISION_PREIMAGE_BYTES, MAX_EMBEDDED_JSON_DEPTH, MAX_JSON_NODES,
    MAX_PRESENTATION_REVISION_PREIMAGE_BYTES, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES,
    MAX_SCHEMA_NODES, PRESENTATION_SCHEMA_VERSION,
};
use super::{GetManifestRequest, GetManifestResponse, ProviderManifest, ProviderPresentation};
use crate::sfp::canonical_json::{self, CanonicalJsonError};
use crate::sfp::fingerprint::sha256_fingerprint;
use crate::sfp::json_budget::{JsonBudgetError, require_bounded_json};
use crate::sfp::primitives::parse_canonical_uuid4;
use crate::sfp::schema::SchemaValidator;

pub const JSON_SCHEMA_DRAFT_2020_12_URI: &str = "https://json-schema.org/draft/2020-12/schema";

const SCHEMA_DOCUMENT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/schemas/stateforge_protocol/sfp/manifest/v1/manifest.schema.json"
));
const CONTRACT_NAME: &str = "P1";

/// Manifest data violates the v1 contract. Rejected values are never echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestValidationError {
    path: String,
    violation: ManifestViolation,
}

impl ManifestValidationError {
    pub(super) fn new(path: impl Into<String>, violation: ManifestViolation) -> Self {
        Self {
            path: path.into(),
            violation,
        }
    }

    /// Where in the exchange the violation was found, such as `response`.
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn violation(&self) -> &ManifestViolation {
        &self.violation
    }
}

impl fmt::Display for ManifestValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.violation)
    }
}

impl std::error::Error for ManifestValidationError {}

/// The rule a Manifest exchange violated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestViolation {
    Schema { keyword: String },
    UnknownDefinition,
    JsonBudget(JsonBudgetError),
    CanonicalPreimageLimit,
    NonInteroperableJson,
    SerializedMessageLimit,
    UnsupportedSchemaDialect,
    SchemaNodeLimit,
    UnresolvedLocalReference,
    ReferenceNotSchema,
    SecretValueAnnotations,
    InvalidProviderInstanceId,
    InvalidSchemaVersion,
    InvalidManifestRevision,
    ManifestRevisionMismatch,
    UnsupportedPresentationSchemaVersion,
    InvalidPresentationRevision,
    PresentationRevisionMismatch,
    UndeclaredOperationTarget,
    UndeclaredTriggerTarget,
    StateForgeRendererNamespace,
    ComponentDepthLimit,
    ComponentCountLimit,
    ComponentPropertiesLimit,
    DuplicateRepetitionScope,
    ExistenceConditionValue,
    EqualityConditionWithoutValue,
    RawOperationRequestBinding,
    RepetitionItemWithoutScope,
    ScopeOnNonRepetitionBinding,
    AggregateAssetLimit,
    AssetByteLimit,
    AssetDigestMismatch,
    MissingAssetReference,
    UnreferencedAsset,
    AssetMediaType,
    AssetDimensionsMismatch,
    UnsafeSvgConstruct,
    InvalidSvg,
    SvgRootViewBox,
    SvgNodeLimit,
    UnsafeSvgElement,
    UnsafeSvgAttribute,
    UnsafeSvgReference,
    InvalidPng,
}

impl fmt::Display for ManifestViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Schema { keyword } => {
                return write!(formatter, "violates {CONTRACT_NAME} {keyword} constraint");
            }
            Self::JsonBudget(error) => return error.fmt(formatter),
            Self::UnknownDefinition => "unknown packaged schema definition",
            Self::CanonicalPreimageLimit => "canonical preimage limit exceeded",
            Self::NonInteroperableJson => "non-interoperable JSON value",
            Self::SerializedMessageLimit => "serialized message exceeds the protocol limit",
            Self::UnsupportedSchemaDialect => "unsupported nested schema dialect",
            Self::SchemaNodeLimit => "schema node limit exceeded",
            Self::UnresolvedLocalReference => "unresolved local reference",
            Self::ReferenceNotSchema => "reference does not name a schema",
            Self::SecretValueAnnotations => "secret schema contains value annotations",
            Self::InvalidProviderInstanceId => "provider identity must be a canonical UUIDv4",
            Self::InvalidSchemaVersion => "manifest schema version is invalid",
            Self::InvalidManifestRevision => "manifest revision is invalid",
            Self::ManifestRevisionMismatch => "manifest revision mismatch",
            Self::UnsupportedPresentationSchemaVersion => "schema version is unsupported",
            Self::InvalidPresentationRevision => "revision is invalid",
            Self::PresentationRevisionMismatch => "revision mismatch",
            Self::UndeclaredOperationTarget => {
                "operation target does not name a declared operation"
            }
            Self::UndeclaredTriggerTarget => "trigger target does not name a declared trigger",
            Self::StateForgeRendererNamespace => {
                "renderer requirements cannot use a StateForge-owned namespace"
            }
            Self::ComponentDepthLimit => "component depth limit exceeded",
            Self::ComponentCountLimit => "component count limit exceeded",
            Self::ComponentPropertiesLimit => "component properties limit exceeded",
            Self::DuplicateRepetitionScope => "repetition scopes must be unique",
            Self::ExistenceConditionValue => "existence condition cannot declare a value",
            Self::EqualityConditionWithoutValue => "equality condition requires a value",
            Self::RawOperationRequestBinding => "raw operation request values cannot be bound",
            Self::RepetitionItemWithoutScope => "repetition item binding has no active scope",
            Self::ScopeOnNonRepetitionBinding => "only repetition item bindings may name a scope",
            Self::AggregateAssetLimit => "aggregate asset limit exceeded",
            Self::AssetByteLimit => "asset byte limit exceeded",
            Self::AssetDigestMismatch => "asset digest mismatch",
            Self::MissingAssetReference => "asset reference is missing",
            Self::UnreferencedAsset => "unreferenced asset is not permitted",
            Self::AssetMediaType => "asset media type is not permitted",
            Self::AssetDimensionsMismatch => "asset dimensions do not match content",
            Self::UnsafeSvgConstruct => "unsafe SVG construct",
            Self::InvalidSvg => "invalid SVG content",
            Self::SvgRootViewBox => "SVG requires a root viewBox",
            Self::SvgNodeLimit => "SVG node limit exceeded",
            Self::UnsafeSvgElement => "unsafe SVG element",
            Self::UnsafeSvgAttribute => "unsafe SVG attribute",
            Self::UnsafeSvgReference => "unsafe SVG reference",
            Self::InvalidPng => "invalid PNG content",
        };
        formatter.write_str(message)
    }
}

/// Runtime budgets that may be tighter than, but never exceed, the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManifestValidationLimits {
    max_json_nodes: usize,
    max_schema_nodes: usize,
}

/// A requested budget lies outside the interoperable contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidManifestLimits;

impl fmt::Display for InvalidManifestLimits {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "max_json_nodes must be from 1 through {MAX_JSON_NODES} and \
             max_schema_nodes from 1 through {MAX_SCHEMA_NODES}"
        )
    }
}

impl std::error::Error for InvalidManifestLimits {}

impl ManifestValidationLimits {
    /// # Errors
    ///
    /// Returns [`InvalidManifestLimits`] if either budget is zero or above its
    /// contract maximum.
    pub fn new(
        max_json_nodes: usize,
        max_schema_nodes: usize,
    ) -> Result<Self, InvalidManifestLimits> {
        if (1..=MAX_JSON_NODES).contains(&max_json_nodes)
            && (1..=MAX_SCHEMA_NODES).contains(&max_schema_nodes)
        {
            Ok(Self {
                max_json_nodes,
                max_schema_nodes,
            })
        } else {
            Err(InvalidManifestLimits)
        }
    }

    pub fn max_json_nodes(&self) -> usize {
        self.max_json_nodes
    }

    pub fn max_schema_nodes(&self) -> usize {
        self.max_schema_nodes
    }
}

impl Default for ManifestValidationLimits {
    fn default() -> Self {
        Self {
            max_json_nodes: MAX_JSON_NODES,
            max_schema_nodes: MAX_SCHEMA_NODES,
        }
    }
}

/// Identity of one accepted operational manifest, suitable as a cache key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ManifestRevisionKey {
    pub provider_instance_id: Uuid,
    pub schema_version: u32,
    pub revision: String,
}

/// Identity of one accepted presentation bound to an operational manifest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PresentationRevisionKey {
    pub provider_instance_id: Uuid,
    pub manifest_revision: String,
    pub schema_version: u32,
    pub revision: String,
}

/// How the optional presentation in a Manifest response was handled.
///
/// A presentation never makes the operational manifest invalid; anything other
/// than `Accepted` means renderers fall back to schema-derived rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentationOutcome {
    Absent,
    Unsupported,
    Invalid,
    Accepted {
        key: PresentationRevisionKey,
        document: Vec<u8>,
    },
}

/// A validated operational manifest and its independently judged presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedManifestExchange {
    pub manifest_key: ManifestRevisionKey,
    /// Canonical RFC 8785 bytes of the manifest's ProtoJSON projection.
    pub manifest_document: Vec<u8>,
    pub presentation: PresentationOutcome,
}

/// Validate a Manifest request's size and packaged structure.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] at path `request`.
pub fn validate_manifest_request(
    request: &GetManifestRequest,
) -> Result<(), ManifestValidationError> {
    if request.encoded_len() > MAX_REQUEST_BYTES {
        return Err(ManifestValidationError::new(
            "request",
            ManifestViolation::SerializedMessageLimit,
        ));
    }
    validate_structure(
        &project(request, "request")?,
        "getManifestRequest",
        "request",
    )
}

/// Validate a value against one definition of the packaged Manifest schema.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] at `path` naming the violated keyword.
pub fn validate_structure(
    value: &Value,
    definition: &str,
    path: &str,
) -> Result<(), ManifestValidationError> {
    let validator = definitions()
        .get(definition)
        .ok_or_else(|| ManifestValidationError::new(path, ManifestViolation::UnknownDefinition))?;
    match validator.first_violation(value) {
        None => Ok(()),
        Some(keyword) => Err(ManifestValidationError::new(
            path,
            ManifestViolation::Schema { keyword },
        )),
    }
}

/// Validate one embedded JSON Schema document.
///
/// The schema must be a bounded Draft 2020-12 object whose references stay
/// local and whose secret (`writeOnly`) instances carry no value annotations.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] at `path`.
pub fn validate_schema(
    document: &Value,
    path: &str,
    limits: &ManifestValidationLimits,
) -> Result<(), ManifestValidationError> {
    bounded_json(document, path, MAX_EMBEDDED_JSON_DEPTH, limits)?;
    canonical_bytes(document)?;
    validate_structure(document, "schemaDocument", path)?;
    super::schema_inspection::inspect_schema(document, path, limits.max_schema_nodes)
}

/// Validate a complete operational manifest and return its canonical bytes.
///
/// # Errors
///
/// Returns the first [`ManifestValidationError`] in the manifest.
pub fn validate_manifest_document(
    manifest: &ProviderManifest,
    limits: &ManifestValidationLimits,
) -> Result<Vec<u8>, ManifestValidationError> {
    validate_manifest_value(&project(manifest, "manifest")?, limits)
}

/// Return the revision of a manifest declared by one Provider instance.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] for an invalid identity, schema
/// version, or a preimage beyond the contract limit.
pub fn compute_manifest_revision(
    manifest: &ProviderManifest,
    manifest_schema_version: u32,
    provider_instance_id: &str,
) -> Result<String, ManifestValidationError> {
    manifest_revision(
        &project(manifest, "manifest")?,
        manifest_schema_version,
        provider_instance_id,
    )
}

/// Return the revision of a presentation bound to one manifest revision.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] for an invalid identity, manifest
/// revision, or a preimage beyond the contract limit.
pub fn compute_presentation_revision(
    presentation: &ProviderPresentation,
    manifest_revision: &str,
    provider_instance_id: &str,
) -> Result<String, ManifestValidationError> {
    presentation_revision(
        &project(presentation, "presentation")?,
        manifest_revision,
        provider_instance_id,
    )
}

/// Validate a presentation overlay against the manifest it decorates.
///
/// # Errors
///
/// Returns the first [`ManifestValidationError`] in the presentation.
pub fn validate_presentation_document(
    presentation: &ProviderPresentation,
    manifest: &ProviderManifest,
    limits: &ManifestValidationLimits,
) -> Result<Vec<u8>, ManifestValidationError> {
    let document = project(presentation, "presentation")?;
    require_presentation_structure(&document, limits)?;
    super::presentation::validate_semantics(presentation, manifest)?;
    canonical_presentation_bytes(&document)
}

/// Validate a Manifest response and independently judge its presentation.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] when the operational manifest is
/// invalid. Presentation problems are reported through
/// [`PresentationOutcome`] instead.
pub fn validate_manifest_exchange(
    response: &GetManifestResponse,
    limits: &ManifestValidationLimits,
) -> Result<ValidatedManifestExchange, ManifestValidationError> {
    if response.encoded_len() > MAX_RESPONSE_BYTES {
        return Err(ManifestValidationError::new(
            "response",
            ManifestViolation::SerializedMessageLimit,
        ));
    }
    let projected = project(response, "response")?;
    require_bounded_json(
        &projected,
        MAX_EMBEDDED_JSON_DEPTH + 6,
        limits.max_json_nodes,
        MAX_RESPONSE_BYTES * 2,
    )
    .map_err(|error| {
        ManifestValidationError::new("response", ManifestViolation::JsonBudget(error))
    })?;
    let operational: serde_json::Map<String, Value> = [
        "providerInstanceId",
        "endpointGeneration",
        "manifestSchemaVersion",
        "manifestRevision",
        "manifest",
        "sessionId",
    ]
    .into_iter()
    .filter_map(|key| Some((key.to_owned(), projected.get(key)?.clone())))
    .collect();
    validate_structure(
        &Value::Object(operational),
        "getManifestResponse",
        "response",
    )?;

    let manifest = &projected["manifest"];
    let manifest_document = validate_manifest_value(manifest, limits)?;
    let revision = manifest_revision(
        manifest,
        response.manifest_schema_version,
        &response.provider_instance_id,
    )?;
    if revision != response.manifest_revision {
        return Err(ManifestValidationError::new(
            "response",
            ManifestViolation::ManifestRevisionMismatch,
        ));
    }
    let manifest_key = validate_manifest_key(
        &response.provider_instance_id,
        response.manifest_schema_version,
        &response.manifest_revision,
    )?;
    let presentation = judge_presentation(response, &projected, limits);
    Ok(ValidatedManifestExchange {
        manifest_key,
        manifest_document,
        presentation,
    })
}

/// Validate the scalar key of an accepted manifest cache entry.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] at path `response`.
pub fn validate_manifest_key(
    provider_instance_id: &str,
    manifest_schema_version: u32,
    manifest_revision: &str,
) -> Result<ManifestRevisionKey, ManifestValidationError> {
    let reject = |violation| ManifestValidationError::new("response", violation);
    let provider_instance_id = parse_canonical_uuid4(provider_instance_id)
        .map_err(|_| reject(ManifestViolation::InvalidProviderInstanceId))?;
    if manifest_schema_version == 0 {
        return Err(reject(ManifestViolation::InvalidSchemaVersion));
    }
    if !is_revision(manifest_revision) {
        return Err(reject(ManifestViolation::InvalidManifestRevision));
    }
    Ok(ManifestRevisionKey {
        provider_instance_id,
        schema_version: manifest_schema_version,
        revision: manifest_revision.to_owned(),
    })
}

/// Validate the scalar key of an accepted presentation snapshot.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] at path `presentation`.
pub fn validate_presentation_key(
    provider_instance_id: &str,
    manifest_revision: &str,
    presentation_schema_version: u32,
    presentation_revision: &str,
) -> Result<PresentationRevisionKey, ManifestValidationError> {
    let reject = |violation| ManifestValidationError::new("presentation", violation);
    let provider_instance_id = parse_canonical_uuid4(provider_instance_id)
        .map_err(|_| reject(ManifestViolation::InvalidProviderInstanceId))?;
    if !is_revision(manifest_revision) {
        return Err(reject(ManifestViolation::InvalidManifestRevision));
    }
    if presentation_schema_version != PRESENTATION_SCHEMA_VERSION {
        return Err(reject(
            ManifestViolation::UnsupportedPresentationSchemaVersion,
        ));
    }
    if !is_revision(presentation_revision) {
        return Err(reject(ManifestViolation::InvalidPresentationRevision));
    }
    Ok(PresentationRevisionKey {
        provider_instance_id,
        manifest_revision: manifest_revision.to_owned(),
        schema_version: presentation_schema_version,
        revision: presentation_revision.to_owned(),
    })
}

/// Return the bounded RFC 8785 bytes of a manifest-sized JSON value.
///
/// # Errors
///
/// Returns a [`ManifestValidationError`] at path `manifest`.
pub fn canonical_bytes(value: &Value) -> Result<Vec<u8>, ManifestValidationError> {
    canonicalize(value, MAX_CANONICAL_REVISION_PREIMAGE_BYTES, "manifest")
}

fn canonical_presentation_bytes(value: &Value) -> Result<Vec<u8>, ManifestValidationError> {
    canonicalize(
        value,
        MAX_PRESENTATION_REVISION_PREIMAGE_BYTES,
        "presentation",
    )
}

fn canonicalize(
    value: &Value,
    maximum_bytes: usize,
    path: &str,
) -> Result<Vec<u8>, ManifestValidationError> {
    canonical_json::to_vec(value, Some(maximum_bytes)).map_err(|error| {
        ManifestValidationError::new(
            path,
            match error {
                CanonicalJsonError::OutputLimit => ManifestViolation::CanonicalPreimageLimit,
                CanonicalJsonError::InvalidValue => ManifestViolation::NonInteroperableJson,
            },
        )
    })
}

fn validate_manifest_value(
    manifest: &Value,
    limits: &ManifestValidationLimits,
) -> Result<Vec<u8>, ManifestValidationError> {
    bounded_json(manifest, "manifest", MAX_EMBEDDED_JSON_DEPTH + 4, limits)?;
    validate_structure(manifest, "providerManifest", "manifest")?;
    validate_embedded_schemas(manifest, limits)?;
    canonical_bytes(manifest)
}

fn validate_embedded_schemas(
    manifest: &Value,
    limits: &ManifestValidationLimits,
) -> Result<(), ManifestValidationError> {
    // The packaged schema has already established these shapes.
    validate_schema(
        &manifest["configurationSchema"],
        "manifest.configurationSchema",
        limits,
    )?;
    let declarations = |collection: &str| {
        manifest[collection]
            .as_object()
            .into_iter()
            .flat_map(serde_json::Map::values)
            .enumerate()
            .collect::<Vec<_>>()
    };
    for (index, declaration) in declarations("operations") {
        for field in ["inputSchema", "resultSchema"] {
            validate_schema(
                &declaration[field],
                &format!("manifest.operations[{index}].{field}"),
                limits,
            )?;
        }
    }
    for (index, declaration) in declarations("triggers") {
        validate_schema(
            &declaration["payloadSchema"],
            &format!("manifest.triggers[{index}].payloadSchema"),
            limits,
        )?;
    }
    Ok(())
}

fn manifest_revision(
    manifest: &Value,
    manifest_schema_version: u32,
    provider_instance_id: &str,
) -> Result<String, ManifestValidationError> {
    validate_structure(
        &json!(provider_instance_id),
        "instanceId",
        "providerInstanceId",
    )?;
    if manifest_schema_version == 0 {
        return Err(ManifestValidationError::new(
            "response",
            ManifestViolation::InvalidSchemaVersion,
        ));
    }
    let preimage = canonical_bytes(&json!({
        "manifest": manifest,
        "manifestSchemaVersion": manifest_schema_version,
        "providerInstanceId": provider_instance_id,
    }))?;
    Ok(sha256_fingerprint(&preimage))
}

fn presentation_revision(
    presentation: &Value,
    manifest_revision: &str,
    provider_instance_id: &str,
) -> Result<String, ManifestValidationError> {
    validate_structure(
        &json!(provider_instance_id),
        "instanceId",
        "providerInstanceId",
    )?;
    if !is_revision(manifest_revision) {
        return Err(ManifestValidationError::new(
            "presentation",
            ManifestViolation::InvalidManifestRevision,
        ));
    }
    let preimage = canonical_presentation_bytes(&json!({
        "manifestRevision": manifest_revision,
        "presentation": presentation,
        "providerInstanceId": provider_instance_id,
    }))?;
    Ok(sha256_fingerprint(&preimage))
}

fn require_presentation_structure(
    document: &Value,
    limits: &ManifestValidationLimits,
) -> Result<(), ManifestValidationError> {
    require_bounded_json(
        document,
        MAX_EMBEDDED_JSON_DEPTH + 4,
        limits.max_json_nodes,
        MAX_PRESENTATION_REVISION_PREIMAGE_BYTES,
    )
    .map_err(|error| {
        ManifestValidationError::new("presentation", ManifestViolation::JsonBudget(error))
    })?;
    validate_structure(document, "providerPresentation", "presentation")
}

fn judge_presentation(
    response: &GetManifestResponse,
    projected: &Value,
    limits: &ManifestValidationLimits,
) -> PresentationOutcome {
    let (Some(presentation), Some(revision)) = (
        response.presentation.as_ref(),
        response.presentation_revision.as_deref(),
    ) else {
        return if response.presentation.is_none() && response.presentation_revision.is_none() {
            PresentationOutcome::Absent
        } else {
            PresentationOutcome::Invalid
        };
    };
    if !is_revision(revision) || presentation.presentation_schema_version == 0 {
        return PresentationOutcome::Invalid;
    }
    if presentation.presentation_schema_version != PRESENTATION_SCHEMA_VERSION {
        return PresentationOutcome::Unsupported;
    }
    let accepted = || -> Result<PresentationOutcome, ManifestValidationError> {
        let manifest = response.manifest.as_ref().ok_or_else(|| {
            ManifestValidationError::new(
                "response",
                ManifestViolation::Schema {
                    keyword: "required".to_owned(),
                },
            )
        })?;
        let document = validate_presentation_document(presentation, manifest, limits)?;
        let expected = presentation_revision(
            &projected["presentation"],
            &response.manifest_revision,
            &response.provider_instance_id,
        )?;
        if expected != revision {
            return Err(ManifestValidationError::new(
                "presentation",
                ManifestViolation::PresentationRevisionMismatch,
            ));
        }
        let key = validate_presentation_key(
            &response.provider_instance_id,
            &response.manifest_revision,
            presentation.presentation_schema_version,
            revision,
        )?;
        Ok(PresentationOutcome::Accepted { key, document })
    };
    accepted().unwrap_or(PresentationOutcome::Invalid)
}

fn bounded_json(
    value: &Value,
    path: &str,
    maximum_depth: usize,
    limits: &ManifestValidationLimits,
) -> Result<(), ManifestValidationError> {
    require_bounded_json(
        value,
        maximum_depth,
        limits.max_json_nodes,
        MAX_CANONICAL_REVISION_PREIMAGE_BYTES,
    )
    .map_err(|error| ManifestValidationError::new(path, ManifestViolation::JsonBudget(error)))
}

fn project(message: &impl Serialize, path: &str) -> Result<Value, ManifestValidationError> {
    serde_json::to_value(message)
        .map_err(|_| ManifestValidationError::new(path, ManifestViolation::NonInteroperableJson))
}

fn is_revision(value: &str) -> bool {
    definitions()["revision"].is_valid(&json!(value))
}

fn definitions() -> &'static HashMap<String, SchemaValidator> {
    static DEFINITIONS: OnceLock<HashMap<String, SchemaValidator>> = OnceLock::new();
    DEFINITIONS.get_or_init(|| {
        let document: Value =
            serde_json::from_str(SCHEMA_DOCUMENT).expect("the packaged Manifest schema is JSON");
        document["$defs"]
            .as_object()
            .expect("the packaged Manifest schema has definitions")
            .keys()
            .map(|name| {
                let validator = SchemaValidator::compile(SCHEMA_DOCUMENT, name)
                    .expect("every packaged Manifest definition compiles");
                (name.clone(), validator)
            })
            .collect()
    })
}

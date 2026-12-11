//! Structural rules for Manifest messages, checked on the typed messages.

use std::collections::HashSet;

use super::contract::{
    MAX_COMPONENT_ASSET_BINDINGS, MAX_COMPONENT_BINDINGS, MAX_COMPONENT_CHILDREN, MAX_OPERATIONS,
    MAX_PLATFORMS, MAX_PRESENTATION_ASSET_DIMENSION, MAX_PRESENTATION_ASSETS,
    MAX_PRESENTATION_OPERATIONS, MAX_PRESENTATION_SCOPE_CODE_POINTS,
    MAX_PRESENTATION_SURFACES_PER_TARGET, MAX_PRESENTATION_TRIGGERS, MAX_RENDERER_PERMISSIONS,
    MAX_RENDERER_REQUIREMENTS, MAX_REPETITION_ITEMS, MAX_RUNTIME_REQUIREMENTS,
    MAX_SESSION_ID_CODE_POINTS, MAX_SUPPORTED_SCHEMA_VERSIONS, MAX_TRIGGERS,
    PRESENTATION_SCHEMA_VERSION,
};
use super::validation::{FieldRule, ManifestValidationError, ManifestViolation};
use super::{
    ComponentNode, ConditionOperator, DataBinding, GetManifestRequest, GetManifestResponse,
    PresentationAsset, PresentationTarget, ProviderManifest, ProviderPresentation,
    RendererRequirement,
};
use crate::sfp::primitives::{
    is_dotted_identifier, is_json_pointer, is_lower_token, is_semantic_version, is_sha256_digest,
    is_versioned_identifier, parse_canonical_uuid4,
};

/// The manifest schema version defined by this contract.
pub(super) const MANIFEST_SCHEMA_VERSION: u32 = 1;

type Check = Result<(), ManifestValidationError>;

fn require(condition: bool, field: &str, rule: FieldRule) -> Check {
    if condition {
        Ok(())
    } else {
        Err(ManifestValidationError::new(
            field,
            ManifestViolation::Field(rule),
        ))
    }
}

fn require_present<'a, T>(
    value: Option<&'a T>,
    field: &str,
) -> Result<&'a T, ManifestValidationError> {
    value.ok_or_else(|| {
        ManifestValidationError::new(field, ManifestViolation::Field(FieldRule::Missing))
    })
}

fn code_points_within(value: &str, minimum: usize, maximum: usize) -> bool {
    (minimum..=maximum).contains(&value.chars().count())
}

fn require_text(value: &str, field: &str, minimum: usize, maximum: usize) -> Check {
    require(
        code_points_within(value, minimum, maximum),
        field,
        FieldRule::Length,
    )
}

fn require_count(count: usize, field: &str, minimum: usize, maximum: usize) -> Check {
    require(
        (minimum..=maximum).contains(&count),
        field,
        FieldRule::Count,
    )
}

fn require_format(valid: bool, field: &str) -> Check {
    require(valid, field, FieldRule::Format)
}

fn require_unique<T: Eq + std::hash::Hash>(
    items: impl IntoIterator<Item = T>,
    field: &str,
) -> Check {
    let mut seen = HashSet::new();
    require(
        items.into_iter().all(|item| seen.insert(item)),
        field,
        FieldRule::Duplicate,
    )
}

fn require_uuid(value: &str, field: &str) -> Check {
    require_format(parse_canonical_uuid4(value).is_ok(), field)
}

fn require_session(value: &str, field: &str) -> Check {
    require_text(value, field, 1, MAX_SESSION_ID_CODE_POINTS)
}

pub(super) fn request(request: &GetManifestRequest) -> Check {
    require_uuid(
        &request.expected_provider_instance_id,
        "request.expectedProviderInstanceId",
    )?;
    require(
        request.expected_endpoint_generation != 0,
        "request.expectedEndpointGeneration",
        FieldRule::Range,
    )?;
    let versions = &request.supported_manifest_schema_versions;
    require_count(
        versions.len(),
        "request.supportedManifestSchemaVersions",
        1,
        MAX_SUPPORTED_SCHEMA_VERSIONS,
    )?;
    require(
        !versions.contains(&0),
        "request.supportedManifestSchemaVersions",
        FieldRule::Range,
    )?;
    require_unique(versions, "request.supportedManifestSchemaVersions")?;
    require_session(&request.expected_session_id, "request.expectedSessionId")
}

/// Check the operational envelope and return its manifest. The presentation
/// is judged separately.
pub(super) fn response(
    response: &GetManifestResponse,
) -> Result<&ProviderManifest, ManifestValidationError> {
    require_uuid(
        &response.provider_instance_id,
        "response.providerInstanceId",
    )?;
    require(
        response.endpoint_generation != 0,
        "response.endpointGeneration",
        FieldRule::Range,
    )?;
    require(
        response.manifest_schema_version == MANIFEST_SCHEMA_VERSION,
        "response.manifestSchemaVersion",
        FieldRule::Unsupported,
    )?;
    require_format(
        is_sha256_digest(&response.manifest_revision),
        "response.manifestRevision",
    )?;
    require_session(&response.session_id, "response.sessionId")?;
    let declared = require_present(response.manifest.as_ref(), "response.manifest")?;
    manifest(declared)?;
    Ok(declared)
}

pub(super) fn manifest(manifest: &ProviderManifest) -> Check {
    require_format(
        is_dotted_identifier(&manifest.provider_identity),
        "manifest.providerIdentity",
    )?;
    require_format(
        is_semantic_version(&manifest.implementation_version),
        "manifest.implementationVersion",
    )?;
    require_text(&manifest.display_name, "manifest.displayName", 1, 255)?;
    require_present(
        manifest.configuration_schema.as_ref(),
        "manifest.configurationSchema",
    )?;

    require_count(
        manifest.operations.len(),
        "manifest.operations",
        0,
        MAX_OPERATIONS,
    )?;
    for (identifier, operation) in &manifest.operations {
        require_format(
            is_versioned_identifier(identifier),
            "manifest.operations.key",
        )?;
        require_present(
            operation.input_schema.as_ref(),
            "manifest.operations.inputSchema",
        )?;
        require_present(
            operation.result_schema.as_ref(),
            "manifest.operations.resultSchema",
        )?;
    }

    require_count(
        manifest.runtime_requirements.len(),
        "manifest.runtimeRequirements",
        0,
        MAX_RUNTIME_REQUIREMENTS,
    )?;
    for (identifier, requirement) in &manifest.runtime_requirements {
        require_format(
            is_dotted_identifier(identifier),
            "manifest.runtimeRequirements.key",
        )?;
        require_text(
            &requirement.description,
            "manifest.runtimeRequirements.description",
            1,
            2048,
        )?;
        require_text(
            &requirement.version_constraint,
            "manifest.runtimeRequirements.versionConstraint",
            0,
            255,
        )?;
    }

    require_count(
        manifest.platforms.len(),
        "manifest.platforms",
        1,
        MAX_PLATFORMS,
    )?;
    for platform in &manifest.platforms {
        for (value, field) in [
            (
                &platform.operating_system,
                "manifest.platforms.operatingSystem",
            ),
            (&platform.architecture, "manifest.platforms.architecture"),
        ] {
            require_text(value, field, 1, 64)?;
            require_format(is_lower_token(value), field)?;
        }
    }
    require_unique(
        manifest
            .platforms
            .iter()
            .map(|platform| (&platform.operating_system, &platform.architecture)),
        "manifest.platforms",
    )?;

    require_count(
        manifest.triggers.len(),
        "manifest.triggers",
        0,
        MAX_TRIGGERS,
    )?;
    for (identifier, trigger) in &manifest.triggers {
        require_format(is_versioned_identifier(identifier), "manifest.triggers.key")?;
        require_present(
            trigger.payload_schema.as_ref(),
            "manifest.triggers.payloadSchema",
        )?;
    }
    Ok(())
}

pub(super) fn presentation(presentation: &ProviderPresentation) -> Check {
    require(
        presentation.presentation_schema_version == PRESENTATION_SCHEMA_VERSION,
        "presentation.presentationSchemaVersion",
        FieldRule::Unsupported,
    )?;
    if let Some(provider) = &presentation.provider {
        target(provider)?;
    }
    for (targets, field, maximum) in [
        (
            &presentation.operations,
            "presentation.operations",
            MAX_PRESENTATION_OPERATIONS,
        ),
        (
            &presentation.triggers,
            "presentation.triggers",
            MAX_PRESENTATION_TRIGGERS,
        ),
    ] {
        require_count(targets.len(), field, 0, maximum)?;
        for (identifier, presented) in targets {
            require_format(is_versioned_identifier(identifier), field)?;
            target(presented)?;
        }
    }

    require_count(
        presentation.assets.len(),
        "presentation.assets",
        0,
        MAX_PRESENTATION_ASSETS,
    )?;
    for (digest, presented) in &presentation.assets {
        require_format(is_sha256_digest(digest), "presentation.assets.key")?;
        asset(presented)?;
    }

    require_count(
        presentation.renderer_requirements.len(),
        "presentation.rendererRequirements",
        0,
        MAX_RENDERER_REQUIREMENTS,
    )?;
    for (namespace, requirement) in &presentation.renderer_requirements {
        require_format(
            is_dotted_identifier(namespace),
            "presentation.rendererRequirements.key",
        )?;
        renderer_requirement(requirement)?;
    }
    Ok(())
}

fn target(target: &PresentationTarget) -> Check {
    require_count(
        target.surfaces.len(),
        "presentation.surfaces",
        1,
        MAX_PRESENTATION_SURFACES_PER_TARGET,
    )?;
    for (identifier, surface) in &target.surfaces {
        require_format(
            is_versioned_identifier(identifier),
            "presentation.surfaces.key",
        )?;
        component(require_present(
            surface.root.as_ref(),
            "presentation.surfaces.root",
        )?)?;
    }
    Ok(())
}

fn component(node: &ComponentNode) -> Check {
    require_format(
        is_versioned_identifier(&node.component_identifier),
        "presentation.component.componentIdentifier",
    )?;
    require_present(
        node.properties.as_ref(),
        "presentation.component.properties",
    )?;

    require_count(
        node.bindings.len(),
        "presentation.component.bindings",
        0,
        MAX_COMPONENT_BINDINGS,
    )?;
    for (slot, bound) in &node.bindings {
        require_scope(slot, "presentation.component.bindings.key")?;
        binding(bound)?;
    }

    require_count(
        node.asset_bindings.len(),
        "presentation.component.assetBindings",
        0,
        MAX_COMPONENT_ASSET_BINDINGS,
    )?;
    for (slot, digest) in &node.asset_bindings {
        require_scope(slot, "presentation.component.assetBindings.key")?;
        require_format(
            is_sha256_digest(digest),
            "presentation.component.assetBindings",
        )?;
    }

    require_count(
        node.children.len(),
        "presentation.component.children",
        0,
        MAX_COMPONENT_CHILDREN,
    )?;
    for child in &node.children {
        component(child)?;
    }
    if let Some(fallback) = &node.fallback {
        component(fallback)?;
    }
    if let Some(condition) = &node.condition {
        binding(require_present(
            condition.binding.as_ref(),
            "presentation.component.condition.binding",
        )?)?;
        require(
            ConditionOperator::try_from(condition.operator)
                .is_ok_and(|operator| operator != ConditionOperator::Unspecified),
            "presentation.component.condition.operator",
            FieldRule::Unsupported,
        )?;
    }
    if let Some(repeat) = &node.repeat {
        binding(require_present(
            repeat.collection.as_ref(),
            "presentation.component.repeat.collection",
        )?)?;
        require_scope(
            &repeat.item_scope,
            "presentation.component.repeat.itemScope",
        )?;
        require(
            (1..=MAX_REPETITION_ITEMS).contains(&(repeat.max_items as usize)),
            "presentation.component.repeat.maxItems",
            FieldRule::Range,
        )?;
    }
    Ok(())
}

fn binding(binding: &DataBinding) -> Check {
    require_format(
        is_versioned_identifier(&binding.source_identifier),
        "presentation.binding.sourceIdentifier",
    )?;
    require_format(
        binding.pointer.is_empty() || is_json_pointer(&binding.pointer),
        "presentation.binding.pointer",
    )?;
    if !binding.scope.is_empty() {
        require_scope(&binding.scope, "presentation.binding.scope")?;
    }
    Ok(())
}

fn require_scope(value: &str, field: &str) -> Check {
    require_text(value, field, 1, MAX_PRESENTATION_SCOPE_CODE_POINTS)?;
    require_format(is_lower_token(value), field)
}

fn renderer_requirement(requirement: &RendererRequirement) -> Check {
    require_format(
        is_versioned_identifier(&requirement.extension_identifier),
        "presentation.rendererRequirements.extensionIdentifier",
    )?;
    require_format(
        is_semantic_version(&requirement.extension_version),
        "presentation.rendererRequirements.extensionVersion",
    )?;
    require_format(
        is_semantic_version(&requirement.renderer_api_version),
        "presentation.rendererRequirements.rendererApiVersion",
    )?;
    require_format(
        is_sha256_digest(&requirement.artifact_digest),
        "presentation.rendererRequirements.artifactDigest",
    )?;
    require_count(
        requirement.permissions.len(),
        "presentation.rendererRequirements.permissions",
        0,
        MAX_RENDERER_PERMISSIONS,
    )?;
    for permission in &requirement.permissions {
        require_format(
            is_versioned_identifier(permission),
            "presentation.rendererRequirements.permissions",
        )?;
    }
    require_unique(
        &requirement.permissions,
        "presentation.rendererRequirements.permissions",
    )
}

fn asset(asset: &PresentationAsset) -> Check {
    require(
        !asset.content.is_empty(),
        "presentation.assets.content",
        FieldRule::Missing,
    )?;
    for (dimension, field) in [
        (asset.width, "presentation.assets.width"),
        (asset.height, "presentation.assets.height"),
    ] {
        require(
            (1..=MAX_PRESENTATION_ASSET_DIMENSION).contains(&dimension),
            field,
            FieldRule::Range,
        )?;
    }
    require_text(&asset.alt_text, "presentation.assets.altText", 1, 512)
}

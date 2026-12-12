//! Structural rules for Manifest messages, checked on the typed messages.

use super::contract::{
    MAX_COMPONENT_ASSET_BINDINGS, MAX_COMPONENT_BINDINGS, MAX_COMPONENT_CHILDREN, MAX_OPERATIONS,
    MAX_PLATFORMS, MAX_PRESENTATION_ASSET_DIMENSION, MAX_PRESENTATION_ASSETS,
    MAX_PRESENTATION_OPERATIONS, MAX_PRESENTATION_SCOPE_CODE_POINTS,
    MAX_PRESENTATION_SURFACES_PER_TARGET, MAX_PRESENTATION_TRIGGERS, MAX_RENDERER_PERMISSIONS,
    MAX_RENDERER_REQUIREMENTS, MAX_REPETITION_ITEMS, MAX_RUNTIME_REQUIREMENTS,
    MAX_SUPPORTED_SCHEMA_VERSIONS, MAX_TRIGGERS, PRESENTATION_SCHEMA_VERSION,
};
use super::validation::ManifestValidationError;
use super::{
    ComponentNode, ConditionOperator, DataBinding, GetManifestRequest, GetManifestResponse,
    PresentationAsset, PresentationTarget, ProviderManifest, ProviderPresentation,
    RendererRequirement,
};
use crate::sfp::field::{self, FieldRule};
use crate::sfp::primitives::{
    is_dotted_identifier, is_json_pointer, is_lower_token, is_semantic_version, is_sha256_digest,
    is_versioned_identifier,
};

/// The manifest schema version defined by this contract.
pub(super) const MANIFEST_SCHEMA_VERSION: u32 = 1;

type Check = Result<(), ManifestValidationError>;

pub(super) fn request(request: &GetManifestRequest) -> Check {
    field::uuid(
        "request.expectedProviderInstanceId",
        &request.expected_provider_instance_id,
    )?;
    field::require(
        "request.expectedEndpointGeneration",
        request.expected_endpoint_generation != 0,
        FieldRule::Range,
    )?;
    let versions = &request.supported_manifest_schema_versions;
    field::count(
        "request.supportedManifestSchemaVersions",
        versions.len(),
        1,
        MAX_SUPPORTED_SCHEMA_VERSIONS,
    )?;
    field::require(
        "request.supportedManifestSchemaVersions",
        !versions.contains(&0),
        FieldRule::Range,
    )?;
    field::unique("request.supportedManifestSchemaVersions", versions)?;
    field::session("request.expectedSessionId", &request.expected_session_id)?;
    Ok(())
}

/// Check the operational envelope and return its manifest. The presentation
/// is judged separately.
pub(super) fn response(
    response: &GetManifestResponse,
) -> Result<&ProviderManifest, ManifestValidationError> {
    field::uuid(
        "response.providerInstanceId",
        &response.provider_instance_id,
    )?;
    field::require(
        "response.endpointGeneration",
        response.endpoint_generation != 0,
        FieldRule::Range,
    )?;
    field::require(
        "response.manifestSchemaVersion",
        response.manifest_schema_version == MANIFEST_SCHEMA_VERSION,
        FieldRule::Unsupported,
    )?;
    field::format(
        "response.manifestRevision",
        is_sha256_digest(&response.manifest_revision),
    )?;
    field::session("response.sessionId", &response.session_id)?;
    let declared = field::present("response.manifest", response.manifest.as_ref())?;
    manifest(declared)?;
    Ok(declared)
}

pub(super) fn manifest(manifest: &ProviderManifest) -> Check {
    field::format(
        "manifest.providerIdentity",
        is_dotted_identifier(&manifest.provider_identity),
    )?;
    field::format(
        "manifest.implementationVersion",
        is_semantic_version(&manifest.implementation_version),
    )?;
    field::length("manifest.displayName", &manifest.display_name, 1, 255)?;
    field::present(
        "manifest.configurationSchema",
        manifest.configuration_schema.as_ref(),
    )?;

    field::count(
        "manifest.operations",
        manifest.operations.len(),
        0,
        MAX_OPERATIONS,
    )?;
    for (identifier, operation) in &manifest.operations {
        field::format(
            "manifest.operations.key",
            is_versioned_identifier(identifier),
        )?;
        field::present(
            "manifest.operations.inputSchema",
            operation.input_schema.as_ref(),
        )?;
        field::present(
            "manifest.operations.resultSchema",
            operation.result_schema.as_ref(),
        )?;
    }

    field::count(
        "manifest.runtimeRequirements",
        manifest.runtime_requirements.len(),
        0,
        MAX_RUNTIME_REQUIREMENTS,
    )?;
    for (identifier, requirement) in &manifest.runtime_requirements {
        field::format(
            "manifest.runtimeRequirements.key",
            is_dotted_identifier(identifier),
        )?;
        field::length(
            "manifest.runtimeRequirements.description",
            &requirement.description,
            1,
            2048,
        )?;
        field::length(
            "manifest.runtimeRequirements.versionConstraint",
            &requirement.version_constraint,
            0,
            255,
        )?;
    }

    field::count(
        "manifest.platforms",
        manifest.platforms.len(),
        1,
        MAX_PLATFORMS,
    )?;
    for platform in &manifest.platforms {
        for (value, name) in [
            (
                &platform.operating_system,
                "manifest.platforms.operatingSystem",
            ),
            (&platform.architecture, "manifest.platforms.architecture"),
        ] {
            field::length(name, value, 1, 64)?;
            field::format(name, is_lower_token(value))?;
        }
    }
    field::unique(
        "manifest.platforms",
        manifest
            .platforms
            .iter()
            .map(|platform| (&platform.operating_system, &platform.architecture)),
    )?;

    field::count(
        "manifest.triggers",
        manifest.triggers.len(),
        0,
        MAX_TRIGGERS,
    )?;
    for (identifier, trigger) in &manifest.triggers {
        field::format("manifest.triggers.key", is_versioned_identifier(identifier))?;
        field::present(
            "manifest.triggers.payloadSchema",
            trigger.payload_schema.as_ref(),
        )?;
    }
    Ok(())
}

pub(super) fn presentation(presentation: &ProviderPresentation) -> Check {
    field::require(
        "presentation.presentationSchemaVersion",
        presentation.presentation_schema_version == PRESENTATION_SCHEMA_VERSION,
        FieldRule::Unsupported,
    )?;
    if let Some(provider) = &presentation.provider {
        target(provider)?;
    }
    for (targets, name, maximum) in [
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
        field::count(name, targets.len(), 0, maximum)?;
        for (identifier, presented) in targets {
            field::format(name, is_versioned_identifier(identifier))?;
            target(presented)?;
        }
    }

    field::count(
        "presentation.assets",
        presentation.assets.len(),
        0,
        MAX_PRESENTATION_ASSETS,
    )?;
    for (digest, presented) in &presentation.assets {
        field::format("presentation.assets.key", is_sha256_digest(digest))?;
        asset(presented)?;
    }

    field::count(
        "presentation.rendererRequirements",
        presentation.renderer_requirements.len(),
        0,
        MAX_RENDERER_REQUIREMENTS,
    )?;
    for (namespace, requirement) in &presentation.renderer_requirements {
        field::format(
            "presentation.rendererRequirements.key",
            is_dotted_identifier(namespace),
        )?;
        renderer_requirement(requirement)?;
    }
    Ok(())
}

fn target(target: &PresentationTarget) -> Check {
    field::count(
        "presentation.surfaces",
        target.surfaces.len(),
        1,
        MAX_PRESENTATION_SURFACES_PER_TARGET,
    )?;
    for (identifier, surface) in &target.surfaces {
        field::format(
            "presentation.surfaces.key",
            is_versioned_identifier(identifier),
        )?;
        component(field::present(
            "presentation.surfaces.root",
            surface.root.as_ref(),
        )?)?;
    }
    Ok(())
}

fn component(node: &ComponentNode) -> Check {
    field::format(
        "presentation.component.componentIdentifier",
        is_versioned_identifier(&node.component_identifier),
    )?;
    field::present(
        "presentation.component.properties",
        node.properties.as_ref(),
    )?;

    field::count(
        "presentation.component.bindings",
        node.bindings.len(),
        0,
        MAX_COMPONENT_BINDINGS,
    )?;
    for (slot, bound) in &node.bindings {
        scope("presentation.component.bindings.key", slot)?;
        binding(bound)?;
    }

    field::count(
        "presentation.component.assetBindings",
        node.asset_bindings.len(),
        0,
        MAX_COMPONENT_ASSET_BINDINGS,
    )?;
    for (slot, digest) in &node.asset_bindings {
        scope("presentation.component.assetBindings.key", slot)?;
        field::format(
            "presentation.component.assetBindings",
            is_sha256_digest(digest),
        )?;
    }

    field::count(
        "presentation.component.children",
        node.children.len(),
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
        binding(field::present(
            "presentation.component.condition.binding",
            condition.binding.as_ref(),
        )?)?;
        field::known(
            "presentation.component.condition.operator",
            condition.operator,
            ConditionOperator::Unspecified,
        )?;
    }
    if let Some(repeat) = &node.repeat {
        binding(field::present(
            "presentation.component.repeat.collection",
            repeat.collection.as_ref(),
        )?)?;
        scope(
            "presentation.component.repeat.itemScope",
            &repeat.item_scope,
        )?;
        field::require(
            "presentation.component.repeat.maxItems",
            (1..=MAX_REPETITION_ITEMS).contains(&(repeat.max_items as usize)),
            FieldRule::Range,
        )?;
    }
    Ok(())
}

fn binding(binding: &DataBinding) -> Check {
    field::format(
        "presentation.binding.sourceIdentifier",
        is_versioned_identifier(&binding.source_identifier),
    )?;
    field::format(
        "presentation.binding.pointer",
        binding.pointer.is_empty() || is_json_pointer(&binding.pointer),
    )?;
    if !binding.scope.is_empty() {
        scope("presentation.binding.scope", &binding.scope)?;
    }
    Ok(())
}

fn scope(name: &'static str, value: &str) -> Check {
    field::length(name, value, 1, MAX_PRESENTATION_SCOPE_CODE_POINTS)?;
    Ok(field::format(name, is_lower_token(value))?)
}

fn renderer_requirement(requirement: &RendererRequirement) -> Check {
    field::format(
        "presentation.rendererRequirements.extensionIdentifier",
        is_versioned_identifier(&requirement.extension_identifier),
    )?;
    field::format(
        "presentation.rendererRequirements.extensionVersion",
        is_semantic_version(&requirement.extension_version),
    )?;
    field::format(
        "presentation.rendererRequirements.rendererApiVersion",
        is_semantic_version(&requirement.renderer_api_version),
    )?;
    field::format(
        "presentation.rendererRequirements.artifactDigest",
        is_sha256_digest(&requirement.artifact_digest),
    )?;
    field::count(
        "presentation.rendererRequirements.permissions",
        requirement.permissions.len(),
        0,
        MAX_RENDERER_PERMISSIONS,
    )?;
    for permission in &requirement.permissions {
        field::format(
            "presentation.rendererRequirements.permissions",
            is_versioned_identifier(permission),
        )?;
    }
    field::unique(
        "presentation.rendererRequirements.permissions",
        &requirement.permissions,
    )?;
    Ok(())
}

fn asset(asset: &PresentationAsset) -> Check {
    field::require(
        "presentation.assets.content",
        !asset.content.is_empty(),
        FieldRule::Missing,
    )?;
    for (dimension, name) in [
        (asset.width, "presentation.assets.width"),
        (asset.height, "presentation.assets.height"),
    ] {
        field::require(
            name,
            (1..=MAX_PRESENTATION_ASSET_DIMENSION).contains(&dimension),
            FieldRule::Range,
        )?;
    }
    field::length("presentation.assets.altText", &asset.alt_text, 1, 512)?;
    Ok(())
}

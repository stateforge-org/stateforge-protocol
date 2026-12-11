//! Semantic rules for Provider presentation overlays.

mod assets;

use std::collections::{BTreeSet, HashSet};

use super::contract::{
    MAX_COMPONENT_PROPERTIES_BYTES, MAX_PRESENTATION_ASSET_BYTES,
    MAX_PRESENTATION_ASSET_TOTAL_BYTES, MAX_PRESENTATION_COMPONENT_DEPTH,
    MAX_PRESENTATION_COMPONENTS, RAW_OPERATION_REQUEST_BINDING, REPETITION_ITEM_BINDING,
    STATEFORGE_NAMESPACE_ROOT,
};
use serde_json::{Map, Value};

use super::validation::{ManifestValidationError, ManifestViolation};
use super::{
    ComponentNode, ConditionOperator, DataBinding, ProviderManifest, ProviderPresentation,
};
use crate::sfp::canonical_json::{self, CanonicalJsonError};
use crate::sfp::fingerprint::sha256_fingerprint;

type Result<T> = std::result::Result<T, ManifestViolation>;

pub(super) fn validate_semantics(
    presentation: &ProviderPresentation,
    manifest: &ProviderManifest,
) -> std::result::Result<(), ManifestValidationError> {
    check(presentation, manifest)
        .map_err(|violation| ManifestValidationError::new("presentation", violation))
}

fn check(presentation: &ProviderPresentation, manifest: &ProviderManifest) -> Result<()> {
    if !presentation
        .operations
        .keys()
        .all(|identifier| manifest.operations.contains_key(identifier))
    {
        return Err(ManifestViolation::UndeclaredOperationTarget);
    }
    if !presentation
        .triggers
        .keys()
        .all(|identifier| manifest.triggers.contains_key(identifier))
    {
        return Err(ManifestViolation::UndeclaredTriggerTarget);
    }
    if presentation
        .renderer_requirements
        .keys()
        .any(|namespace| is_stateforge_owned(namespace))
    {
        return Err(ManifestViolation::StateForgeRendererNamespace);
    }

    let mut walk = Walk::default();
    let targets = presentation
        .provider
        .iter()
        .chain(presentation.operations.values())
        .chain(presentation.triggers.values());
    for target in targets {
        for surface in target.surfaces.values() {
            if let Some(root) = &surface.root {
                walk.component(root, &BTreeSet::new(), 1)?;
            }
        }
    }
    validate_assets(presentation, &walk.asset_references)
}

#[derive(Default)]
struct Walk<'a> {
    components: usize,
    asset_references: HashSet<&'a str>,
}

impl<'a> Walk<'a> {
    fn component(
        &mut self,
        node: &'a ComponentNode,
        scopes: &BTreeSet<&'a str>,
        depth: usize,
    ) -> Result<()> {
        if depth > MAX_PRESENTATION_COMPONENT_DEPTH {
            return Err(ManifestViolation::ComponentDepthLimit);
        }
        self.components += 1;
        if self.components > MAX_PRESENTATION_COMPONENTS {
            return Err(ManifestViolation::ComponentCountLimit);
        }
        let properties = match &node.properties {
            Some(properties) => serde_json::to_value(properties)
                .map_err(|_| ManifestViolation::NonInteroperableJson)?,
            None => Value::Object(Map::new()),
        };
        canonical_json::to_vec(&properties, Some(MAX_COMPONENT_PROPERTIES_BYTES)).map_err(
            |error| match error {
                CanonicalJsonError::OutputLimit => ManifestViolation::ComponentPropertiesLimit,
                CanonicalJsonError::InvalidValue => ManifestViolation::NonInteroperableJson,
            },
        )?;

        let mut scopes = scopes.clone();
        if let Some(repeat) = &node.repeat {
            if let Some(collection) = &repeat.collection {
                validate_binding(collection, &scopes)?;
            }
            if !scopes.insert(&repeat.item_scope) {
                return Err(ManifestViolation::DuplicateRepetitionScope);
            }
        }
        for binding in node.bindings.values() {
            validate_binding(binding, &scopes)?;
        }
        if let Some(condition) = &node.condition {
            if let Some(binding) = &condition.binding {
                validate_binding(binding, &scopes)?;
            }
            let has_value = condition.value.is_some();
            match ConditionOperator::try_from(condition.operator) {
                Ok(ConditionOperator::Exists | ConditionOperator::NotExists) if has_value => {
                    return Err(ManifestViolation::ExistenceConditionValue);
                }
                Ok(ConditionOperator::Equals | ConditionOperator::NotEquals) if !has_value => {
                    return Err(ManifestViolation::EqualityConditionWithoutValue);
                }
                _ => {}
            }
        }
        self.asset_references
            .extend(node.asset_bindings.values().map(String::as_str));
        if let Some(fallback) = &node.fallback {
            self.component(fallback, &scopes, depth + 1)?;
        }
        for child in &node.children {
            self.component(child, &scopes, depth + 1)?;
        }
        Ok(())
    }
}

fn validate_binding(binding: &DataBinding, scopes: &BTreeSet<&str>) -> Result<()> {
    if binding.source_identifier == RAW_OPERATION_REQUEST_BINDING {
        return Err(ManifestViolation::RawOperationRequestBinding);
    }
    if binding.source_identifier == REPETITION_ITEM_BINDING {
        if binding.scope.is_empty() || !scopes.contains(binding.scope.as_str()) {
            return Err(ManifestViolation::RepetitionItemWithoutScope);
        }
        return Ok(());
    }
    if !binding.scope.is_empty() {
        return Err(ManifestViolation::ScopeOnNonRepetitionBinding);
    }
    Ok(())
}

fn is_stateforge_owned(identifier: &str) -> bool {
    let namespace = identifier.split('/').next().unwrap_or_default();
    namespace == STATEFORGE_NAMESPACE_ROOT
        || namespace
            .strip_prefix(STATEFORGE_NAMESPACE_ROOT)
            .is_some_and(|rest| rest.starts_with('.'))
}

fn validate_assets(presentation: &ProviderPresentation, references: &HashSet<&str>) -> Result<()> {
    let total: usize = presentation
        .assets
        .values()
        .map(|asset| asset.content.len())
        .sum();
    if total > MAX_PRESENTATION_ASSET_TOTAL_BYTES {
        return Err(ManifestViolation::AggregateAssetLimit);
    }
    for (digest, asset) in &presentation.assets {
        if asset.content.is_empty() || asset.content.len() > MAX_PRESENTATION_ASSET_BYTES {
            return Err(ManifestViolation::AssetByteLimit);
        }
        if *digest != sha256_fingerprint(&asset.content) {
            return Err(ManifestViolation::AssetDigestMismatch);
        }
        assets::validate_content(asset)?;
    }
    if !references
        .iter()
        .all(|reference| presentation.assets.contains_key(*reference))
    {
        return Err(ManifestViolation::MissingAssetReference);
    }
    if presentation.assets.len() != references.len() {
        return Err(ManifestViolation::UnreferencedAsset);
    }
    Ok(())
}

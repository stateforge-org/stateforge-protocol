//! Provider Manifest v1 Python bindings.

#[pyo3::pymodule(submodule)]
pub(crate) mod manifest_v1 {
    use pyo3::prelude::*;
    use stateforge_protocol_core::sfp::manifest::v1::contract;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::sfp::add_constants!(
            module,
            contract,
            [
                MAX_REQUEST_BYTES,
                MAX_RESPONSE_BYTES,
                MAX_CANONICAL_REVISION_PREIMAGE_BYTES,
                MAX_PRESENTATION_REVISION_PREIMAGE_BYTES,
                MAX_EMBEDDED_JSON_DEPTH,
                MAX_JSON_NODES,
                MAX_SCHEMA_NODES,
                MAX_SUPPORTED_SCHEMA_VERSIONS,
                MAX_SCHEMA_VERSION,
                MAX_SESSION_ID_CODE_POINTS,
                MAX_OPERATIONS,
                MAX_TRIGGERS,
                MAX_RUNTIME_REQUIREMENTS,
                MAX_PLATFORMS,
                PRESENTATION_SCHEMA_VERSION,
                MAX_PRESENTATION_OPERATIONS,
                MAX_PRESENTATION_TRIGGERS,
                MAX_PRESENTATION_SURFACES_PER_TARGET,
                MAX_PRESENTATION_COMPONENTS,
                MAX_PRESENTATION_COMPONENT_DEPTH,
                MAX_COMPONENT_CHILDREN,
                MAX_COMPONENT_BINDINGS,
                MAX_COMPONENT_ASSET_BINDINGS,
                MAX_COMPONENT_PROPERTIES_BYTES,
                MAX_RENDERER_REQUIREMENTS,
                MAX_RENDERER_PERMISSIONS,
                MAX_REPETITION_ITEMS,
                MAX_PRESENTATION_ASSETS,
                MAX_PRESENTATION_ASSET_BYTES,
                MAX_PRESENTATION_ASSET_TOTAL_BYTES,
                MAX_PRESENTATION_ASSET_DIMENSION,
                MAX_PRESENTATION_PNG_DECODED_BYTES,
                MAX_PRESENTATION_POINTER_CODE_POINTS,
                MAX_PRESENTATION_SCOPE_CODE_POINTS,
                STATEFORGE_NAMESPACE_ROOT,
                REPETITION_ITEM_BINDING,
                RAW_OPERATION_REQUEST_BINDING,
                ALLOWED_PRESENTATION_MEDIA_TYPES,
            ]
        )
    }
}

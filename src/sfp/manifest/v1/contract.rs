//! Normative Provider Manifest v1 limits and vocabulary.

pub use crate::sfp::bootstrap::v1::contract::MAX_SESSION_ID_CODE_POINTS;

pub const MAX_REQUEST_BYTES: usize = 8 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

pub const MAX_CANONICAL_REVISION_PREIMAGE_BYTES: usize = 1024 * 1024;
pub const MAX_PRESENTATION_REVISION_PREIMAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_EMBEDDED_JSON_DEPTH: usize = 64;
pub const MAX_JSON_NODES: usize = 100_000;
pub const MAX_SCHEMA_NODES: usize = 25_000;

pub const MAX_SUPPORTED_SCHEMA_VERSIONS: usize = 32;
pub const MAX_SCHEMA_VERSION: u32 = u32::MAX;

pub const MAX_OPERATIONS: usize = 1_024;
pub const MAX_TRIGGERS: usize = 1_024;
pub const MAX_RUNTIME_REQUIREMENTS: usize = 1_024;
pub const MAX_PLATFORMS: usize = 256;

pub const PRESENTATION_SCHEMA_VERSION: u32 = 1;
pub const MAX_PRESENTATION_OPERATIONS: usize = MAX_OPERATIONS;
pub const MAX_PRESENTATION_TRIGGERS: usize = MAX_TRIGGERS;
pub const MAX_PRESENTATION_SURFACES_PER_TARGET: usize = 8;
pub const MAX_PRESENTATION_COMPONENTS: usize = 4_096;
pub const MAX_PRESENTATION_COMPONENT_DEPTH: usize = 16;
pub const MAX_COMPONENT_CHILDREN: usize = 256;
pub const MAX_COMPONENT_BINDINGS: usize = 64;
pub const MAX_COMPONENT_ASSET_BINDINGS: usize = 32;
pub const MAX_COMPONENT_PROPERTIES_BYTES: usize = 64 * 1024;
pub const MAX_RENDERER_REQUIREMENTS: usize = 64;
pub const MAX_RENDERER_PERMISSIONS: usize = 32;
pub const MAX_REPETITION_ITEMS: usize = 1_024;
pub const MAX_PRESENTATION_ASSETS: usize = 64;
pub const MAX_PRESENTATION_ASSET_BYTES: usize = 256 * 1024;
pub const MAX_PRESENTATION_ASSET_TOTAL_BYTES: usize = 1024 * 1024;
pub const MAX_PRESENTATION_ASSET_DIMENSION: u32 = 8_192;
pub const MAX_PRESENTATION_PNG_DECODED_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_PRESENTATION_POINTER_CODE_POINTS: usize = 2_048;
pub const MAX_PRESENTATION_SCOPE_CODE_POINTS: usize = 64;

pub const STATEFORGE_NAMESPACE_ROOT: &str = "stateforge";
pub const REPETITION_ITEM_BINDING: &str = "stateforge.binding/repetition.item@1";
pub const RAW_OPERATION_REQUEST_BINDING: &str = "stateforge.binding/operation.request.value@1";
pub const ALLOWED_PRESENTATION_MEDIA_TYPES: [&str; 2] = ["image/png", "image/svg+xml"];

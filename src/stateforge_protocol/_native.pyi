"""Typed interface to the native Protocol implementation."""

from typing import Final
from uuid import UUID

from stateforge_protocol.sfp.bootstrap.v1.bootstrap_pb2 import ProtocolVersion

PROTOBUF_UINT32_MAX: Final[int]
CANONICAL_UUID_VERSION: Final[int]

class ProtocolValidationError(ValueError): ...
class CanonicalJsonLimitError(ProtocolValidationError): ...

class SchemaValidator:
    def __init__(self, document: str, definition: str) -> None: ...
    def first_violation(self, value: object) -> str | None: ...
    def is_valid(self, value: object) -> bool: ...

def canonicalize_json(value: object, maximum_bytes: int | None) -> bytes: ...
def is_uuid4(value: UUID) -> bool: ...
def parse_canonical_uuid4(value: object) -> UUID: ...
def require_bounded_json(
    value: object, maximum_depth: int, maximum_nodes: int, maximum_bytes: int
) -> None: ...
def sha256_fingerprint(preimage: bytes) -> str: ...
def validate_protocol_version(version: ProtocolVersion) -> None: ...

class bootstrap_v1:  # noqa: N801
    MAX_REQUEST_BYTES: Final[int]
    MAX_RESPONSE_BYTES: Final[int]
    MAX_SESSION_ID_CODE_POINTS: Final[int]

class capability_assessment_v1:  # noqa: N801
    MAX_CONSTRAINTS_PER_OPERATION: Final[int]
    MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES: Final[int]
    MAX_EXECUTION_CONTEXT_JSON_DEPTH: Final[int]
    MAX_OPERATION_IDENTIFIERS: Final[int]
    MAX_REASONS_PER_OPERATION: Final[int]
    MAX_REQUEST_BYTES: Final[int]
    MAX_REQUIREMENT_FINDINGS_PER_OPERATION: Final[int]
    MAX_RESPONSE_BYTES: Final[int]
    REASON_CODE_ACCESS_DENIED: Final[str]
    REASON_CODE_INSUFFICIENT_EVIDENCE: Final[str]
    REASON_CODE_PERMISSION_UNCERTAIN: Final[str]
    REASON_CODE_REQUIREMENT_UNMET: Final[str]
    REASON_CODE_UNSUPPORTED_VENDOR_STATE: Final[str]

class health:  # noqa: N801
    MAX_DIAGNOSTIC_CODE_POINTS: Final[int]
    MAX_REQUEST_BYTES: Final[int]
    MAX_RESPONSE_BYTES: Final[int]

class manifest_v1:  # noqa: N801
    ALLOWED_PRESENTATION_MEDIA_TYPES: Final[list[str]]
    MAX_CANONICAL_REVISION_PREIMAGE_BYTES: Final[int]
    MAX_COMPONENT_ASSET_BINDINGS: Final[int]
    MAX_COMPONENT_BINDINGS: Final[int]
    MAX_COMPONENT_CHILDREN: Final[int]
    MAX_COMPONENT_PROPERTIES_BYTES: Final[int]
    MAX_EMBEDDED_JSON_DEPTH: Final[int]
    MAX_JSON_NODES: Final[int]
    MAX_OPERATIONS: Final[int]
    MAX_PLATFORMS: Final[int]
    MAX_PRESENTATION_ASSETS: Final[int]
    MAX_PRESENTATION_ASSET_BYTES: Final[int]
    MAX_PRESENTATION_ASSET_DIMENSION: Final[int]
    MAX_PRESENTATION_ASSET_TOTAL_BYTES: Final[int]
    MAX_PRESENTATION_COMPONENTS: Final[int]
    MAX_PRESENTATION_COMPONENT_DEPTH: Final[int]
    MAX_PRESENTATION_OPERATIONS: Final[int]
    MAX_PRESENTATION_PNG_DECODED_BYTES: Final[int]
    MAX_PRESENTATION_POINTER_CODE_POINTS: Final[int]
    MAX_PRESENTATION_REVISION_PREIMAGE_BYTES: Final[int]
    MAX_PRESENTATION_SCOPE_CODE_POINTS: Final[int]
    MAX_PRESENTATION_SURFACES_PER_TARGET: Final[int]
    MAX_PRESENTATION_TRIGGERS: Final[int]
    MAX_RENDERER_PERMISSIONS: Final[int]
    MAX_RENDERER_REQUIREMENTS: Final[int]
    MAX_REPETITION_ITEMS: Final[int]
    MAX_REQUEST_BYTES: Final[int]
    MAX_RESPONSE_BYTES: Final[int]
    MAX_RUNTIME_REQUIREMENTS: Final[int]
    MAX_SCHEMA_NODES: Final[int]
    MAX_SCHEMA_VERSION: Final[int]
    MAX_SESSION_ID_CODE_POINTS: Final[int]
    MAX_SUPPORTED_SCHEMA_VERSIONS: Final[int]
    MAX_TRIGGERS: Final[int]
    PRESENTATION_SCHEMA_VERSION: Final[int]
    RAW_OPERATION_REQUEST_BINDING: Final[str]
    REPETITION_ITEM_BINDING: Final[str]
    STATEFORGE_NAMESPACE_ROOT: Final[str]

class operation_admission_v1:  # noqa: N801
    MAX_ERROR_DETAIL_BYTES: Final[int]
    MAX_EXECUTION_CONTEXT_JSON_DEPTH: Final[int]
    MAX_JSON_CONTAINER_ENTRIES: Final[int]
    MAX_PAYLOAD_JSON_DEPTH: Final[int]
    MAX_REQUEST_BYTES: Final[int]
    MAX_RESPONSE_BYTES: Final[int]

class operation_lifecycle_v1:  # noqa: N801
    MAX_ERROR_DETAIL_BYTES: Final[int]
    MAX_EXPLANATION_CODE_POINTS: Final[int]
    MAX_IN_FLIGHT_RESPONSES_PER_OBSERVER: Final[int]
    MAX_OBSERVERS_PER_OPERATION: Final[int]
    MAX_PENDING_SNAPSHOTS_PER_OBSERVER: Final[int]
    MAX_REQUEST_BYTES: Final[int]
    MAX_RESPONSE_BYTES: Final[int]
    MAX_RESULT_CONTAINER_ENTRIES: Final[int]
    MAX_RESULT_JSON_DEPTH: Final[int]
    MAX_RESULT_PROPERTY_NAME_CODE_POINTS: Final[int]
    MAX_RESULT_STRING_CODE_POINTS: Final[int]
    MAX_SNAPSHOT_BYTES: Final[int]
    MAX_STALLED_DELIVERY_SECONDS: Final[int]

class trigger_publication_v1:  # noqa: N801
    MAX_CANONICAL_PAYLOAD_BYTES: Final[int]
    MAX_EXPLANATION_CODE_POINTS: Final[int]
    MAX_IN_FLIGHT_PUBLICATIONS: Final[int]
    MAX_PAYLOAD_CONTAINER_ENTRIES: Final[int]
    MAX_PAYLOAD_JSON_DEPTH: Final[int]
    MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS: Final[int]
    MAX_PAYLOAD_STRING_CODE_POINTS: Final[int]
    MAX_REQUEST_BYTES: Final[int]
    MAX_RESPONSE_BYTES: Final[int]
    MAX_RETRY_AFTER_SECONDS: Final[int]
    MAX_SESSION_ID_CODE_POINTS: Final[int]
    MAX_TRIGGER_IDENTIFIER_CODE_POINTS: Final[int]

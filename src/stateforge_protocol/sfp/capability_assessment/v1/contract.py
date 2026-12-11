"""Expose the normative SFP Capability Assessment v1 wire contract."""

from typing import Final

from stateforge_protocol._native import capability_assessment_v1 as _rust
from stateforge_protocol.sfp.capability_assessment.v1 import (
    capability_assessment_pb2,
)

SERVICE_NAME: Final = capability_assessment_pb2.DESCRIPTOR.services_by_name[
    "CapabilityAssessmentService"
].full_name

# Serialized protobuf limits enforced at the RPC boundary.
MAX_REQUEST_BYTES: Final = _rust.MAX_REQUEST_BYTES
MAX_RESPONSE_BYTES: Final = _rust.MAX_RESPONSE_BYTES

# Execution-context limits enforced before semantic assessment.
MAX_EXECUTION_CONTEXT_JSON_DEPTH: Final = (
    _rust.MAX_EXECUTION_CONTEXT_JSON_DEPTH
)
MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES: Final = (
    _rust.MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES
)

# Assessment-count limits mirrored by the packaged validation schema.
MAX_OPERATION_IDENTIFIERS: Final = _rust.MAX_OPERATION_IDENTIFIERS
MAX_REQUIREMENT_FINDINGS_PER_OPERATION: Final = (
    _rust.MAX_REQUIREMENT_FINDINGS_PER_OPERATION
)
MAX_REASONS_PER_OPERATION: Final = _rust.MAX_REASONS_PER_OPERATION
MAX_CONSTRAINTS_PER_OPERATION: Final = _rust.MAX_CONSTRAINTS_PER_OPERATION

# Canonical reusable values from the open reason-code vocabulary.
REASON_CODE_ACCESS_DENIED: Final = _rust.REASON_CODE_ACCESS_DENIED
REASON_CODE_PERMISSION_UNCERTAIN: Final = (
    _rust.REASON_CODE_PERMISSION_UNCERTAIN
)
REASON_CODE_UNSUPPORTED_VENDOR_STATE: Final = (
    _rust.REASON_CODE_UNSUPPORTED_VENDOR_STATE
)
REASON_CODE_INSUFFICIENT_EVIDENCE: Final = (
    _rust.REASON_CODE_INSUFFICIENT_EVIDENCE
)
REASON_CODE_REQUIREMENT_UNMET: Final = _rust.REASON_CODE_REQUIREMENT_UNMET

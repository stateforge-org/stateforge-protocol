"""Expose the normative SFP Operation Lifecycle v1 wire contract."""

from typing import Final

from stateforge_protocol._native import operation_lifecycle_v1 as _rust
from stateforge_protocol.sfp.operation_lifecycle.v1 import (
    operation_lifecycle_pb2,
)

SERVICE_NAME: Final = operation_lifecycle_pb2.DESCRIPTOR.services_by_name[
    "OperationLifecycleService"
].full_name

# Serialized protobuf limits enforced at the RPC boundary.
MAX_REQUEST_BYTES: Final = _rust.MAX_REQUEST_BYTES
MAX_RESPONSE_BYTES: Final = _rust.MAX_RESPONSE_BYTES
MAX_SNAPSHOT_BYTES: Final = _rust.MAX_SNAPSHOT_BYTES
MAX_ERROR_DETAIL_BYTES: Final = _rust.MAX_ERROR_DETAIL_BYTES

# Result JSON limits shared with the admitted operation contract.
MAX_RESULT_JSON_DEPTH: Final = _rust.MAX_RESULT_JSON_DEPTH
MAX_RESULT_CONTAINER_ENTRIES: Final = _rust.MAX_RESULT_CONTAINER_ENTRIES
MAX_RESULT_PROPERTY_NAME_CODE_POINTS: Final = (
    _rust.MAX_RESULT_PROPERTY_NAME_CODE_POINTS
)
MAX_RESULT_STRING_CODE_POINTS: Final = _rust.MAX_RESULT_STRING_CODE_POINTS

# Diagnostic and observer limits defined by this procedure.
MAX_EXPLANATION_CODE_POINTS: Final = _rust.MAX_EXPLANATION_CODE_POINTS
MAX_PENDING_SNAPSHOTS_PER_OBSERVER: Final = (
    _rust.MAX_PENDING_SNAPSHOTS_PER_OBSERVER
)
MAX_IN_FLIGHT_RESPONSES_PER_OBSERVER: Final = (
    _rust.MAX_IN_FLIGHT_RESPONSES_PER_OBSERVER
)
MAX_OBSERVERS_PER_OPERATION: Final = _rust.MAX_OBSERVERS_PER_OPERATION
MAX_STALLED_DELIVERY_SECONDS: Final = _rust.MAX_STALLED_DELIVERY_SECONDS

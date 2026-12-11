"""Expose the normative SFP Trigger Publication v1 wire contract."""

from typing import Final

from stateforge_protocol._native import trigger_publication_v1 as _rust
from stateforge_protocol.sfp.trigger_publication.v1 import (
    trigger_publication_pb2,
)

SERVICE_NAME: Final = trigger_publication_pb2.DESCRIPTOR.services_by_name[
    "TriggerPublicationService"
].full_name

# Serialized protobuf limits enforced at the RPC boundary.
MAX_REQUEST_BYTES: Final = _rust.MAX_REQUEST_BYTES
MAX_RESPONSE_BYTES: Final = _rust.MAX_RESPONSE_BYTES

# Canonical payload JSON limits enforced in addition to its declared schema.
MAX_CANONICAL_PAYLOAD_BYTES: Final = _rust.MAX_CANONICAL_PAYLOAD_BYTES
MAX_PAYLOAD_JSON_DEPTH: Final = _rust.MAX_PAYLOAD_JSON_DEPTH
MAX_PAYLOAD_CONTAINER_ENTRIES: Final = _rust.MAX_PAYLOAD_CONTAINER_ENTRIES
MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS: Final = (
    _rust.MAX_PAYLOAD_PROPERTY_NAME_CODE_POINTS
)
MAX_PAYLOAD_STRING_CODE_POINTS: Final = _rust.MAX_PAYLOAD_STRING_CODE_POINTS

# Identifier, diagnostic, retry, and flow-control limits.
MAX_TRIGGER_IDENTIFIER_CODE_POINTS: Final = (
    _rust.MAX_TRIGGER_IDENTIFIER_CODE_POINTS
)
MAX_SESSION_ID_CODE_POINTS: Final = _rust.MAX_SESSION_ID_CODE_POINTS
MAX_EXPLANATION_CODE_POINTS: Final = _rust.MAX_EXPLANATION_CODE_POINTS
MAX_RETRY_AFTER_SECONDS: Final = _rust.MAX_RETRY_AFTER_SECONDS
MAX_IN_FLIGHT_PUBLICATIONS: Final = _rust.MAX_IN_FLIGHT_PUBLICATIONS

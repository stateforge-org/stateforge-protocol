"""Expose the normative SFP Bootstrap v1 wire contract."""

from typing import Final

from stateforge_protocol._native import bootstrap_v1 as _rust
from stateforge_protocol.sfp.bootstrap.v1 import bootstrap_pb2

SERVICE_NAME: Final = bootstrap_pb2.DESCRIPTOR.services_by_name[
    "BootstrapService"
].full_name

# Serialized protobuf limits enforced at the RPC boundary.
MAX_REQUEST_BYTES: Final = _rust.MAX_REQUEST_BYTES
MAX_RESPONSE_BYTES: Final = _rust.MAX_RESPONSE_BYTES

# The negotiated session identifier is opaque Unicode protocol data.
MAX_SESSION_ID_CODE_POINTS: Final = _rust.MAX_SESSION_ID_CODE_POINTS

"""Typed interface to the native Protocol implementation."""

from typing import Final
from uuid import UUID

from stateforge_protocol.sfp.bootstrap.v1.bootstrap_pb2 import ProtocolVersion

PROTOBUF_UINT32_MAX: Final[int]
CANONICAL_UUID_VERSION: Final[int]

class ProtocolValidationError(ValueError): ...

def is_uuid4(value: UUID) -> bool: ...
def parse_canonical_uuid4(value: object) -> UUID: ...
def validate_protocol_version(version: ProtocolVersion) -> None: ...

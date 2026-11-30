"""Validate scalar values shared by versioned SFP procedures."""

from __future__ import annotations

from typing import Final, TypeGuard
from uuid import UUID

from stateforge_protocol import _native

PROTOBUF_UINT32_MAX: Final = _native.PROTOBUF_UINT32_MAX
CANONICAL_UUID_VERSION: Final = _native.CANONICAL_UUID_VERSION


class ProtocolScalarError(ValueError):
    """Report a scalar value outside the shared SFP contract."""


def parse_canonical_uuid4(value: object) -> UUID:
    """Parse a canonical lowercase UUIDv4 without echoing rejected data."""
    try:
        return _native.parse_canonical_uuid4(value)
    except _native.ProtocolValidationError as error:
        raise ProtocolScalarError(str(error)) from error
    except (TypeError, UnicodeEncodeError) as error:
        raise ProtocolScalarError(
            "value must be a canonical UUIDv4"
        ) from error


def is_canonical_uuid4(value: object) -> TypeGuard[str]:
    """Return whether a value is a canonical lowercase UUIDv4 string."""
    try:
        parse_canonical_uuid4(value)
    except ProtocolScalarError:
        return False
    return True

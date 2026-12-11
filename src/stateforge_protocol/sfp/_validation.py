"""Shared mechanics for versioned SFP semantic validators.

Procedure modules own their public validation APIs, error types, and domain
rules. This private module only centralizes context-independent mechanics that
would otherwise be repeated across those procedure validators.
"""

from __future__ import annotations

from collections.abc import Hashable, Sequence
from dataclasses import dataclass
from functools import lru_cache
from importlib.resources import files
from typing import Generic, TypeVar
from uuid import UUID

from google.protobuf.json_format import Error as ProtoJsonError
from google.protobuf.json_format import MessageToDict
from google.protobuf.message import Message
from google.protobuf.struct_pb2 import ListValue, Struct, Value

from stateforge_protocol import _native
from stateforge_protocol.sfp import primitives

__all__ = ["PackagedSchema", "ValidationContext"]

_ValidationError = TypeVar("_ValidationError", bound=ValueError)
_Value = TypeVar("_Value")


@dataclass(frozen=True, slots=True)
class PackagedSchema:
    """Address reusable definitions in one packaged JSON Schema resource."""

    package: str
    resource: str
    contract_name: str

    def validator(self, definition: str) -> _native.SchemaValidator:
        """Return the cached validator for one schema definition."""
        return _definition_validator(self.package, self.resource, definition)

    def is_valid(self, value: object, definition: str) -> bool:
        """Return whether one value satisfies a packaged definition."""
        return self.validator(definition).is_valid(value)


@dataclass(frozen=True, slots=True)
class ValidationContext(Generic[_ValidationError]):
    """Apply shared mechanics through one procedure-specific error surface."""

    error_type: type[_ValidationError]

    def require(self, condition: bool, message: str) -> None:
        """Require one predicate without exposing rejected protocol data."""
        if not condition:
            raise self.error_type(message)

    def require_instance(
        self,
        value: object,
        expected_type: type[_Value],
        message: str,
    ) -> _Value:
        """Return a value only when it has the required runtime type."""
        if not isinstance(value, expected_type):
            raise self.error_type(message)
        return value

    def require_equal(
        self,
        actual: object,
        expected: object,
        message: str,
    ) -> None:
        """Require semantic equality without echoing either value."""
        self.require(actual == expected, message)

    def require_canonical_uuid4(
        self,
        value: object,
        message: str,
    ) -> UUID:
        """Parse a canonical UUIDv4 and translate the shared scalar error."""
        try:
            return primitives.parse_canonical_uuid4(value)
        except primitives.ProtocolScalarError as error:
            raise self.error_type(message) from error

    def require_integer_range(
        self,
        value: object,
        *,
        minimum: int,
        maximum: int,
        message: str,
    ) -> int:
        """Return a non-boolean integer within an inclusive range."""
        if (
            isinstance(value, bool)
            or not isinstance(value, int)
            or not minimum <= value <= maximum
        ):
            raise self.error_type(message)
        return value

    def require_code_point_length(
        self,
        value: object,
        *,
        minimum: int,
        maximum: int,
        message: str,
    ) -> str:
        """Return a string whose code-point length is within bounds."""
        if not isinstance(value, str) or not minimum <= len(value) <= maximum:
            raise self.error_type(message)
        return value

    def require_unique(
        self,
        values: Sequence[Hashable],
        message: str,
    ) -> None:
        """Reject duplicate normalized values without echoing them."""
        self.require(len(values) == len(set(values)), message)

    def project_message(
        self,
        message: Message,
        path: str,
    ) -> dict[str, object]:
        """Return a complete ProtoJSON object through the bound error type."""
        try:
            projected = MessageToDict(
                message,
                always_print_fields_with_no_presence=True,
            )
        except (OverflowError, ProtoJsonError, TypeError, ValueError) as error:
            raise self.error_type(
                f"{path}: cannot produce a valid ProtoJSON projection"
            ) from error
        if not isinstance(projected, dict):
            raise self.error_type(
                f"{path}: ProtoJSON projection must be an object"
            )
        return projected

    def require_serialized_size(
        self,
        message: Message,
        *,
        maximum_bytes: int,
        path: str,
    ) -> None:
        """Require one protobuf message to fit its RPC boundary."""
        self.require(
            message.ByteSize() <= maximum_bytes,
            f"{path}: serialized message exceeds the protocol limit",
        )

    def validate_schema_definition(
        self,
        schema: PackagedSchema,
        value: object,
        definition: str,
        path: str,
    ) -> None:
        """Validate one value without echoing rejected protocol data."""
        keyword = schema.validator(definition).first_violation(value)
        if keyword is not None:
            raise self.error_type(
                f"{path}: violates {schema.contract_name} {keyword} constraint"
            )

    def validate_message_schema(
        self,
        schema: PackagedSchema,
        message: Message,
        definition: str,
        path: str,
    ) -> dict[str, object]:
        """Project and validate one protobuf message against a definition."""
        projected = self.project_message(message, path)
        self.validate_schema_definition(schema, projected, definition, path)
        return projected

    def require_bounded_json(
        self,
        value: object,
        path: str,
        *,
        maximum_depth: int,
        maximum_nodes: int,
        maximum_bytes: int,
    ) -> None:
        """Reject excessive or non-JSON content before schema processing."""
        try:
            _native.require_bounded_json(
                value, maximum_depth, maximum_nodes, maximum_bytes
            )
        except _native.ProtocolValidationError as error:
            raise self.error_type(f"{path}: {error}") from None

    def require_bounded_protojson_container(
        self,
        value: Struct | ListValue,
        *,
        maximum_depth: int,
        maximum_entries: int,
        nesting_message: str,
        container_message: str,
    ) -> None:
        """Bound breadth and depth in a protobuf JSON container."""
        pending: list[tuple[Struct | ListValue, int]] = [(value, 1)]
        while pending:
            container, depth = pending.pop()
            self.require(depth <= maximum_depth, nesting_message)
            values = (
                tuple(container.fields.values())
                if isinstance(container, Struct)
                else tuple(container.values)
            )
            self.require(len(values) <= maximum_entries, container_message)
            for child_value in values:
                child = _selected_value_container(child_value)
                if child is not None:
                    pending.append((child, depth + 1))

    def canonicalize_json(
        self,
        value: object,
        *,
        maximum_bytes: int | None,
        limit_message: str,
        invalid_message: str,
    ) -> bytes:
        """Return RFC 8785 bytes with an optional encoded-output bound."""
        try:
            return _native.canonicalize_json(value, maximum_bytes)
        except _native.CanonicalJsonLimitError:
            raise self.error_type(limit_message) from None
        except _native.ProtocolValidationError:
            raise self.error_type(invalid_message) from None


def _selected_value_container(value: Value) -> Struct | ListValue | None:
    """Return the container selected by one protobuf JSON value."""
    kind = value.WhichOneof("kind")
    if kind == "struct_value":
        return value.struct_value
    if kind == "list_value":
        return value.list_value
    return None


@lru_cache(maxsize=64)
def _definition_validator(
    package: str,
    resource: str,
    definition: str,
) -> _native.SchemaValidator:
    """Compile one packaged JSON Schema definition in Rust."""
    document = files(package).joinpath(resource).read_text(encoding="utf-8")
    return _native.SchemaValidator(document, definition)

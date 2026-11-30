"""Conformance evidence for scalar values shared by SFP procedures."""

import json
from pathlib import Path
from uuid import UUID

import pytest

from stateforge_protocol.sfp import primitives

_UUID_CASES = (
    Path(__file__).parent / "fixtures" / "conformance" / "canonical-uuid4.json"
)


@pytest.mark.parametrize(
    ("value", "accepted"), json.loads(_UUID_CASES.read_text(encoding="utf-8"))
)
def test_canonical_uuid4_conformance(value: str, accepted: bool) -> None:
    assert primitives.is_canonical_uuid4(value) is accepted
    if accepted:
        assert primitives.parse_canonical_uuid4(value) == UUID(value)
    else:
        with pytest.raises(primitives.ProtocolScalarError):
            primitives.parse_canonical_uuid4(value)


@pytest.mark.parametrize("value", [None, 1, b"abc", "\ud800"])
def test_rejects_non_wire_text_values(value: object) -> None:
    with pytest.raises(
        primitives.ProtocolScalarError,
        match="canonical UUIDv4",
    ):
        primitives.parse_canonical_uuid4(value)
    assert not primitives.is_canonical_uuid4(value)

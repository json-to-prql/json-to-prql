"""What every parser shares: the context, and the checks on raw decoded values."""

import json
from collections.abc import Sequence
from dataclasses import dataclass, field
from typing import Final, TypeGuard

from .._errors import Path, Report
from .._policy.settings import Settings
from .._utils import identifier, number


class _Missing:
    """The value of a key that is not there. `None` is JSON `null`, so it cannot play this role."""

    def __repr__(self) -> str:
        return "MISSING"


MISSING: Final = _Missing()

Record = dict[str, object]


@dataclass(slots=True)
class Joins:
    count: int = 0


@dataclass(slots=True)
class Context:
    report: Report
    settings: Settings
    let_names: frozenset[str] = frozenset()
    """Every `let` name of the document, to catch a table that would silently resolve to one."""
    visible_lets: frozenset[str] = frozenset()
    """The `let` names a `ref` may point to at the current position."""
    joins: Joins = field(default_factory=Joins)


def is_record(value: object) -> TypeGuard[Record]:
    """A JSON object: a `dict` whose keys are all strings."""
    return isinstance(value, dict) and all(isinstance(key, str) for key in value)


def is_array(value: object) -> TypeGuard[Sequence[object]]:
    """A JSON array: a `list` or a `tuple`."""
    return isinstance(value, (list, tuple))


def describe(value: object) -> str:
    if value is None:
        return "null"
    if value is MISSING:
        return "nothing"
    if isinstance(value, bool):
        return "a boolean"
    if number.is_number(value):
        return "a number"
    if isinstance(value, str):
        return "a string"
    if is_array(value):
        return "an array"
    if is_record(value):
        return "an object"
    return f"a value that is not JSON ({type(value).__name__})"


def show(value: object) -> str:
    """A value inside a message: a string between quotes, anything else described."""
    return json.dumps(value, ensure_ascii=False) if isinstance(value, str) else describe(value)


def shape(
    context: Context,
    value: Record,
    path: Path,
    allowed: Sequence[str],
    required: Sequence[str] = (),
) -> bool:
    """Checks the keys of an object.

    Reports unknown keys (at the key) and missing required keys (at the object). Returns False
    when a required key is missing.
    """
    for key in value:
        if key not in allowed:
            context.report.add("invalid_document", (*path, key), f'Unknown key "{key}"')
    complete = True
    for key in required:
        if key not in value:
            context.report.add("invalid_document", path, f'Missing required key "{key}"')
            complete = False
    return complete


def list_at(context: Context, value: object, path: Path) -> Sequence[object] | None:
    """A non-empty array, or None after reporting."""
    if not is_array(value):
        context.report.add("invalid_document", path, f"Expected an array, found {describe(value)}")
        return None
    if len(value) == 0:
        context.report.add("invalid_document", path, "Expected at least one item")
        return None
    return value


def name_at(context: Context, value: object, path: Path) -> str | None:
    """A single identifier segment (alias, `let` name, column of `using`), or None."""
    if not isinstance(value, str):
        context.report.add("invalid_document", path, f"Expected a string, found {describe(value)}")
        return None
    if not identifier.is_valid(value):
        context.report.add("invalid_identifier", path, f'"{value}" cannot be used as a name')
        return None
    return value


def column_at(
    context: Context, value: object, path: Path, root: str = "this"
) -> tuple[str, ...] | None:
    """A column reference such as "salary" or "e.salary", split on dots.

    A column without a relation is prefixed with `root` (`this`, or `that` for the right side of
    a join).
    """
    if not isinstance(value, str):
        context.report.add("invalid_document", path, f"Expected a string, found {describe(value)}")
        return None
    segments = value.split(".")
    if not all(identifier.is_valid(segment) for segment in segments):
        context.report.add("invalid_identifier", path, f'"{value}" is not a valid column reference')
        return None
    return (root, *segments) if len(segments) == 1 else tuple(segments)

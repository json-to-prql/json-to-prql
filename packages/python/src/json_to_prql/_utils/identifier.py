"""Identifiers: which names can be written safely, and how."""

import re
from collections.abc import Sequence

from .._generated.internals import FORBIDDEN_NAMES, KEYWORDS, RESERVED_NAMES
from . import text

_SIMPLE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
_UNSAFE = re.compile("[`\\\\\u0000-\u001f\u007f\u0085\u2028\u2029]")
_INTERPOLATION_UNSAFE = re.compile('["{}]')

_KEYWORDS = frozenset(KEYWORDS)
_FORBIDDEN = frozenset(FORBIDDEN_NAMES)
_RESERVED = frozenset(RESERVED_NAMES)


def is_valid(segment: str) -> bool:
    """A segment the emitter can write safely (possibly between backticks)."""
    return (
        segment != ""
        and _UNSAFE.search(segment) is None
        and not text.has_lone_surrogate(segment)
        and segment not in _FORBIDDEN
    )


def is_interpolable(segment: str) -> bool:
    """A segment that can also be written inside an f-string."""
    return _INTERPOLATION_UNSAFE.search(segment) is None


def is_reserved(name: str) -> bool:
    """A name the PRQL standard library owns: unusable for a bare table or a `let`."""
    return name in _RESERVED


def quote(segment: str) -> str:
    if _SIMPLE.fullmatch(segment) and segment not in _KEYWORDS:
        return segment
    return f"`{segment}`"


def path(segments: Sequence[str]) -> str:
    return ".".join(quote(segment) for segment in segments)

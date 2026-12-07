"""The back-end options after validation, in the shape the parser and the rewriter use."""

from collections.abc import Sequence
from dataclasses import dataclass

from .._ast import Condition

DEFAULT_MAX_DEPTH = 64


@dataclass(frozen=True, slots=True)
class AllowedSource:
    path: tuple[str, ...]
    columns: tuple[str, ...] | None = None


@dataclass(frozen=True, slots=True)
class RequiredFilter:
    path: tuple[str, ...]
    condition: Condition


@dataclass(frozen=True, slots=True)
class Settings:
    target: str | None = None
    comments: bool = False
    allowed_sources: tuple[AllowedSource, ...] | None = None
    required_filters: tuple[RequiredFilter, ...] = ()
    allowed_functions: frozenset[str] | None = None
    max_take: int | None = None
    clamp_take: bool = False
    default_take: int | None = None
    max_depth: int = DEFAULT_MAX_DEPTH
    max_joins: int | None = None
    allow_raw_prql: bool = False
    allow_inline_data: bool = False
    allow_backslashes: bool = False


def trusted() -> Settings:
    """Used to read the conditions of the policy itself, which the back end wrote and trusts."""
    return Settings(allow_raw_prql=True, allow_inline_data=True, allow_backslashes=True)


def is_same_table(a: Sequence[str], b: Sequence[str]) -> bool:
    """Tables are compared segment by segment and exactly."""
    return tuple(a) == tuple(b)

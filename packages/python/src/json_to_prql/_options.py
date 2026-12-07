"""The shape of the options, for type checkers. Defined by `spec/v1/policy.schema.json`."""

from collections.abc import Mapping, Sequence
from typing import Any, TypedDict


class _Table(TypedDict):
    table: str


class _QualifiedTable(_Table, total=False):
    schema: str
    database: str


class AllowedSource(_QualifiedTable, total=False):
    """A table a document may read; with `columns`, the only columns it exposes."""

    columns: Sequence[str]


class RequiredFilter(_QualifiedTable):
    """A condition added after every occurrence of a table."""

    filter: Mapping[str, Any]
    """A condition of the format, such as `{"field": ..., "operator": ..., "value": ...}`."""


class Policy(TypedDict, total=False):
    """The limits a back end puts on documents."""

    allowed_sources: Sequence[str | AllowedSource]
    required_filters: Sequence[RequiredFilter]
    allowed_functions: Sequence[str]
    max_take: int
    clamp_take: bool
    default_take: int
    max_depth: int
    max_joins: int
    allow_raw_prql: bool
    allow_inline_data: bool
    allow_backslashes: bool


class Options(TypedDict, total=False):
    """The options of `to_prql` and `validate`. They come from the back end, never the document."""

    target: str
    comments: bool
    policy: Policy

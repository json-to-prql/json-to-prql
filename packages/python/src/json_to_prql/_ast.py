"""The internal representation between validation and emission. Not part of the public API."""

from __future__ import annotations

from dataclasses import dataclass
from typing import TypeAlias


@dataclass(frozen=True, slots=True)
class Literal:
    value: str | int | float | bool | None


@dataclass(frozen=True, slots=True)
class ColumnRef:
    path: tuple[str, ...]


@dataclass(frozen=True, slots=True)
class Temporal:
    value: str


@dataclass(frozen=True, slots=True)
class Interval:
    value: int
    unit: str


@dataclass(frozen=True, slots=True)
class Operator:
    symbol: str
    unary: bool
    args: tuple[Expr, ...]


@dataclass(frozen=True, slots=True)
class Pipe:
    prql: str
    subject: Expr
    args: tuple[Expr, ...]


@dataclass(frozen=True, slots=True)
class Call:
    prql: str
    args: tuple[Expr, ...]


@dataclass(frozen=True, slots=True)
class Constant:
    prql: str


@dataclass(frozen=True, slots=True)
class Bare:
    text: str


@dataclass(frozen=True, slots=True)
class Branch:
    when: Condition
    then: Expr


@dataclass(frozen=True, slots=True)
class Case:
    branches: tuple[Branch, ...]
    otherwise: Expr | None = None


@dataclass(frozen=True, slots=True)
class Cast:
    expr: Expr
    to: str


@dataclass(frozen=True, slots=True)
class Concat:
    """Literal text (`str`) and columns (`ColumnRef`), in order."""

    parts: tuple[str | ColumnRef, ...]


@dataclass(frozen=True, slots=True)
class Raw:
    prql: str


Expr: TypeAlias = (
    Literal
    | ColumnRef
    | Temporal
    | Interval
    | Operator
    | Pipe
    | Call
    | Constant
    | Bare
    | Case
    | Cast
    | Concat
    | Raw
)


@dataclass(frozen=True, slots=True)
class Compare:
    left: Expr
    symbol: str
    right: Expr


@dataclass(frozen=True, slots=True)
class In:
    left: Expr
    items: tuple[Expr, ...]
    negated: bool


@dataclass(frozen=True, slots=True)
class Between:
    left: Expr
    min: Expr | None
    max: Expr | None


@dataclass(frozen=True, slots=True)
class TextMatch:
    left: Expr
    prql: str
    value: str
    insensitive: bool


@dataclass(frozen=True, slots=True)
class Logical:
    kind: str
    """`and` or `or`."""
    items: tuple[Condition, ...]


@dataclass(frozen=True, slots=True)
class Not:
    item: Condition


@dataclass(frozen=True, slots=True)
class Truth:
    """An expression used as a condition."""

    expr: Expr


Condition: TypeAlias = Compare | In | Between | TextMatch | Logical | Not | Truth


@dataclass(frozen=True, slots=True)
class Table:
    path: tuple[str, ...]
    alias: str | None = None


@dataclass(frozen=True, slots=True)
class Ref:
    name: str
    alias: str | None = None


@dataclass(frozen=True, slots=True)
class Data:
    columns: tuple[str, ...]
    rows: tuple[tuple[Expr, ...], ...]


Source: TypeAlias = Table | Ref | Data


@dataclass(frozen=True, slots=True)
class Query:
    source: Source
    transforms: tuple[Transform, ...]


Relation: TypeAlias = Table | Ref | Data | Query


@dataclass(frozen=True, slots=True)
class Column:
    expr: Expr
    alias: str | None = None


@dataclass(frozen=True, slots=True)
class Frame:
    mode: str | None = None
    """`rows`, `range`, `expanding`, `rolling`, or None for the default frame."""
    preceding: int | None = None
    following: int | None = None
    size: int | None = None


@dataclass(frozen=True, slots=True)
class Items:
    kind: str
    """`select`, `derive` or `aggregate`."""
    items: tuple[Column, ...]


@dataclass(frozen=True, slots=True)
class Filter:
    condition: Condition


@dataclass(frozen=True, slots=True)
class SortItem:
    expr: Expr
    descending: bool


@dataclass(frozen=True, slots=True)
class Sort:
    items: tuple[SortItem, ...]


@dataclass(frozen=True, slots=True)
class Take:
    take: int
    offset: int


@dataclass(frozen=True, slots=True)
class Group:
    by: tuple[Column, ...]
    pipeline: tuple[Transform, ...]


@dataclass(frozen=True, slots=True)
class Join:
    relation: Relation
    side: str
    on: tuple[str, ...] | Condition
    """The columns of `using`, or the condition of `on`."""
    alias: str | None = None


@dataclass(frozen=True, slots=True)
class Window:
    frame: Frame
    pipeline: tuple[Transform, ...]


@dataclass(frozen=True, slots=True)
class Append:
    relation: Relation
    by_name: bool


@dataclass(frozen=True, slots=True)
class SetOperation:
    kind: str
    """`union`, `intersect` or `remove`."""
    relation: Relation


@dataclass(frozen=True, slots=True)
class Distinct:
    columns: tuple[tuple[str, ...], ...] | None


Transform: TypeAlias = (
    Items | Filter | Sort | Take | Group | Join | Window | Append | SetOperation | Distinct
)


@dataclass(frozen=True, slots=True)
class Let:
    name: str
    query: Query


@dataclass(frozen=True, slots=True)
class Document:
    lets: tuple[Let, ...]
    query: Query
    name: str | None = None
    description: str | None = None

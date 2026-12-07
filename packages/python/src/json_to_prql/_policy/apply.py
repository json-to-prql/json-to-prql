"""The parts of the policy that change the query instead of rejecting it."""

from dataclasses import replace

from .._ast import (
    Append,
    Column,
    ColumnRef,
    Document,
    Filter,
    Items,
    Join,
    Let,
    Query,
    Relation,
    SetOperation,
    Table,
    Take,
    Transform,
)
from .settings import Settings, is_same_table


def _guards(settings: Settings, table: Table) -> tuple[Transform, ...]:
    """The transforms the policy puts right after a table: required filters, then columns."""
    filters: list[Transform] = [
        Filter(entry.condition)
        for entry in settings.required_filters
        if is_same_table(entry.path, table.path)
    ]
    entry = next(
        (
            entry
            for entry in settings.allowed_sources or ()
            if is_same_table(entry.path, table.path)
        ),
        None,
    )
    if entry is None or entry.columns is None:
        return tuple(filters)
    columns = tuple(Column(ColumnRef(("this", column))) for column in entry.columns)
    return (*filters, Items("select", columns))


def _guard_query(settings: Settings, query: Query) -> Query:
    transforms = tuple(_guard_transform(settings, transform) for transform in query.transforms)
    if not isinstance(query.source, Table):
        return Query(query.source, transforms)
    return Query(query.source, (*_guards(settings, query.source), *transforms))


def _guard_relation(settings: Settings, relation: Relation) -> tuple[Relation, bool]:
    """The guarded relation, and whether a table was wrapped.

    A guarded table outside the start of a pipeline becomes a subquery that carries its guards.
    """
    if isinstance(relation, Query):
        return _guard_query(settings, relation), False
    if not isinstance(relation, Table):
        return relation, False
    transforms = _guards(settings, relation)
    if len(transforms) == 0:
        return relation, False
    return Query(relation, transforms), True


def _guard_transform(settings: Settings, transform: Transform) -> Transform:
    if isinstance(transform, Join):
        relation, wrapped = _guard_relation(settings, transform.relation)
        alias = transform.alias
        # Keeps the name the document uses for the relation: without an alias, the table name.
        if alias is None and wrapped and isinstance(transform.relation, Table):
            alias = transform.relation.path[-1]
        return replace(transform, relation=relation, alias=alias)
    if isinstance(transform, (Append, SetOperation)):
        return replace(transform, relation=_guard_relation(settings, transform.relation)[0])
    return transform


def _is_growing(transform: Transform) -> bool:
    """A transform that can add rows again after a `take`."""
    if isinstance(transform, (Join, Append)):
        return True
    return isinstance(transform, SetOperation) and transform.kind == "union"


def apply_policy(document: Document, settings: Settings) -> Document:
    """Adds the guards of every table and the default `take`."""
    query = _guard_query(settings, document.query)
    # Bounded after a `take`, until a transform that can add rows again.
    paged = False
    for transform in query.transforms:
        if isinstance(transform, Take):
            paged = True
        if _is_growing(transform):
            paged = False
    if settings.default_take is not None and not paged:
        query = Query(query.source, (*query.transforms, Take(settings.default_take, 0)))
    lets = tuple(
        Let(definition.name, _guard_query(settings, definition.query))
        for definition in document.lets
    )
    return replace(document, lets=lets, query=query)

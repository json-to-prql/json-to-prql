"""Sources and relations: tables, `ref`, inline data and subqueries."""

from collections.abc import Sequence
from dataclasses import replace

from .._ast import Data, Expr, Query, Ref, Relation, Source, Table, Transform
from .._errors import Path
from .._policy import settings as policy
from .._utils import identifier
from . import transform
from .expression import literal_at
from .reader import Context, Record, describe, is_array, is_record, list_at, name_at, shape


def _table_at(context: Context, segments: tuple[str, ...], path: Path) -> tuple[str, ...] | None:
    if len(segments) == 1:
        (name,) = segments
        if identifier.is_reserved(name):
            context.report.add(
                "table_name_conflict",
                path,
                f'"{name}" is a name of the PRQL standard library; give the table a schema',
            )
            return None
        if name in context.let_names:
            context.report.add(
                "duplicate_name", path, f'"{name}" is a let; use {{ "ref": "{name}" }}'
            )
            return None
    allowed = context.settings.allowed_sources
    if allowed is not None and not any(
        policy.is_same_table(entry.path, segments) for entry in allowed
    ):
        context.report.add(
            "source_not_allowed", path, f'Table "{".".join(segments)}" is not allowed'
        )
        return None
    return segments


def _table_name_at(context: Context, value: str, path: Path) -> tuple[str, ...] | None:
    segments = tuple(value.split("."))
    if len(segments) > 3 or not all(identifier.is_valid(segment) for segment in segments):
        context.report.add("invalid_identifier", path, f'"{value}" is not a valid table name')
        return None
    return _table_at(context, segments, path)


def _table_object_at(
    context: Context, value: Record, path: Path, keys: Sequence[str]
) -> tuple[str, ...] | None:
    shape(context, value, path, keys)
    if "database" in value and "schema" not in value:
        context.report.add("invalid_document", path, '"database" needs "schema"')
        return None
    found = [
        name_at(context, value[key], (*path, key))
        for key in ("database", "schema", "table")
        if key in value
    ]
    segments = tuple(segment for segment in found if segment is not None)
    return _table_at(context, segments, path) if len(segments) == len(found) else None


def _records_at(context: Context, value: Record, path: Path) -> Source | None:
    shape(context, value, path, ["records"])
    records = list_at(context, value["records"], (*path, "records"))
    if records is None:
        return None
    columns: list[str] | None = None
    rows: list[tuple[Expr, ...]] = []
    for index, record in enumerate(records):
        at = (*path, "records", index)
        if not is_record(record) or len(record) == 0:
            context.report.add("invalid_document", at, "Expected an object with at least one key")
            continue
        # Object keys have no portable order, so the columns are sorted by code point.
        keys = sorted(record)
        if columns is None:
            columns = keys
        if keys != columns:
            context.report.add("invalid_document", at, "Every record must have the same keys")
            continue
        names = [name_at(context, key, (*at, key)) for key in keys]
        cells = [literal_at(context, record[key], (*at, key)) for key in keys]
        complete = tuple(cell for cell in cells if cell is not None)
        if None not in names and len(complete) == len(cells):
            rows.append(complete)
    if columns is None or len(rows) != len(records):
        return None
    return Data(tuple(columns), tuple(rows))


def _columns_at(context: Context, value: Record, path: Path) -> Source | None:
    if not shape(context, value, path, ["columns", "data"], ["columns", "data"]):
        return None
    raw_columns = list_at(context, value["columns"], (*path, "columns"))
    raw_rows = list_at(context, value["data"], (*path, "data"))
    if raw_columns is None or raw_rows is None:
        return None
    columns: list[str] = []
    for index, column in enumerate(raw_columns):
        at = (*path, "columns", index)
        name = name_at(context, column, at)
        if name is None:
            continue
        if name in columns:
            context.report.add("duplicate_column_name", at, f'Column "{name}" is repeated')
            continue
        columns.append(name)
    rows: list[tuple[Expr, ...]] = []
    for index, row in enumerate(raw_rows):
        at = (*path, "data", index)
        if not is_array(row) or len(row) != len(raw_columns):
            context.report.add(
                "invalid_document", at, f"Expected an array of {len(raw_columns)} value(s)"
            )
            continue
        cells = [literal_at(context, cell, (*at, position)) for position, cell in enumerate(row)]
        complete = tuple(cell for cell in cells if cell is not None)
        if len(complete) == len(cells):
            rows.append(complete)
    if len(columns) != len(raw_columns) or len(rows) != len(raw_rows):
        return None
    return Data(tuple(columns), tuple(rows))


def _with_alias(
    context: Context, source: Table | Ref | None, value: Record, path: Path
) -> Table | Ref | None:
    if "alias" not in value:
        return source
    alias = name_at(context, value["alias"], (*path, "alias"))
    return None if source is None or alias is None else replace(source, alias=alias)


def source_at(context: Context, value: object, path: Path, aliasable: bool = True) -> Source | None:
    """A source.

    `aliasable` is true for the source of a pipeline (`from e = employees`); a relation given to
    `join` or to a set operation takes no alias of its own.
    """
    if isinstance(value, str):
        table = _table_name_at(context, value, path)
        return None if table is None else Table(table)
    if not is_record(value):
        context.report.add("invalid_document", path, f"Expected a source, found {describe(value)}")
        return None
    alias = ["alias"] if aliasable else []
    source: Table | Ref | None
    if "table" in value:
        table = _table_object_at(context, value, path, ["table", "schema", "database", *alias])
        source = None if table is None else Table(table)
        return _with_alias(context, source, value, path) if aliasable else source
    if "ref" in value:
        shape(context, value, path, ["ref", *alias])
        name = name_at(context, value["ref"], (*path, "ref"))
        if name is not None and name not in context.visible_lets:
            context.report.add("unknown_ref", (*path, "ref"), f'No earlier let is named "{name}"')
            return None
        source = None if name is None else Ref(name)
        return _with_alias(context, source, value, path) if aliasable else source
    if "records" in value or "columns" in value or "data" in value:
        if not context.settings.allow_inline_data:
            context.report.add("inline_data_disabled", path, "Inline data is not enabled")
            return None
        if "records" in value:
            return _records_at(context, value, path)
        return _columns_at(context, value, path)
    context.report.add("invalid_document", path, "Unknown source")
    return None


def query_at(
    context: Context, value: Record, path: Path, extra_keys: Sequence[str] = ()
) -> Query | None:
    """`{ "source", "transforms" }`: the main query, a `let` body or a subquery."""
    complete = shape(context, value, path, ["source", "transforms", *extra_keys], ["source"])
    scope = transform.Scope()
    source = source_at(context, value["source"], (*path, "source")) if complete else None
    if isinstance(source, (Table, Ref)) and source.alias is not None:
        scope.aliases.add(source.alias)
    transforms: tuple[Transform, ...] | None = ()
    if "transforms" in value:
        transforms = transform.pipeline_at(
            context, value["transforms"], (*path, "transforms"), "root", scope, required=False
        )
    return None if source is None or transforms is None else Query(source, transforms)


def relation_at(context: Context, value: object, path: Path) -> Relation | None:
    """What `join` and the set operations receive: a table, a `ref`, inline data or a subquery."""
    if is_record(value) and "source" in value:
        return query_at(context, value, path)
    return source_at(context, value, path, aliasable=False)

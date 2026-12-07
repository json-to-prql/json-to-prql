"""Transforms and pipelines: from raw decoded values to the AST."""

from collections.abc import Callable
from dataclasses import dataclass, field

from .._ast import (
    Append,
    Column,
    ColumnRef,
    Compare,
    Condition,
    Distinct,
    Expr,
    Filter,
    Frame,
    Group,
    Items,
    Join,
    SetOperation,
    Sort,
    SortItem,
    Take,
    Transform,
    Window,
)
from .._errors import Path
from .._generated.constants import JOIN_SIDES, TRANSFORMS
from .._utils import number
from . import source
from .expression import aggregation_at, condition_at, every, expression_at
from .reader import (
    MISSING,
    Context,
    Record,
    column_at,
    describe,
    is_array,
    is_record,
    list_at,
    name_at,
    shape,
)


@dataclass(slots=True)
class Scope:
    """Relation aliases already taken in the current pipeline."""

    aliases: set[str] = field(default_factory=set)


_Parser = Callable[[Context, Record, Path, Scope], Transform | None]

_CONTEXTS = {entry.key: entry.contexts for entry in TRANSFORMS}
_PRINCIPAL_KEYS = tuple(entry.key for entry in TRANSFORMS)
_FRAME_MODES = ("rows", "range", "expanding", "rolling")


def _item_at(context: Context, value: object, path: Path, mode: str) -> Column | None:
    """One item of `select`, `group`, `derive` or `aggregate`."""
    if isinstance(value, str) and mode == "select":
        column = column_at(context, value, path)
        return None if column is None else Column(ColumnRef(column))
    if not is_record(value):
        context.report.add("invalid_document", path, f"Expected an item, found {describe(value)}")
        return None
    aggregation = mode != "select" and "type" in value
    keys = ["alias", "field", "expr", *([] if mode == "select" else ["type"])]
    shape(context, value, path, keys, [] if mode == "select" else ["alias"])
    has_field = "field" in value
    has_expr = "expr" in value

    complete = True
    if has_field and has_expr:
        context.report.add("invalid_document", path, 'Expected at most one of "field" and "expr"')
        complete = False
    elif not aggregation and not has_field and not has_expr:
        context.report.add("invalid_document", path, 'Expected "field" or "expr"')
        complete = False
    elif mode == "aggregate" and not aggregation and has_field:
        context.report.add("invalid_document", path, '"field" needs an aggregation "type"')
        complete = False
    elif mode == "select" and has_expr and "alias" not in value:
        context.report.add("invalid_document", path, 'An item with "expr" needs "alias"')
        complete = False
    alias = name_at(context, value["alias"], (*path, "alias")) if "alias" in value else None
    if not complete:
        return None

    operand: Expr | None = None
    if has_field:
        column = column_at(context, value["field"], (*path, "field"))
        operand = None if column is None else ColumnRef(column)
    elif has_expr:
        operand = expression_at(context, value["expr"], (*path, "expr"))
    expr = (
        aggregation_at(context, value["type"], operand, has_field or has_expr, path)
        if aggregation
        else operand
    )
    if expr is None or ("alias" in value and alias is None):
        return None
    return Column(expr, alias)


def _column_name(column: Column) -> str | None:
    """The name of the column an item produces, when it can be known."""
    if column.alias is not None:
        return column.alias
    return column.expr.path[-1] if isinstance(column.expr, ColumnRef) else None


def _items_at(context: Context, value: object, path: Path, mode: str) -> tuple[Column, ...] | None:
    raw = list_at(context, value, path)
    if raw is None:
        return None
    names: set[str] = set()
    items: list[Column] = []
    for index, item in enumerate(raw):
        column = _item_at(context, item, (*path, index), mode)
        if column is None:
            continue
        name = _column_name(column)
        if name is not None and name in names:
            context.report.add(
                "duplicate_column_name",
                (*path, index),
                f'Column "{name}" is produced twice; give one of them an alias',
            )
            continue
        if name is not None:
            names.add(name)
        items.append(column)
    return tuple(items) if len(items) == len(raw) else None


def _list_transform(kind: str) -> _Parser:
    def parse(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
        shape(context, value, path, [kind])
        items = _items_at(context, value[kind], (*path, kind), kind)
        return None if items is None else Items(kind, items)

    return parse


def _filter_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    shape(context, value, path, ["filter"])
    at = (*path, "filter")
    if not is_array(value["filter"]):
        condition = condition_at(context, value["filter"], at)
        return None if condition is None else Filter(condition)
    raw = list_at(context, value["filter"], at)
    if raw is None:
        return None
    found = [condition_at(context, item, (*at, index)) for index, item in enumerate(raw)]
    conditions = tuple(condition for condition in found if condition is not None)
    return Filter(every("and", conditions)) if len(conditions) == len(found) else None


def _sort_item_at(context: Context, item: object, at: Path) -> SortItem | None:
    if isinstance(item, str):
        descending = item.startswith("-")
        name = item[1:] if descending or item.startswith("+") else item
        column = column_at(context, name, at)
        return None if column is None else SortItem(ColumnRef(column), descending)
    if not is_record(item):
        context.report.add("invalid_document", at, f"Expected a sort item, found {describe(item)}")
        return None
    shape(context, item, at, ["field", "expr", "direction"])
    if ("field" in item) == ("expr" in item):
        context.report.add("invalid_document", at, 'Expected exactly one of "field" and "expr"')
        return None
    direction = item.get("direction", "asc")
    if direction != "asc" and direction != "desc":
        context.report.add("invalid_document", (*at, "direction"), 'Expected "asc" or "desc"')
        return None
    expr: Expr | None
    if "field" in item:
        column = column_at(context, item["field"], (*at, "field"))
        expr = None if column is None else ColumnRef(column)
    else:
        expr = expression_at(context, item["expr"], (*at, "expr"))
    return None if expr is None else SortItem(expr, direction == "desc")


def _sort_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    shape(context, value, path, ["sort"])
    raw = list_at(context, value["sort"], (*path, "sort"))
    if raw is None:
        return None
    found = [_sort_item_at(context, item, (*path, "sort", index)) for index, item in enumerate(raw)]
    items = tuple(item for item in found if item is not None)
    return Sort(items) if len(items) == len(found) else None


def _take_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    shape(context, value, path, ["take", "offset"])
    raw_take = value["take"]
    raw_offset = value.get("offset", 0)
    take = int(raw_take) if number.is_integer(raw_take) and raw_take >= 1 else None
    offset = int(raw_offset) if number.is_integer(raw_offset) and raw_offset >= 0 else None
    if take is None:
        context.report.add("invalid_document", (*path, "take"), "Expected an integer of at least 1")
    if offset is None:
        context.report.add(
            "invalid_document", (*path, "offset"), "Expected an integer of at least 0"
        )
    if take is None or offset is None:
        return None
    if take + offset > number.MAX_SAFE_INTEGER:
        context.report.add("invalid_document", path, '"offset" plus "take" is too large')
        return None
    max_take = context.settings.max_take
    if max_take is not None and take > max_take:
        if not context.settings.clamp_take:
            context.report.add(
                "take_exceeds_limit", (*path, "take"), f'"take" cannot exceed {max_take}'
            )
            return None
        take = max_take
    return Take(take, offset)


def _group_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    shape(context, value, path, ["group", "aggregate", "transforms"])
    by = _items_at(context, value["group"], (*path, "group"), "select")
    if ("aggregate" in value) == ("transforms" in value):
        context.report.add(
            "invalid_document", path, 'Expected exactly one of "aggregate" and "transforms"'
        )
        return None
    if "aggregate" in value:
        items = _items_at(context, value["aggregate"], (*path, "aggregate"), "aggregate")
        keys = {_column_name(column) for column in by or ()}
        repeated = False
        for index, item in enumerate(items or ()):
            name = _column_name(item)
            if name is None or name not in keys:
                continue
            context.report.add(
                "duplicate_column_name",
                (*path, "aggregate", index),
                f'Column "{name}" is already a key of the group',
            )
            repeated = True
        if repeated or by is None or items is None:
            return None
        return Group(by, (Items("aggregate", items),))
    pipeline = pipeline_at(context, value["transforms"], (*path, "transforms"), "group", scope)
    return None if by is None or pipeline is None else Group(by, pipeline)


def _pair_at(context: Context, pair: object, at: Path) -> Condition | None:
    if not is_record(pair):
        context.report.add(
            "invalid_document", at, f'Expected {{ "left", "right" }}, found {describe(pair)}'
        )
        return None
    if not shape(context, pair, at, ["left", "right"], ["left", "right"]):
        return None
    left = column_at(context, pair["left"], (*at, "left"), "this")
    right = column_at(context, pair["right"], (*at, "right"), "that")
    if left is None or right is None:
        return None
    return Compare(ColumnRef(left), "==", ColumnRef(right))


def _join_condition_at(
    context: Context, value: Record, path: Path
) -> tuple[str, ...] | Condition | None:
    """The columns of `using` (a tuple of names), or the condition of `on`."""
    if ("using" in value) == ("on" in value):
        context.report.add("invalid_document", path, 'Expected exactly one of "using" and "on"')
        return None
    if "using" in value:
        raw = list_at(context, value["using"], (*path, "using"))
        if raw is None:
            return None
        names = [name_at(context, item, (*path, "using", index)) for index, item in enumerate(raw)]
        using = tuple(name for name in names if name is not None)
        return using if len(using) == len(names) else None
    if not is_array(value["on"]):
        return condition_at(context, value["on"], (*path, "on"))
    raw = list_at(context, value["on"], (*path, "on"))
    if raw is None:
        return None
    found = [_pair_at(context, pair, (*path, "on", index)) for index, pair in enumerate(raw)]
    pairs = tuple(pair for pair in found if pair is not None)
    return every("and", pairs) if len(pairs) == len(found) else None


def _join_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    context.joins.count += 1
    shape(context, value, path, ["join", "alias", "side", "using", "on"])
    relation = source.relation_at(context, value["join"], (*path, "join"))
    side = value.get("side", "inner")
    valid = True
    if not isinstance(side, str) or side not in JOIN_SIDES:
        context.report.add(
            "invalid_document", (*path, "side"), f"Expected one of: {', '.join(JOIN_SIDES)}"
        )
        valid = False
    alias: str | None = None
    if "alias" in value:
        alias = name_at(context, value["alias"], (*path, "alias"))
        if alias is None:
            valid = False
        elif alias in scope.aliases:
            context.report.add(
                "duplicate_name", (*path, "alias"), f'Alias "{alias}" is already in use'
            )
            valid = False
        else:
            scope.aliases.add(alias)
    on = _join_condition_at(context, value, path)
    if relation is None or on is None or not valid or not isinstance(side, str):
        return None
    return Join(relation, side, on, alias)


def _frame_at(context: Context, value: object, path: Path) -> Frame | None:
    if not is_record(value):
        context.report.add(
            "invalid_document", path, f"Expected a frame object, found {describe(value)}"
        )
        return None
    if len(value) == 0:
        return Frame()
    mode = next(iter(value))
    if len(value) > 1 or mode not in _FRAME_MODES:
        context.report.add(
            "invalid_document",
            path,
            'Expected {} or exactly one of "rows", "range", "expanding", "rolling"',
        )
        return None
    at = (*path, mode)
    bounds = value[mode]
    if mode == "expanding":
        if bounds is True:
            return Frame(mode)
        context.report.add("invalid_document", at, "Expected true")
        return None
    if mode == "rolling":
        if number.is_integer(bounds) and bounds >= 1:
            return Frame(mode, size=int(bounds))
        context.report.add("invalid_document", at, "Expected an integer of at least 1")
        return None
    if not is_record(bounds):
        context.report.add("invalid_document", at, f"Expected an object, found {describe(bounds)}")
        return None
    valid = shape(context, bounds, at, ["preceding", "following"], ["preceding", "following"])
    limits: dict[str, int | None] = {}
    for key in ("preceding", "following"):
        bound = bounds.get(key, MISSING)
        if bound is MISSING or bound is None:
            limits[key] = None
        elif number.is_integer(bound) and bound >= 0:
            limits[key] = int(bound)
        else:
            context.report.add(
                "invalid_document", (*at, key), "Expected null or an integer of at least 0"
            )
            valid = False
    if not valid:
        return None
    return Frame(mode, preceding=limits["preceding"], following=limits["following"])


def _window_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    complete = shape(context, value, path, ["window", "transforms"], ["window", "transforms"])
    frame = _frame_at(context, value["window"], (*path, "window")) if "window" in value else None
    pipeline = (
        pipeline_at(context, value["transforms"], (*path, "transforms"), "window", scope)
        if "transforms" in value
        else None
    )
    if not complete or frame is None or pipeline is None:
        return None
    return Window(frame, pipeline)


def _append_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    shape(context, value, path, ["append", "by"])
    relation = source.relation_at(context, value["append"], (*path, "append"))
    by = value.get("by", "position")
    if by != "position" and by != "name":
        context.report.add("invalid_document", (*path, "by"), 'Expected "position" or "name"')
        return None
    return None if relation is None else Append(relation, by == "name")


def _set_operation(kind: str) -> _Parser:
    def parse(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
        shape(context, value, path, [kind])
        relation = source.relation_at(context, value[kind], (*path, kind))
        return None if relation is None else SetOperation(kind, relation)

    return parse


def _distinct_at(context: Context, value: Record, path: Path, scope: Scope) -> Transform | None:
    shape(context, value, path, ["distinct"])
    at = (*path, "distinct")
    if value["distinct"] is True:
        return Distinct(None)
    if not is_array(value["distinct"]):
        context.report.add("invalid_document", at, "Expected true or a list of columns")
        return None
    raw = list_at(context, value["distinct"], at)
    if raw is None:
        return None
    found = [column_at(context, item, (*at, index)) for index, item in enumerate(raw)]
    columns = tuple(column for column in found if column is not None)
    return Distinct(columns) if len(columns) == len(found) else None


_PARSERS: dict[str, _Parser] = {
    "select": _list_transform("select"),
    "derive": _list_transform("derive"),
    "aggregate": _list_transform("aggregate"),
    "filter": _filter_at,
    "sort": _sort_at,
    "take": _take_at,
    "group": _group_at,
    "join": _join_at,
    "window": _window_at,
    "append": _append_at,
    "union": _set_operation("union"),
    "intersect": _set_operation("intersect"),
    "remove": _set_operation("remove"),
    "distinct": _distinct_at,
}


def _principal_key(context: Context, value: Record, path: Path) -> str | None:
    present = [key for key in _PRINCIPAL_KEYS if key in value]
    # `group` owns `aggregate` as its shorthand; `window` and `group` own `transforms`.
    keys = [key for key in present if key != "aggregate"] if "group" in present else present
    if len(keys) == 1:
        return keys[0]
    if len(keys) == 0:
        context.report.add(
            "unknown_transform",
            path,
            f"Unknown transform: expected one of {', '.join(_PRINCIPAL_KEYS)}",
        )
    else:
        context.report.add(
            "ambiguous_transform", path, f"More than one transform: {', '.join(keys)}"
        )
    return None


def _transform_at(
    context: Context, value: object, path: Path, pipeline: str, scope: Scope
) -> Transform | None:
    if not is_record(value):
        context.report.add(
            "invalid_document", path, f"Expected a transform, found {describe(value)}"
        )
        return None
    key = _principal_key(context, value, path)
    if key is None:
        return None
    if pipeline not in _CONTEXTS[key]:
        context.report.add(
            "transform_not_allowed_here", path, f'"{key}" cannot be used inside "{pipeline}"'
        )
        return None
    return _PARSERS[key](context, value, path, scope)


def pipeline_at(
    context: Context,
    value: object,
    path: Path,
    pipeline: str,
    scope: Scope,
    required: bool = True,
) -> tuple[Transform, ...] | None:
    """The transforms of a pipeline: `root` (a query), or the inside of `group` or `window`."""
    if not is_array(value):
        context.report.add("invalid_document", path, f"Expected an array, found {describe(value)}")
        return None
    if required and len(value) == 0:
        context.report.add("invalid_document", path, "Expected at least one transform")
        return None
    found = [
        _transform_at(context, item, (*path, index), pipeline, scope)
        for index, item in enumerate(value)
    ]
    transforms = tuple(item for item in found if item is not None)
    return transforms if len(transforms) == len(found) else None

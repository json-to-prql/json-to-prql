"""Expressions and conditions: from raw decoded values to the AST."""

from collections.abc import Callable

from .._ast import (
    Bare,
    Between,
    Branch,
    Call,
    Case,
    Cast,
    ColumnRef,
    Compare,
    Concat,
    Condition,
    Constant,
    Expr,
    In,
    Interval,
    Literal,
    Logical,
    Not,
    Operator,
    Pipe,
    Raw,
    Temporal,
    TextMatch,
    Truth,
)
from .._errors import Path
from .._generated.constants import (
    CAST_TYPES,
    COMPARISON_OPERATORS,
    DATE_UNITS,
    EXPRESSION_OPERATORS,
    FUNCTIONS,
    INTERVAL_UNITS,
    Argument,
    Function,
)
from .._utils import identifier, number, temporal, text
from .reader import (
    MISSING,
    Context,
    Record,
    column_at,
    describe,
    is_array,
    is_record,
    list_at,
    shape,
    show,
)

_FUNCTIONS = {entry.name: entry for entry in FUNCTIONS}
_OPERATORS = {entry.op: entry for entry in EXPRESSION_OPERATORS}
_COMPARISONS = {entry.operator: entry for entry in COMPARISON_OPERATORS}
_ENUMS = {"date-units": DATE_UNITS}

_EXPRESSION_KEYS = (
    "field",
    "date",
    "time",
    "timestamp",
    "interval",
    "op",
    "fn",
    "case",
    "cast",
    "concat",
    "prql",
)

_TEMPORAL: dict[str, Callable[[str], bool]] = {
    "date": temporal.is_date,
    "time": temporal.is_time,
    "timestamp": temporal.is_timestamp,
}
# The PRQL function of each text operator, and whether it ignores case.
_TEXT_OPERATORS = {
    "contains": ("text.contains", False),
    "starts_with": ("text.starts_with", False),
    "ends_with": ("text.ends_with", False),
    "icontains": ("text.contains", True),
    "istarts_with": ("text.starts_with", True),
    "iends_with": ("text.ends_with", True),
}

_NULL = Literal(None)


def _string_at(context: Context, value: str, path: Path) -> Expr | None:
    if text.has_lone_surrogate(value):
        context.report.add("invalid_literal", path, "The string contains a lone surrogate")
        return None
    if text.has_unsafe_quote(value):
        context.report.add(
            "invalid_literal",
            path,
            "A string cannot contain two single quotes in a row, or a backslash and a single quote",
        )
        return None
    if text.has_backslash(value) and not context.settings.allow_backslashes:
        context.report.add("invalid_literal", path, "Backslashes in strings are not enabled")
        return None
    return Literal(value)


def _number_at(context: Context, value: int | float, path: Path) -> Expr | None:
    if not number.is_representable(value):
        context.report.add(
            "invalid_literal",
            path,
            "The number must be finite, and an integer must be within ±(2^53 - 1)",
        )
        return None
    return Literal(value)


def _temporal_at(context: Context, value: Record, key: str, path: Path) -> Expr | None:
    shape(context, value, path, [key])
    raw = value[key]
    if not isinstance(raw, str):
        context.report.add(
            "invalid_document", (*path, key), f"Expected a string, found {describe(raw)}"
        )
        return None
    if not _TEMPORAL[key](raw):
        context.report.add("invalid_literal", (*path, key), f'"{raw}" is not a valid {key}')
        return None
    return Temporal(raw)


def literal_at(context: Context, value: object, path: Path) -> Expr | None:
    """A value of inline data: a primitive or a date/time/timestamp."""
    # `bool` first: it is a subclass of `int`.
    if value is None or isinstance(value, bool):
        return Literal(value)
    if isinstance(value, str):
        return _string_at(context, value, path)
    if number.is_number(value):
        return _number_at(context, value, path)
    if is_record(value) and len(value) == 1:
        (key,) = value
        if key in _TEMPORAL:
            return _temporal_at(context, value, key, path)
    context.report.add("invalid_document", path, "Expected a literal value")
    return None


def _argument_at(context: Context, definition: Argument, value: object, path: Path) -> Expr | None:
    if definition.kind == "expr":
        return expression_at(context, value, path)
    if definition.kind == "integer":
        minimum = -number.MAX_SAFE_INTEGER if definition.min is None else definition.min
        if number.is_integer(value) and value >= minimum:
            return Literal(int(value))
        context.report.add(
            "invalid_arguments", path, f'"{definition.name}" must be an integer literal'
        )
        return None
    if definition.kind == "string":
        if isinstance(value, str):
            return _string_at(context, value, path)
        context.report.add(
            "invalid_arguments", path, f'"{definition.name}" must be a string literal'
        )
        return None
    values = _ENUMS.get(definition.values or "", ())
    if isinstance(value, str) and value in values:
        return Bare(value) if definition.emit == "bare" else Literal(value)
    context.report.add(
        "invalid_arguments", path, f'"{definition.name}" must be one of: {", ".join(values)}'
    )
    return None


def _assemble(definition: Function, args: list[Expr]) -> Expr:
    tokens = tuple(
        args[int(token[1:])] if token.startswith("$") else Bare(token) for token in definition.emit
    )
    if definition.form == "const":
        return Constant(definition.prql)
    if definition.form == "call":
        return Call(definition.prql, tokens)
    return Pipe(definition.prql, args[0], tokens)


def _permitted(context: Context, name: str, path: Path) -> bool:
    allowed = context.settings.allowed_functions
    if allowed is None or name in allowed:
        return True
    context.report.add("function_not_allowed", path, f'Function "{name}" is not allowed')
    return False


def _function_at(context: Context, value: Record, path: Path) -> Expr | None:
    shape(context, value, path, ["fn", "args"])
    name = value["fn"]
    definition = _FUNCTIONS.get(name) if isinstance(name, str) else None
    if definition is None:
        context.report.add("unknown_function", (*path, "fn"), f"Unknown function {show(name)}")
        return None
    if not _permitted(context, definition.name, (*path, "fn")):
        return None
    raw = value.get("args", ())
    if not is_array(raw):
        context.report.add("invalid_document", (*path, "args"), "Expected an array")
        return None
    expected = definition.args
    required = sum(1 for argument in expected if not argument.optional)
    if not required <= len(raw) <= len(expected):
        count = f"{required}" if required == len(expected) else f"{required} to {len(expected)}"
        context.report.add(
            "invalid_arguments",
            path,
            f'"{definition.name}" takes {count} argument(s), found {len(raw)}',
        )
        return None
    args = [
        _argument_at(context, argument, raw[index], (*path, "args", index))
        if index < len(raw)
        else Literal(argument.default)
        for index, argument in enumerate(expected)
    ]
    complete = [argument for argument in args if argument is not None]
    return _assemble(definition, complete) if len(complete) == len(args) else None


def aggregation_at(
    context: Context,
    kind: object,
    operand: Expr | None,
    has_operand: bool,
    path: Path,
) -> Expr | None:
    """`{ "type": "sum", "field": ... }`: the aggregation shorthand of `aggregate` and `derive`."""
    definition = _FUNCTIONS.get(kind) if isinstance(kind, str) else None
    if definition is None or definition.category != "aggregate":
        context.report.add("unknown_function", (*path, "type"), f"Unknown aggregation {show(kind)}")
        return None
    if not _permitted(context, definition.name, (*path, "type")):
        return None
    if has_operand != (len(definition.args) > 0):
        rule = "does not take" if has_operand else "needs"
        context.report.add(
            "invalid_arguments", path, f'"{definition.name}" {rule} "field" or "expr"'
        )
        return None
    if has_operand and operand is None:
        return None
    return _assemble(definition, [] if operand is None else [operand])


def _operator_at(context: Context, value: Record, path: Path) -> Expr | None:
    if not shape(context, value, path, ["op", "args"], ["op", "args"]):
        return None
    name = value["op"]
    definition = _OPERATORS.get(name) if isinstance(name, str) else None
    if definition is None:
        context.report.add("unknown_operator", (*path, "op"), f"Unknown operator {show(name)}")
        return None
    raw = list_at(context, value["args"], (*path, "args"))
    if raw is None:
        return None
    if len(raw) < definition.min or (definition.max is not None and len(raw) > definition.max):
        context.report.add(
            "invalid_arguments",
            path,
            f'Operator "{definition.op}" does not take {len(raw)} argument(s)',
        )
        return None
    args = [expression_at(context, item, (*path, "args", index)) for index, item in enumerate(raw)]
    complete = tuple(argument for argument in args if argument is not None)
    if len(complete) != len(args):
        return None
    return Operator(definition.prql, definition.max == 1, complete)


def _branch_at(context: Context, item: object, path: Path) -> Branch | None:
    if not is_record(item):
        context.report.add("invalid_document", path, f"Expected an object, found {describe(item)}")
        return None
    if not shape(context, item, path, ["when", "then"], ["when", "then"]):
        return None
    when = condition_at(context, item["when"], (*path, "when"))
    then = expression_at(context, item["then"], (*path, "then"))
    return None if when is None or then is None else Branch(when, then)


def _case_at(context: Context, value: Record, path: Path) -> Expr | None:
    shape(context, value, path, ["case", "else"])
    raw = list_at(context, value["case"], (*path, "case"))
    if raw is None:
        return None
    found = [_branch_at(context, item, (*path, "case", index)) for index, item in enumerate(raw)]
    otherwise = expression_at(context, value["else"], (*path, "else")) if "else" in value else None
    branches = tuple(branch for branch in found if branch is not None)
    if len(branches) != len(found) or ("else" in value and otherwise is None):
        return None
    return Case(branches, otherwise)


def _cast_at(context: Context, value: Record, path: Path) -> Expr | None:
    if not shape(context, value, path, ["cast", "to"], ["cast", "to"]):
        return None
    expr = expression_at(context, value["cast"], (*path, "cast"))
    to = value["to"]
    if not isinstance(to, str) or to not in CAST_TYPES:
        context.report.add("invalid_document", (*path, "to"), f"Unknown type {show(to)}")
        return None
    return None if expr is None else Cast(expr, to)


def _concat_part_at(context: Context, item: object, path: Path) -> str | ColumnRef | None:
    if isinstance(item, str):
        return None if _string_at(context, item, path) is None else item
    if not is_record(item):
        context.report.add("invalid_document", path, 'Expected a string or { "field" }')
        return None
    if not shape(context, item, path, ["field"], ["field"]):
        return None
    column = column_at(context, item["field"], (*path, "field"))
    if column is None:
        return None
    if not all(identifier.is_interpolable(segment) for segment in column):
        context.report.add(
            "invalid_identifier",
            (*path, "field"),
            'A column inside "concat" cannot contain ", { or }',
        )
        return None
    return ColumnRef(column)


def _concat_at(context: Context, value: Record, path: Path) -> Expr | None:
    shape(context, value, path, ["concat"])
    raw = list_at(context, value["concat"], (*path, "concat"))
    if raw is None:
        return None
    found = [
        _concat_part_at(context, item, (*path, "concat", index)) for index, item in enumerate(raw)
    ]
    parts = tuple(part for part in found if part is not None)
    return Concat(parts) if len(parts) == len(found) else None


def _interval_at(context: Context, value: Record, path: Path) -> Expr | None:
    shape(context, value, path, ["interval"])
    at = (*path, "interval")
    interval = value["interval"]
    if not is_record(interval):
        context.report.add(
            "invalid_document", at, f"Expected an object, found {describe(interval)}"
        )
        return None
    if not shape(context, interval, at, ["value", "unit"], ["value", "unit"]):
        return None
    amount = interval["value"]
    unit = interval["unit"]
    count = int(amount) if number.is_integer(amount) else None
    known = unit if isinstance(unit, str) and unit in INTERVAL_UNITS else None
    if count is None:
        context.report.add("invalid_document", (*at, "value"), "Expected an integer")
    if known is None:
        context.report.add("invalid_document", (*at, "unit"), f"Unknown unit {show(unit)}")
    return None if count is None or known is None else Interval(count, known)


def _raw_at(context: Context, value: Record, path: Path) -> Expr | None:
    shape(context, value, path, ["prql"])
    if not context.settings.allow_raw_prql:
        context.report.add("raw_prql_disabled", path, "Raw PRQL is not enabled")
        return None
    prql = value["prql"]
    if not isinstance(prql, str) or prql == "":
        context.report.add("invalid_document", (*path, "prql"), "Expected a non-empty string")
        return None
    return Raw(prql)


def expression_at(context: Context, value: object, path: Path) -> Expr | None:
    # `bool` first: it is a subclass of `int`.
    if value is None or isinstance(value, bool):
        return Literal(value)
    if isinstance(value, str):
        return _string_at(context, value, path)
    if number.is_number(value):
        return _number_at(context, value, path)
    if not is_record(value):
        context.report.add(
            "invalid_document", path, f"Expected an expression, found {describe(value)}"
        )
        return None
    kinds = [key for key in _EXPRESSION_KEYS if key in value]
    if len(kinds) != 1:
        problem = "Unknown expression" if len(kinds) == 0 else "Ambiguous expression"
        context.report.add(
            "invalid_document",
            path,
            f"{problem}: expected exactly one of {', '.join(_EXPRESSION_KEYS)}",
        )
        return None
    kind = kinds[0]
    if kind == "field":
        shape(context, value, path, ["field"])
        column = column_at(context, value["field"], (*path, "field"))
        return None if column is None else ColumnRef(column)
    if kind in _TEMPORAL:
        return _temporal_at(context, value, kind, path)
    if kind == "interval":
        return _interval_at(context, value, path)
    if kind == "op":
        return _operator_at(context, value, path)
    if kind == "fn":
        return _function_at(context, value, path)
    if kind == "case":
        return _case_at(context, value, path)
    if kind == "cast":
        return _cast_at(context, value, path)
    if kind == "concat":
        return _concat_at(context, value, path)
    return _raw_at(context, value, path)


def every(kind: str, items: tuple[Condition, ...]) -> Condition:
    """Joins conditions with `and` / `or`; a single condition stays as it is."""
    return items[0] if len(items) == 1 else Logical(kind, items)


def _logical_at(context: Context, value: Record, key: str, path: Path) -> Condition | None:
    shape(context, value, path, [key])
    raw = list_at(context, value[key], (*path, key))
    if raw is None:
        return None
    found = [condition_at(context, item, (*path, key, index)) for index, item in enumerate(raw)]
    items = tuple(item for item in found if item is not None)
    return every(key, items) if len(items) == len(found) else None


def _comparison_at(context: Context, value: Record, path: Path) -> Condition | None:
    shape(context, value, path, ["field", "expr", "operator", "value"])
    has_field = "field" in value
    if has_field == ("expr" in value):
        context.report.add("invalid_document", path, 'Expected exactly one of "field" and "expr"')
        return None
    left: Expr | None
    if has_field:
        column = column_at(context, value["field"], (*path, "field"))
        left = None if column is None else ColumnRef(column)
    else:
        left = expression_at(context, value["expr"], (*path, "expr"))
    name = value["operator"]
    definition = _COMPARISONS.get(name) if isinstance(name, str) else None
    if definition is None:
        context.report.add(
            "unknown_operator", (*path, "operator"), f"Unknown operator {show(name)}"
        )
        return None
    operator = definition.operator
    at = (*path, "value")

    def mismatch(message: str, where: Path = at) -> None:
        context.report.add("invalid_operator_value", where, f'Operator "{operator}" {message}')

    operand = value.get("value", MISSING)
    if definition.value == "none":
        if operand is not MISSING:
            mismatch("does not take a value")
            return None
        if left is None:
            return None
        return Compare(left, "==" if operator == "is_null" else "!=", _NULL)
    if operand is MISSING:
        mismatch("needs a value", path)
        return None

    if definition.value == "expr":
        right = expression_at(context, operand, at)
        return None if left is None or right is None else Compare(left, operator, right)
    if definition.value == "list":
        if not is_array(operand) or len(operand) == 0:
            mismatch("expects a non-empty list")
            return None
        found = [expression_at(context, item, (*at, index)) for index, item in enumerate(operand)]
        items = tuple(item for item in found if item is not None)
        if left is None or len(items) != len(found):
            return None
        return In(left, items, operator == "not_in")
    if definition.value == "range":
        if (
            not is_array(operand)
            or len(operand) != 2
            or (operand[0] is None and operand[1] is None)
        ):
            mismatch("expects [min, max], with at most one of them null")
            return None
        # A bound that is null is open; a bound that is not valid fails the whole condition.
        bounds = [
            None if bound is None else expression_at(context, bound, (*at, index))
            for index, bound in enumerate(operand)
        ]
        failed = any(
            bound is None and raw is not None for bound, raw in zip(bounds, operand, strict=True)
        )
        return None if left is None or failed else Between(left, bounds[0], bounds[1])
    if not isinstance(operand, str):
        mismatch("expects a string")
        return None
    if _string_at(context, operand, at) is None or left is None:
        return None
    if operator == "regex":
        return Compare(left, "~=", Literal(operand))
    prql, insensitive = _TEXT_OPERATORS[operator]
    return TextMatch(left, prql, operand, insensitive)


def condition_at(context: Context, value: object, path: Path) -> Condition | None:
    if not is_record(value):
        context.report.add(
            "invalid_document", path, f"Expected a condition, found {describe(value)}"
        )
        return None
    if "and" in value:
        return _logical_at(context, value, "and", path)
    if "or" in value:
        return _logical_at(context, value, "or", path)
    if "not" in value:
        shape(context, value, path, ["not"])
        item = condition_at(context, value["not"], (*path, "not"))
        return None if item is None else Not(item)
    if "operator" in value:
        return _comparison_at(context, value, path)
    if "expr" in value:
        shape(context, value, path, ["expr"])
        expr = expression_at(context, value["expr"], (*path, "expr"))
        return None if expr is None else Truth(expr)
    context.report.add("invalid_document", path, "Unknown condition")
    return None

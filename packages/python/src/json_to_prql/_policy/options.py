"""Reads the options given by the back end. A mistake in them raises, loudly."""

import re
from collections.abc import Sequence
from typing import NoReturn

from .._errors import JsonToPrqlOptionsError, Report
from .._generated.constants import FUNCTIONS
from .._parse.expression import condition_at
from .._parse.reader import Context, Record, is_array, is_record, show
from .._utils import identifier, number
from .settings import (
    DEFAULT_MAX_DEPTH,
    AllowedSource,
    RequiredFilter,
    Settings,
    is_same_table,
    trusted,
)

_OPTION_KEYS = ("target", "comments", "policy")
_POLICY_KEYS = (
    "allowed_sources",
    "required_filters",
    "allowed_functions",
    "max_take",
    "clamp_take",
    "default_take",
    "max_depth",
    "max_joins",
    "allow_raw_prql",
    "allow_inline_data",
    "allow_backslashes",
)
_FUNCTION_NAMES = frozenset(entry.name for entry in FUNCTIONS)
_TARGET = re.compile(r"sql\.[a-z]+")


def _fail(message: str) -> NoReturn:
    raise JsonToPrqlOptionsError(f"Invalid options: {message}")


def _known(value: Record, allowed: Sequence[str], where: str) -> None:
    for key in value:
        if key not in allowed:
            _fail(f'unknown key "{key}" in {where}')


def _flag(source: Record, name: str) -> bool:
    value = source.get(name, False)
    if not isinstance(value, bool):
        _fail(f'"{name}" must be a boolean')
    return value


def _integer(source: Record, name: str, minimum: int) -> int | None:
    if name not in source:
        return None
    value = source[name]
    if not number.is_integer(value) or value < minimum:
        _fail(f'"{name}" must be an integer of at least {minimum}')
    return int(value)


def _array(value: object, name: str) -> Sequence[object]:
    if not is_array(value):
        _fail(f'"{name}" must be an array')
    return value


def _segments(parts: Sequence[object], where: str) -> tuple[str, ...]:
    segments = tuple(part for part in parts if isinstance(part, str) and identifier.is_valid(part))
    if len(segments) != len(parts):
        _fail(f"{where} has an invalid table name")
    return segments


def _table(entry: object, where: str) -> tuple[str, ...]:
    if isinstance(entry, str):
        parts = entry.split(".")
        if len(parts) > 3:
            _fail(f"{where} has an invalid table name")
        return _segments(parts, where)
    if not is_record(entry) or "table" not in entry:
        _fail(f"{where} must name a table")
    if "database" in entry and "schema" not in entry:
        _fail(f'{where}: "database" needs "schema"')
    return _segments([entry[key] for key in ("database", "schema", "table") if key in entry], where)


def _allowed_sources(value: object) -> tuple[AllowedSource, ...]:
    sources: list[AllowedSource] = []
    for index, entry in enumerate(_array(value, "allowed_sources")):
        where = f"allowed_sources[{index}]"
        path = _table(entry, where)
        if any(is_same_table(other.path, path) for other in sources):
            _fail(f"{where} repeats a table")
        columns: tuple[str, ...] | None = None
        if is_record(entry):
            _known(entry, ["table", "schema", "database", "columns"], where)
            if "columns" in entry:
                raw = _array(entry["columns"], f"{where}.columns")
                columns = tuple(
                    column
                    for column in raw
                    if isinstance(column, str) and identifier.is_valid(column)
                )
                if len(raw) == 0 or len(columns) != len(raw) or len(set(columns)) != len(raw):
                    _fail(f"{where}.columns must be a non-empty list of distinct column names")
        sources.append(AllowedSource(path, columns))
    return tuple(sources)


def _required_filters(value: object) -> tuple[RequiredFilter, ...]:
    filters: list[RequiredFilter] = []
    for index, entry in enumerate(_array(value, "required_filters")):
        where = f"required_filters[{index}]"
        path = _table(entry, where)
        if not is_record(entry):
            _fail(f'{where} must be an object with "table" and "filter"')
        _known(entry, ["table", "schema", "database", "filter"], where)
        if "filter" not in entry:
            _fail(f'{where} needs a "filter"')
        report = Report()
        condition = condition_at(Context(report, trusted()), entry["filter"], ())
        problems = report.errors()
        if problems:
            problem = problems[0]
            _fail(f'{where}.filter is not a valid condition: {problem.message} at "{problem.path}"')
        if condition is None:
            _fail(f"{where}.filter is not a valid condition")
        filters.append(RequiredFilter(path, condition))
    return tuple(filters)


def read_options(options: object) -> Settings:
    """Validates the options. Raises `JsonToPrqlOptionsError` on a mistake."""
    if options is None:
        return Settings()
    if not is_record(options):
        _fail("expected a dict")
    _known(options, _OPTION_KEYS, "options")
    policy = options.get("policy", {})
    if not is_record(policy):
        _fail('"policy" must be a dict')
    _known(policy, _POLICY_KEYS, "policy")

    target: str | None = None
    if "target" in options:
        value = options["target"]
        if not isinstance(value, str) or _TARGET.fullmatch(value) is None:
            _fail('"target" must look like "sql.postgres"')
        target = value
    allowed_functions: frozenset[str] | None = None
    if "allowed_functions" in policy:
        names = _array(policy["allowed_functions"], "allowed_functions")
        for name in names:
            if not isinstance(name, str) or name not in _FUNCTION_NAMES:
                _fail(f'"allowed_functions" has an unknown function {show(name)}')
        allowed_functions = frozenset(name for name in names if isinstance(name, str))
    sources = _allowed_sources(policy["allowed_sources"]) if "allowed_sources" in policy else None
    max_take = _integer(policy, "max_take", 1)
    default_take = _integer(policy, "default_take", 1)
    max_joins = _integer(policy, "max_joins", 0)
    if max_take is not None and default_take is not None and default_take > max_take:
        _fail('"default_take" cannot be larger than "max_take"')
    max_depth = _integer(policy, "max_depth", 1)
    filters = _required_filters(policy["required_filters"]) if "required_filters" in policy else ()
    return Settings(
        target=target,
        comments=_flag(options, "comments"),
        allowed_sources=sources,
        required_filters=filters,
        allowed_functions=allowed_functions,
        max_take=max_take,
        clamp_take=_flag(policy, "clamp_take"),
        default_take=default_take,
        max_depth=DEFAULT_MAX_DEPTH if max_depth is None else max_depth,
        max_joins=max_joins,
        allow_raw_prql=_flag(policy, "allow_raw_prql"),
        allow_inline_data=_flag(policy, "allow_inline_data"),
        allow_backslashes=_flag(policy, "allow_backslashes"),
    )

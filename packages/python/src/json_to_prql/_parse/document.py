"""The document: depth check, `let` definitions and the main query."""

from dataclasses import replace

from .._ast import Document, Let
from .._errors import Path, Report
from .._policy.settings import Settings
from .._utils import identifier
from .reader import Context, describe, is_array, is_record, name_at
from .source import query_at


def _too_deep(report: Report, root: object, limit: int) -> None:
    """Reports every node nested deeper than the limit; nothing below such a node is visited.

    Walks with its own stack, so a document nested far beyond the limit cannot exhaust the
    interpreter's.
    """
    pending: list[tuple[object, Path, int]] = [(root, (), limit)]
    while pending:
        value, path, remaining = pending.pop()
        children: list[tuple[str | int, object]]
        if isinstance(value, dict):
            children = [(key if isinstance(key, str) else str(key), value[key]) for key in value]
        elif is_array(value):
            children = [(index, child) for index, child in enumerate(value)]
        else:
            continue
        if remaining < 0:
            report.add("depth_exceeded", path, "The document is nested too deeply")
            continue
        pending.extend((child, (*path, key), remaining - 1) for key, child in children)


def _lets_at(context: Context, value: object) -> tuple[Let, ...] | None:
    if not is_array(value):
        context.report.add(
            "invalid_document", ("let",), f"Expected an array, found {describe(value)}"
        )
        return None
    visible: set[str] = set()
    lets: list[Let] = []
    for index, item in enumerate(value):
        path: Path = ("let", index)
        if not is_record(item):
            context.report.add(
                "invalid_document", path, f"Expected an object, found {describe(item)}"
            )
            continue
        scoped = replace(context, visible_lets=frozenset(visible))
        query = query_at(scoped, item, path, ["name"])
        if "name" not in item:
            context.report.add("invalid_document", path, 'Missing required key "name"')
            continue
        name = name_at(context, item["name"], (*path, "name"))
        if name is None:
            continue
        if identifier.is_reserved(name):
            context.report.add(
                "table_name_conflict",
                (*path, "name"),
                f'"{name}" is a name of the PRQL standard library',
            )
            continue
        if name in visible:
            context.report.add("duplicate_name", (*path, "name"), f'Let "{name}" is defined twice')
            continue
        visible.add(name)
        if query is not None:
            lets.append(Let(name, query))
    context.visible_lets = frozenset(visible)
    return tuple(lets) if len(lets) == len(value) else None


def _let_names(value: object) -> frozenset[str]:
    lets = value.get("let") if is_record(value) else None
    if not is_array(lets):
        return frozenset()
    names = (item.get("name") for item in lets if is_record(item))
    return frozenset(name for name in names if isinstance(name, str))


def document_at(value: object, settings: Settings, report: Report) -> Document | None:
    """Validates a decoded document and builds the internal AST. Errors go to the report."""
    _too_deep(report, value, settings.max_depth)
    if report.failed:
        return None
    if not is_record(value):
        report.add("invalid_document", (), f"Expected an object, found {describe(value)}")
        return None
    context = Context(report, settings, let_names=_let_names(value))
    if "version" in value and value["version"] != "1":
        report.add("invalid_document", ("version",), 'Unsupported version: expected "1"')
    for key in ("name", "description"):
        if key in value and not isinstance(value[key], str):
            report.add(
                "invalid_document", (key,), f"Expected a string, found {describe(value[key])}"
            )
    lets = _lets_at(context, value["let"]) if "let" in value else ()
    query = query_at(context, value, (), ["version", "name", "description", "let"])
    max_joins = settings.max_joins
    if max_joins is not None and context.joins.count > max_joins:
        report.add("joins_exceeded", (), f"The document has more than {max_joins} join(s)")
    if lets is None or query is None or report.failed:
        return None
    name = value.get("name")
    description = value.get("description")
    return Document(
        lets,
        query,
        name if isinstance(name, str) else None,
        description if isinstance(description, str) else None,
    )

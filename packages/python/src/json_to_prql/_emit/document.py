"""Writes the whole PRQL text of a document."""

from collections.abc import Sequence

from .._ast import (
    Append,
    Column,
    Data,
    Document,
    Filter,
    Frame,
    Group,
    Items,
    Join,
    Query,
    Ref,
    Relation,
    SetOperation,
    Sort,
    Source,
    Table,
    Take,
    Transform,
    Window,
)
from .._policy.settings import Settings
from .._utils import identifier, text
from .expression import emit_condition, emit_expression, operand

_INDENT = "  "


def _indent(lines: Sequence[str]) -> list[str]:
    return [_INDENT + line for line in lines]


def _tuple(items: Sequence[Column]) -> str:
    parts = [
        emit_expression(item.expr)
        if item.alias is None
        else f"{identifier.quote(item.alias)} = {emit_expression(item.expr)}"
        for item in items
    ]
    return f"{{{', '.join(parts)}}}"


def _pipeline_lines(pipeline: Sequence[Transform]) -> list[str]:
    return [line for transform in pipeline for line in _transform_lines(transform)]


def _nested(head: str, pipeline: Sequence[Transform]) -> list[str]:
    """A nested pipeline: on the same line when it is one single-line transform, else a block."""
    lines = _pipeline_lines(pipeline)
    if len(lines) == 1:
        return [f"{head} ({lines[0]})"]
    return [f"{head} (", *_indent(lines), ")"]


def _frame(value: Frame) -> str:
    if value.mode is None:
        return ""
    if value.mode == "expanding":
        return " expanding:true"
    if value.mode == "rolling":
        return f" rolling:{value.size}"
    if value.preceding is None:
        start = ""
    else:
        start = "0" if value.preceding == 0 else f"-{value.preceding}"
    end = "" if value.following is None else f"{value.following}"
    return f" {value.mode}:{start}..{end}"


def _data(source: Data) -> str:
    rows = []
    for row in source.rows:
        cells = [
            f"{identifier.quote(column)} = {emit_expression(cell)}"
            for column, cell in zip(source.columns, row, strict=True)
        ]
        rows.append(f"{{{', '.join(cells)}}}")
    return f"[{', '.join(rows)}]"


def _source_text(source: Source) -> str:
    if isinstance(source, Data):
        return _data(source)
    name = (
        identifier.path(source.path) if isinstance(source, Table) else identifier.quote(source.name)
    )
    return name if source.alias is None else f"{identifier.quote(source.alias)} = {name}"


def _query_lines(query: Query) -> list[str]:
    return [f"from {_source_text(query.source)}", *_pipeline_lines(query.transforms)]


def _relation_lines(relation: Relation, alias: str | None = None) -> list[str]:
    """A relation as the argument of `join` or of a set operation.

    A table or a `ref` is one line; a subquery or inline data is a block.
    """
    prefix = "" if alias is None else f"{identifier.quote(alias)} = "
    if isinstance(relation, (Table, Ref)):
        return [prefix + _source_text(relation)]
    query = relation if isinstance(relation, Query) else Query(relation, ())
    return [f"{prefix}(", *_indent(_query_lines(query)), ")"]


def _around(head: str, lines: list[str], tail: str = "") -> list[str]:
    """Puts `head` before the first line and `tail` after the last one."""
    result = list(lines)
    result[0] = f"{head} {result[0]}"
    result[-1] += tail
    return result


def _transform_lines(transform: Transform) -> list[str]:
    if isinstance(transform, Items):
        return [f"{transform.kind} {_tuple(transform.items)}"]
    if isinstance(transform, Filter):
        return [f"filter {emit_condition(transform.condition)}"]
    if isinstance(transform, Sort):
        items = [("-" if item.descending else "") + operand(item.expr) for item in transform.items]
        return [f"sort {{{', '.join(items)}}}"]
    if isinstance(transform, Take):
        if transform.offset == 0:
            return [f"take {transform.take}"]
        return [f"take {transform.offset + 1}..{transform.offset + transform.take}"]
    if isinstance(transform, Group):
        return _nested(f"group {_tuple(transform.by)}", transform.pipeline)
    if isinstance(transform, Window):
        return _nested(f"window{_frame(transform.frame)}", transform.pipeline)
    if isinstance(transform, Join):
        side = "" if transform.side == "inner" else f" side:{transform.side}"
        if isinstance(transform.on, tuple):
            condition = " && ".join(f"=={identifier.quote(column)}" for column in transform.on)
        else:
            condition = emit_condition(transform.on)
        lines = _relation_lines(transform.relation, transform.alias)
        return _around(f"join{side}", lines, f" ({condition})")
    if isinstance(transform, Append):
        head = "append by:name" if transform.by_name else "append"
        return _around(head, _relation_lines(transform.relation))
    if isinstance(transform, SetOperation):
        if transform.kind == "union":
            return [*_around("append", _relation_lines(transform.relation)), "group this (take 1)"]
        return _around(transform.kind, _relation_lines(transform.relation))
    if transform.columns is None:
        return ["group this (take 1)"]
    by = ", ".join(identifier.path(column) for column in transform.columns)
    return [f"group {{{by}}} (take 1)"]


def emit_document(document: Document, settings: Settings) -> str:
    """The whole PRQL text: blocks separated by one blank line, ending with a line break."""
    blocks: list[list[str]] = []
    if settings.target is not None:
        blocks.append([f"prql target:{settings.target}"])
    if settings.comments:
        comments = [
            f"# {cleaned}"
            for value in (document.name, document.description)
            if value is not None and (cleaned := text.comment(value)) != ""
        ]
        if comments:
            blocks.append(comments)
    for definition in document.lets:
        blocks.append(
            [
                f"let {identifier.quote(definition.name)} = (",
                *_indent(_query_lines(definition.query)),
                ")",
            ]
        )
    blocks.append(_query_lines(document.query))
    return "\n\n".join("\n".join(block) for block in blocks) + "\n"

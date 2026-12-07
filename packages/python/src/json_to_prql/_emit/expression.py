"""Writes expressions and conditions as PRQL text."""

from dataclasses import dataclass

from .._ast import (
    Bare,
    Between,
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
    Temporal,
    TextMatch,
    Truth,
)
from .._utils import identifier, number, text


@dataclass(frozen=True, slots=True)
class _Piece:
    """PRQL text plus whether it can stand next to an operator or a function name as it is."""

    text: str
    atomic: bool
    logical: bool = False


def _atom(value: str) -> _Piece:
    return _Piece(value, True)


def _compound(value: str) -> _Piece:
    return _Piece(value, False)


def _wrap(piece: _Piece) -> str:
    return piece.text if piece.atomic else f"({piece.text})"


def _literal(value: str | int | float | bool | None) -> _Piece:
    if value is None:
        return _atom("null")
    # `bool` first: it is a subclass of `int`.
    if isinstance(value, bool):
        return _atom("true" if value else "false")
    if isinstance(value, str):
        return _atom(text.quote(value))
    formatted = number.format(value)
    return _Piece(formatted, not formatted.startswith("-"))


def _piece(expr: Expr) -> _Piece:
    if isinstance(expr, Literal):
        return _literal(expr.value)
    if isinstance(expr, ColumnRef):
        return _atom(identifier.path(expr.path))
    if isinstance(expr, Temporal):
        return _atom(f"@{expr.value}")
    if isinstance(expr, Interval):
        return _Piece(f"{expr.value}{expr.unit}", expr.value >= 0)
    if isinstance(expr, Bare):
        return _atom(expr.text)
    if isinstance(expr, Constant):
        return _atom(expr.prql)
    if isinstance(expr, Operator):
        operands = [operand(argument) for argument in expr.args]
        if expr.unary:
            return _compound(f"{expr.symbol}{operands[0]}")
        return _compound(f" {expr.symbol} ".join(operands))
    if isinstance(expr, Pipe):
        parts = [operand(expr.subject), "|", expr.prql, *(operand(arg) for arg in expr.args)]
        return _atom(f"({' '.join(parts)})")
    if isinstance(expr, Call):
        return _compound(" ".join([expr.prql, *(operand(argument) for argument in expr.args)]))
    if isinstance(expr, Cast):
        return _atom(f"({operand(expr.expr)} | as {expr.to})")
    if isinstance(expr, Case):
        branches = [
            f"{emit_condition(branch.when)} => {emit_expression(branch.then)}"
            for branch in expr.branches
        ]
        if expr.otherwise is not None:
            branches.append(f"true => {emit_expression(expr.otherwise)}")
        return _compound(f"case [{', '.join(branches)}]")
    if isinstance(expr, Concat):
        parts = [
            text.interpolation(part)
            if isinstance(part, str)
            else f"{{{identifier.path(part.path)}}}"
            for part in expr.parts
        ]
        return _atom(f'f"{"".join(parts)}"')
    return _atom(f"({expr.prql})")


def emit_expression(expr: Expr) -> str:
    """An expression as a whole value: `x = <here>`, a list item, a `case` result."""
    return _piece(expr).text


def operand(expr: Expr) -> str:
    """An expression as part of a larger one: parenthesized unless it is atomic."""
    return _wrap(_piece(expr))


def _condition_piece(condition: Condition) -> _Piece:
    if isinstance(condition, Compare):
        return _compound(f"{operand(condition.left)} {condition.symbol} {operand(condition.right)}")
    if isinstance(condition, In):
        listed = ", ".join(emit_expression(item) for item in condition.items)
        membership = f"({operand(condition.left)} | in [{listed}])"
        return _atom(f"!{membership}" if condition.negated else membership)
    if isinstance(condition, Between):
        low = "" if condition.min is None else operand(condition.min)
        high = "" if condition.max is None else operand(condition.max)
        return _atom(f"({operand(condition.left)} | in {low}..{high})")
    if isinstance(condition, TextMatch):
        value = text.quote(condition.value)
        left = operand(condition.left)
        if condition.insensitive:
            return _atom(f"({left} | text.lower | {condition.prql} (text.lower {value}))")
        return _atom(f"({left} | {condition.prql} {value})")
    if isinstance(condition, Logical):
        symbol = "&&" if condition.kind == "and" else "||"
        parts = []
        for item in condition.items:
            child = _condition_piece(item)
            needs_parentheses = child.logical or (isinstance(item, Truth) and not child.atomic)
            parts.append(f"({child.text})" if needs_parentheses else child.text)
        return _Piece(f" {symbol} ".join(parts), atomic=False, logical=True)
    if isinstance(condition, Not):
        negated = _wrap(_condition_piece(condition.item))
        # `!!x` does not parse: a negation that is negated needs its own parentheses.
        return _atom(f"!({negated})" if negated.startswith("!") else f"!{negated}")
    return _piece(condition.expr)


def emit_condition(condition: Condition) -> str:
    return _condition_piece(condition).text

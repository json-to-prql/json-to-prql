"""Strings: what a document may contain and how PRQL text is written."""

import re

_LINE_BREAKS = re.compile("[\u0000-\u001f\u007f\u0085\u2028\u2029]")
_ESCAPED = re.compile('[\\\\"\u0000-\u001f\u007f]')
# A Python string holds code points, so a surrogate in it is never half of a valid pair.
_SURROGATE = re.compile("[\ud800-\udfff]")

_ESCAPES = {"\\": "\\\\", '"': '\\"', "\n": "\\n", "\r": "\\r", "\t": "\\t"}


def _escape(match: re.Match[str]) -> str:
    character = match.group()
    return _ESCAPES.get(character) or f"\\u{{{ord(character):x}}}"


def _escape_characters(value: str) -> str:
    return _ESCAPED.sub(_escape, value)


def has_lone_surrogate(value: str) -> bool:
    return _SURROGATE.search(value) is not None


def has_backslash(value: str) -> bool:
    return "\\" in value


def has_unsafe_quote(value: str) -> bool:
    """Single quotes `prqlc` would not escape in SQL.

    It takes two in a row, or one after a backslash, as already escaped.
    """
    return "''" in value or ("\\" in value and "'" in value)


def quote(value: str) -> str:
    """A PRQL string literal between double quotes."""
    return f'"{_escape_characters(value)}"'


def interpolation(value: str) -> str:
    """The literal part of an f-string: escaped like a string, with braces doubled."""
    return _escape_characters(value).replace("{", "{{").replace("}", "}}")


def comment(value: str) -> str:
    """Text that is safe inside a `#` comment: nothing in it can end the line."""
    return _LINE_BREAKS.sub(" ", value).strip(" ")

"""JSON text: decoded with the standard `json` module, by the rules of RFC 8259."""

import json
import re

_WHITESPACE = re.compile(r"[ \t\n\r]*")
_SCALAR = re.compile(
    r'"(?:[^"\\]|\\.)*"|-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?|true|false|null',
    re.DOTALL,
)
# Longer than any integer within ±(2^53 - 1), far below the integer conversion limit of Python.
_LONGEST_INTEGER = 20


def _integer(text: str) -> int | float:
    return int(text) if len(text) <= _LONGEST_INTEGER else float(text)


def _constant(name: str) -> object:
    raise ValueError(f"{name} is not JSON")


def _standard(text: str) -> object:
    return json.loads(text, parse_int=_integer, parse_constant=_constant)


def _iterative(text: str) -> object:
    """The same result as `_standard`, without recursion: for text nested very deeply."""

    def skip(index: int) -> int:
        match = _WHITESPACE.match(text, index)
        return index if match is None else match.end()

    def key_at(index: int) -> tuple[str, int]:
        match = _SCALAR.match(text, index)
        if match is None or not match.group().startswith('"'):
            raise ValueError("Expected a key")
        index = skip(match.end())
        if text[index : index + 1] != ":":
            raise ValueError("Expected a colon")
        return str(_standard(match.group())), skip(index + 1)

    root: list[object] = []
    parents: list[list[object] | dict[str, object]] = [root]
    keys: list[str] = []
    index = skip(0)
    while True:
        # One value starts here; it goes into the innermost open container.
        parent = parents[-1]
        opening = text[index : index + 1]
        container: list[object] | dict[str, object] | None = None
        value: object
        if opening == "{" or opening == "[":
            value = container = {} if opening == "{" else []
            index = skip(index + 1)
            if text[index : index + 1] == ("}" if opening == "{" else "]"):
                index += 1
                container = None
        else:
            match = _SCALAR.match(text, index)
            if match is None:
                raise ValueError("Expected a value")
            value = _standard(match.group())
            index = match.end()
        if isinstance(parent, dict):
            parent[keys.pop()] = value
        else:
            parent.append(value)
        if container is not None:
            parents.append(container)
            if isinstance(container, dict):
                key, index = key_at(index)
                keys.append(key)
            continue
        # After a value: close the containers that end here, or move to the next item.
        while True:
            index = skip(index)
            parent = parents[-1]
            if parent is root:
                if index != len(text):
                    raise ValueError("Unexpected text after the value")
                return root[0]
            character = text[index : index + 1]
            if character == ("}" if isinstance(parent, dict) else "]"):
                parents.pop()
                index += 1
                continue
            if character != ",":
                raise ValueError("Expected a comma or the end of the container")
            index = skip(index + 1)
            if isinstance(parent, dict):
                key, index = key_at(index)
                keys.append(key)
            break


def loads(text: str) -> object:
    """Decodes JSON text. Raises `ValueError` when the text is not JSON.

    Stricter than the defaults of `json`: `NaN` and `Infinity` are not JSON. A repeated key keeps
    its last value. An integer too long to be exact becomes a float.
    """
    try:
        return _standard(text)
    except RecursionError:
        return _iterative(text)

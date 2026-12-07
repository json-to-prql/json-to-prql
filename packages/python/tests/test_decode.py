"""JSON text is read by the rules of RFC 8259, however deep it is nested."""

import json
import math

import pytest

from json_to_prql._utils import decode

VALID = [
    "null",
    " true ",
    "false",
    "0",
    "-0",
    "-0.0",
    "1.5e3",
    "1E-2",
    '""',
    '"a\\"b\\\\c\\n\\u00e9\\ud83d\\ude00"',
    "[]",
    "{}",
    "[ ]",
    "{ }",
    "[1, [2, [3, {}]], {}]",
    '{"a": {"b": [1, 2, {"c": null}]}, "d": "e"}',
    '\t{"a"\n:\r1 , "b" : [ true , false ] }\n',
    '{"a": 1, "a": 2, "b": {"x": 1, "x": [2]}}',
    '{"": 0, "a b": "]", "}": "{"}',
    '"\\ud800"',
]

INVALID = [
    "",
    " ",
    "{",
    "[",
    "]",
    "[1,]",
    "[,1]",
    "[1 2]",
    '{"a": 1,}',
    '{"a"}',
    '{"a" 1}',
    "{a: 1}",
    "{1: 1}",
    "{'a': 1}",
    '{"a": }',
    "01",
    "1.",
    ".5",
    "+1",
    "-",
    "1e",
    "0x10",
    "NaN",
    "Infinity",
    "-Infinity",
    "[NaN]",
    '{"a": Infinity}',
    "nul",
    "True",
    "truex",
    "1 2",
    "{} []",
    '"abc',
    '"a\\x"',
    '"a\nb"',
    '"\\u12"',
    "\ufeff{}",
    "\u00a01",
    "/* c */ 1",
    "[1] // c",
]


@pytest.mark.parametrize("text", VALID)
def test_valid_text(text: str) -> None:
    expected = json.loads(text)
    assert decode.loads(text) == expected
    assert decode._iterative(text) == expected


@pytest.mark.parametrize("text", INVALID)
def test_invalid_text(text: str) -> None:
    with pytest.raises(ValueError):
        decode.loads(text)
    with pytest.raises(ValueError):
        decode._iterative(text)


def test_a_repeated_key_keeps_its_last_value() -> None:
    assert decode.loads('{"a": 1, "b": 2, "a": 3}') == {"a": 3, "b": 2}
    assert decode._iterative('{"a": 1, "b": 2, "a": 3}') == {"a": 3, "b": 2}


def test_numbers_keep_their_kind() -> None:
    for loads in (decode.loads, decode._iterative):
        values = loads("[1, 1.0, 1e0, -0, -0.0]")
        assert isinstance(values, list)
        assert [type(value) for value in values] == [int, float, float, int, float]


def test_an_integer_too_long_to_be_exact_is_a_float() -> None:
    for loads in (decode.loads, decode._iterative):
        assert loads("9007199254740993") == 9007199254740993
        assert loads("1" + "0" * 30) == 1e30
        assert isinstance(loads("1" + "0" * 30), float)
        # Longer than the integer conversion limit of Python.
        assert loads("9" * 10_000) == math.inf
        assert loads("-" + "9" * 10_000) == -math.inf
        assert loads("1e400") == math.inf


@pytest.mark.parametrize("depth", [10, 100_000])
def test_deeply_nested_text(depth: int) -> None:
    value = decode.loads("[" * depth + "]" * depth)
    for _ in range(depth - 1):
        assert isinstance(value, list)
        assert len(value) == 1
        value = value[0]
    assert value == []


def test_deeply_nested_objects() -> None:
    depth = 100_000
    value = decode.loads('{"a":' * depth + "1" + "}" * depth)
    for _ in range(depth):
        assert isinstance(value, dict)
        value = value["a"]
    assert value == 1


@pytest.mark.parametrize("text", ["[" * 100_000, "[" * 100_000 + "]" * 99_999, '{"a":' * 100_000])
def test_deeply_nested_text_that_is_not_json(text: str) -> None:
    with pytest.raises(ValueError):
        decode.loads(text)

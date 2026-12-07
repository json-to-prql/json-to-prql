"""Numbers are written like ECMAScript's `String(number)` (RFC 8785)."""

import math

import pytest

from json_to_prql._utils import number


# Samples from RFC 8785, appendix B, plus the edges the spec calls out.
@pytest.mark.parametrize(
    ("value", "expected"),
    [
        (0, "0"),
        (0.0, "0"),
        (-0.0, "0"),
        (1, "1"),
        (1.0, "1"),
        (-1, "-1"),
        (1.5, "1.5"),
        (-1.5, "-1.5"),
        (0.1, "0.1"),
        (100, "100"),
        (1e2, "100"),
        (1e-7, "1e-7"),
        (-1e-7, "-1e-7"),
        (1.5e-7, "1.5e-7"),
        (0.000001, "0.000001"),
        (0.00000123, "0.00000123"),
        (5e-324, "5e-324"),
        (9007199254740991, "9007199254740991"),
        (-9007199254740991, "-9007199254740991"),
        (9007199254740991.0, "9007199254740991"),
        (333333333.3333333, "333333333.3333333"),
        (1.7976931348623157e308, "1.7976931348623157e+308"),
        (1.5e300, "1.5e+300"),
        (0.1 + 0.2, "0.30000000000000004"),
        (123456789012345680000.0, "123456789012345680000"),
        (1e20, "100000000000000000000"),
        (1e21, "1e+21"),
        (1.2e21, "1.2e+21"),
        (123456.789, "123456.789"),
        (4.35, "4.35"),
        (2**53, "9007199254740992"),
        (math.inf, "Infinity"),
        (-math.inf, "-Infinity"),
        (math.nan, "NaN"),
    ],
)
def test_format(value: float, expected: str) -> None:
    assert number.format(value) == expected


@pytest.mark.parametrize("value", [0, -5, 1.5, 9007199254740991, -9007199254740991, 1e-300, 5.0])
def test_representable(value: float) -> None:
    assert number.is_representable(value)


@pytest.mark.parametrize(
    "value",
    [math.nan, math.inf, -math.inf, 9007199254740992, -9007199254740992, 1e21, 2**80, -(2**80)],
)
def test_not_representable(value: float) -> None:
    assert not number.is_representable(value)


@pytest.mark.parametrize("value", [0, 1, -1, 1.0, -3.0, 9007199254740991])
def test_integer(value: object) -> None:
    assert number.is_integer(value)


@pytest.mark.parametrize(
    "value", [True, False, None, "1", 1.5, math.nan, math.inf, 9007199254740992, 1e300, [1]]
)
def test_not_an_integer(value: object) -> None:
    assert not number.is_integer(value)


def test_a_boolean_is_not_a_number() -> None:
    assert not number.is_number(True)
    assert number.is_number(1)
    assert number.is_number(1.0)

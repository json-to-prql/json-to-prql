"""Numbers: every number of a document is an IEEE 754 double, written like ECMAScript does."""

import math
from typing import TypeGuard

MAX_SAFE_INTEGER = 2**53 - 1


def is_number(value: object) -> TypeGuard[int | float]:
    """A JSON number. `bool` is a subclass of `int` and is not one."""
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def is_integer(value: object) -> TypeGuard[int | float]:
    """A number with an integer value within ±(2^53 - 1); `1.0` is the integer 1."""
    if not is_number(value):
        return False
    if isinstance(value, float) and not value.is_integer():
        return False
    return -MAX_SAFE_INTEGER <= value <= MAX_SAFE_INTEGER


def is_representable(value: int | float) -> bool:
    """Finite, and exactly representable when it is an integer (see spec, "Numbers")."""
    if isinstance(value, int):
        return -MAX_SAFE_INTEGER <= value <= MAX_SAFE_INTEGER
    if not math.isfinite(value):
        return False
    return not value.is_integer() or -MAX_SAFE_INTEGER <= value <= MAX_SAFE_INTEGER


def _shortest(value: float) -> tuple[str, int]:
    """The shortest digits that round-trip, and `n` such that the value is `0.digits x 10^n`."""
    mantissa, _, exponent = float.__repr__(value).partition("e")
    whole, _, fraction = mantissa.partition(".")
    point = len(whole) + (int(exponent) if exponent else 0)
    digits = (whole + fraction).lstrip("0")
    point -= len(whole + fraction) - len(digits)
    return digits.rstrip("0"), point


def format(value: int | float) -> str:
    """RFC 8785 number serialization, which is ECMAScript's `Number.prototype.toString`."""
    if isinstance(value, int):
        value = float(value)
    if math.isnan(value):
        return "NaN"
    if value == 0:
        return "0"
    if value < 0:
        return "-" + format(-value)
    if math.isinf(value):
        return "Infinity"
    digits, point = _shortest(value)
    count = len(digits)
    if count <= point <= 21:
        return digits + "0" * (point - count)
    if 0 < point <= 21:
        return f"{digits[:point]}.{digits[point:]}"
    if -6 < point <= 0:
        return "0." + "0" * -point + digits
    exponent = point - 1
    sign = "+" if exponent > 0 else "-"
    fraction = f".{digits[1:]}" if count > 1 else ""
    return f"{digits[0]}{fraction}e{sign}{abs(exponent)}"

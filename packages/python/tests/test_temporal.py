"""Dates, times and timestamps."""

import pytest

from json_to_prql._utils import temporal


@pytest.mark.parametrize("value", ["2024-01-01", "2024-02-29", "2000-02-29", "1999-12-31"])
def test_date(value: str) -> None:
    assert temporal.is_date(value)


@pytest.mark.parametrize(
    "value",
    [
        "2023-02-29",
        "1900-02-29",
        "2024-13-01",
        "2024-00-10",
        "2024-04-31",
        "2024-1-1",
        "24-01-01",
        "2024-01-01 ",
        "2024-01-01\n",
        # Digits, but not ASCII ones.
        "\u0662\u0660\u0662\u0664-\u0660\u0661-\u0660\u0661",
    ],
)
def test_not_a_date(value: str) -> None:
    assert not temporal.is_date(value)


@pytest.mark.parametrize("value", ["00:00", "23:59", "08:30:15", "08:30:15.5", "08:30:15.123456"])
def test_time(value: str) -> None:
    assert temporal.is_time(value)


@pytest.mark.parametrize(
    "value",
    ["24:00", "08:60", "08:30:60", "8:30", "08:30:15.", "08:30:15.1234567", "08:30Z", "08:30\n"],
)
def test_not_a_time(value: str) -> None:
    assert not temporal.is_time(value)


@pytest.mark.parametrize(
    "value",
    [
        "2024-01-01T14:30:00",
        "2024-01-01T14:30:00Z",
        "2024-01-01T14:30:00.123Z",
        "2024-01-01T14:30:00+05:30",
        "2024-01-01T14:30:00.5-03:00",
    ],
)
def test_timestamp(value: str) -> None:
    assert temporal.is_timestamp(value)


@pytest.mark.parametrize(
    "value",
    [
        "2024-01-01",
        "2024-01-01 14:30:00",
        "2024-01-01T14:30",
        "2024-01-01T14:30:00z",
        "2024-01-01T14:30:00+24:00",
        "2024-01-01T14:30:00+05:60",
        "2024-01-01T14:30:00+0530",
        "2024-02-30T14:30:00Z",
        "2024-01-01T14:30:00Z\n",
    ],
)
def test_not_a_timestamp(value: str) -> None:
    assert not temporal.is_timestamp(value)

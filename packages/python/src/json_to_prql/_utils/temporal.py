"""Dates, times and timestamps: the text a document may give for each."""

import re

# `[0-9]`, not `\d`: only ASCII digits are accepted.
_DATE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_TIME = re.compile(r"([0-9]{2}):([0-9]{2})(?::([0-9]{2})(?:\.[0-9]{1,6})?)?")
_OFFSET = re.compile(r"(?:Z|[+-][0-9]{2}:[0-9]{2})\Z")


def _days_in(year: int, month: int) -> int:
    if month == 2:
        return 29 if (year % 4 == 0 and year % 100 != 0) or year % 400 == 0 else 28
    return 30 if month in (4, 6, 9, 11) else 31


def is_date(value: str) -> bool:
    match = _DATE.fullmatch(value)
    if match is None:
        return False
    year, month, day = (int(group) for group in match.groups())
    return 1 <= month <= 12 and 1 <= day <= _days_in(year, month)


def is_time(value: str) -> bool:
    match = _TIME.fullmatch(value)
    if match is None:
        return False
    hours, minutes, seconds = match.groups()
    return int(hours) < 24 and int(minutes) < 60 and int(seconds or 0) < 60


def _is_offset(value: str) -> bool:
    return value == "Z" or (int(value[1:3]) < 24 and int(value[4:6]) < 60)


def is_timestamp(value: str) -> bool:
    separator = value.find("T")
    if separator < 0:
        return False
    time = value[separator + 1 :]
    offset = _OFFSET.search(time)
    if offset is not None:
        if not _is_offset(offset.group()):
            return False
        time = time[: offset.start()]
    # A timestamp always has seconds; a bare time may omit them.
    return is_date(value[:separator]) and len(time) >= 8 and is_time(time)

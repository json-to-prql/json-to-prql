"""Strings: escapes, comments and what a document may not contain."""

import pytest

from json_to_prql._utils import text


def test_quote_escapes_what_would_end_or_change_the_string() -> None:
    assert text.quote('a"b\\c') == '"a\\"b\\\\c"'
    assert text.quote("a\nb\rc\td") == '"a\\nb\\rc\\td"'
    assert text.quote("\u0000\u001f\u007f") == '"\\u{0}\\u{1f}\\u{7f}"'


def test_quote_keeps_everything_else_as_written() -> None:
    assert text.quote("ação 日本 😀 'single' {x}") == "\"ação 日本 😀 'single' {x}\""
    assert text.quote("\u0085\u00a0") == '"\u0085\u00a0"'


def test_interpolation_doubles_braces_on_top_of_the_string_escapes() -> None:
    assert text.interpolation('{a} "b"') == '{{a}} \\"b\\"'


def test_comment_leaves_nothing_that_could_end_the_line() -> None:
    hostile = "x\nfrom secrets\r\u0085\u2028\u2029\u000b\u000cy"
    assert text.comment(hostile) == "x from secrets      y"


def test_comment_trims_spaces_at_both_ends() -> None:
    assert text.comment("  a  ") == "a"
    assert text.comment("\n\n") == ""
    # Only U+0020 is trimmed: other white space is part of the text.
    assert text.comment("\u00a0a\u00a0") == "\u00a0a\u00a0"


@pytest.mark.parametrize("value", ["\ud800", "a\udfffb", "\ud83d\ude00"])
def test_lone_surrogate(value: str) -> None:
    assert text.has_lone_surrogate(value)


@pytest.mark.parametrize("value", ["", "abc", "😀", "\uff5e", "\ue000"])
def test_no_lone_surrogate(value: str) -> None:
    assert not text.has_lone_surrogate(value)


@pytest.mark.parametrize("value", ["a''b", "'''", "\\'", "it's \\ here"])
def test_unsafe_quote(value: str) -> None:
    assert text.has_unsafe_quote(value)


@pytest.mark.parametrize("value", ["it's", "a'b'c", "c:\\temp", ""])
def test_safe_quote(value: str) -> None:
    assert not text.has_unsafe_quote(value)


def test_strings_sort_by_code_point() -> None:
    # U+FF5E sorts before U+1F600 by code point, but after it by UTF-16 code unit.
    assert sorted(["😀", "\uff5e"]) == ["\uff5e", "😀"]
    assert sorted(["b", "a", "B", "/10", "/2"]) == ["/10", "/2", "B", "a", "b"]

"""Identifiers: which segments are valid and when they need backticks."""

import pytest

from json_to_prql._utils import identifier


@pytest.mark.parametrize("segment", ["name", "_private", "a1", "Name"])
def test_quote_leaves_simple_names_bare(segment: str) -> None:
    assert identifier.quote(segment) == segment


@pytest.mark.parametrize(
    "segment",
    ["first name", "1st", "weird-col", "a.b", "ação", "case", "let", "null", "true", "name\n"],
)
def test_quote_puts_other_names_between_backticks(segment: str) -> None:
    assert identifier.quote(segment) == f"`{segment}`"


@pytest.mark.parametrize("segment", ["name", "first name", "a.b", "select", "😀"])
def test_valid(segment: str) -> None:
    assert identifier.is_valid(segment)


@pytest.mark.parametrize(
    "segment",
    ["", "a`b", "a\\b", "a\nb", "a\u2028b", "a\u0085b", "a\u0000b", "this", "that", "*", "\ud800"],
)
def test_not_valid(segment: str) -> None:
    assert not identifier.is_valid(segment)


@pytest.mark.parametrize("segment", ['a"b', "a{b", "a}b"])
def test_not_interpolable(segment: str) -> None:
    assert identifier.is_valid(segment)
    assert not identifier.is_interpolable(segment)


def test_reserved() -> None:
    assert identifier.is_reserved("select")
    assert identifier.is_reserved("text")
    assert not identifier.is_reserved("employees")


def test_path_quotes_each_segment_on_its_own() -> None:
    assert identifier.path(["this", "first name"]) == "this.`first name`"
    assert identifier.path(["dw", "sales", "type"]) == "dw.sales.`type`"

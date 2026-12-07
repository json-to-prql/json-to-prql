"""Every case of the shared suite, as JSON text and as a decoded value."""

import json

import pytest

from json_to_prql import JsonToPrqlError, to_prql, validate
from json_to_prql._utils import decode

from .support import Fixture, load_fixtures, summary

FIXTURES = load_fixtures()
SUCCESSES = [fixture for fixture in FIXTURES if fixture.expected_prql is not None]
FAILURES = [fixture for fixture in FIXTURES if fixture.expected_errors is not None]


def _ids(fixtures: list[Fixture]) -> list[str]:
    return [fixture.name for fixture in fixtures]


def _reordered(value: object) -> object:
    """The same JSON value with the keys of every object in the opposite order."""
    if isinstance(value, dict):
        return {key: _reordered(value[key]) for key in reversed(list(value))}
    if isinstance(value, list):
        return [_reordered(item) for item in value]
    return value


def test_finds_the_shared_suite() -> None:
    assert len(SUCCESSES) > 200
    assert len(FAILURES) > 80
    assert len(SUCCESSES) + len(FAILURES) == len(FIXTURES)


@pytest.mark.parametrize("fixture", SUCCESSES, ids=_ids(SUCCESSES))
class TestDocumentsThatGeneratePrql:
    def test_decoded_value(self, fixture: Fixture) -> None:
        assert validate(fixture.input, fixture.options) == []
        assert to_prql(fixture.input, fixture.options) == fixture.expected_prql

    def test_json_text(self, fixture: Fixture) -> None:
        assert validate(fixture.text, fixture.options) == []
        assert to_prql(fixture.text, fixture.options) == fixture.expected_prql
        assert to_prql(fixture.text.encode(), fixture.options) == fixture.expected_prql

    def test_key_order_does_not_matter(self, fixture: Fixture) -> None:
        assert to_prql(_reordered(fixture.input), fixture.options) == fixture.expected_prql

    def test_input_is_not_modified(self, fixture: Fixture) -> None:
        document = fixture.input
        to_prql(document, fixture.options)
        assert document == fixture.input


@pytest.mark.parametrize("fixture", FAILURES, ids=_ids(FAILURES))
class TestDocumentsThatAreRejected:
    def test_decoded_value(self, fixture: Fixture) -> None:
        errors = validate(fixture.input, fixture.options)
        assert summary(errors) == fixture.expected_errors
        assert all(error.message != "" for error in errors)
        with pytest.raises(JsonToPrqlError) as raised:
            to_prql(fixture.input, fixture.options)
        assert raised.value.errors == errors

    def test_json_text(self, fixture: Fixture) -> None:
        assert summary(validate(fixture.text, fixture.options)) == fixture.expected_errors
        with pytest.raises(JsonToPrqlError) as raised:
            to_prql(fixture.text, fixture.options)
        assert summary(raised.value.errors) == fixture.expected_errors

    def test_key_order_does_not_matter(self, fixture: Fixture) -> None:
        errors = validate(_reordered(fixture.input), fixture.options)
        assert summary(errors) == fixture.expected_errors


@pytest.mark.parametrize("fixture", FIXTURES, ids=_ids(FIXTURES))
def test_both_decoders_agree(fixture: Fixture) -> None:
    assert decode._iterative(fixture.text) == json.loads(fixture.text)

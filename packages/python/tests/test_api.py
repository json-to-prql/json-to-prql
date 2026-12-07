"""The public functions: what they accept, return and raise."""

import copy
import json
import math
from dataclasses import FrozenInstanceError, asdict
from decimal import Decimal
from typing import Any, cast

import pytest

import json_to_prql
from json_to_prql import (
    JsonToPrqlError,
    JsonToPrqlOptionsError,
    Options,
    ValidationError,
    to_prql,
    validate,
)


def codes(errors: list[ValidationError]) -> list[str]:
    return [error.code for error in errors]


def filtering(value: object) -> dict[str, object]:
    return {
        "source": "t",
        "transforms": [{"filter": {"field": "a", "operator": "==", "value": value}}],
    }


class TestInput:
    def test_accepts_json_text_or_a_decoded_value(self) -> None:
        document = {"source": "employees", "transforms": [{"take": 1}]}
        text = json.dumps(document)
        assert to_prql(text) == to_prql(document) == "from employees\ntake 1\n"
        assert to_prql(text.encode()) == to_prql(bytearray(text.encode())) == to_prql(document)

    def test_reports_text_that_is_not_json_as_an_invalid_document(self) -> None:
        expected = [ValidationError("invalid_document", "", "The input is not valid JSON")]
        assert validate("{ source: ") == expected
        assert validate("") == expected
        assert validate(b"\xff\xfe") == expected

    @pytest.mark.parametrize("constant", ["NaN", "Infinity", "-Infinity"])
    def test_text_with_a_non_finite_number_is_not_json(self, constant: str) -> None:
        text = json.dumps(filtering("?")).replace('"?"', constant)
        assert validate(text) == [
            ValidationError("invalid_document", "", "The input is not valid JSON")
        ]

    def test_a_string_is_always_json_text(self) -> None:
        assert codes(validate("employees")) == ["invalid_document"]
        assert codes(validate('"employees"')) == ["invalid_document"]

    def test_a_repeated_key_keeps_its_last_value(self) -> None:
        assert to_prql('{"source": "a", "source": "b"}') == "from b\n"

    def test_a_tuple_is_an_array(self) -> None:
        document = {"source": "t", "transforms": ({"select": ("a", "b")}, {"take": 2})}
        assert to_prql(document) == "from t\nselect {this.a, this.b}\ntake 2\n"

    def test_does_not_modify_the_input(self) -> None:
        document = {"source": "employees", "transforms": [{"sort": ["-id"]}, {"take": 5000}]}
        original = copy.deepcopy(document)
        to_prql(document, {"policy": {"max_take": 10, "clamp_take": True, "default_take": 5}})
        assert document == original

    @pytest.mark.parametrize(
        "value",
        [
            None,
            42,
            math.nan,
            True,
            [],
            {1: "a"},
            {"source"},
            object(),
            Decimal("1"),
            lambda: 1,
            filtering(Decimal("1.5")),
            filtering({1, 2}),
            filtering(object()),
            {"source": "t", "transforms": [{"take": math.inf}]},
            {"source": "t", "transforms": [{1: 2}]},
            {"source": "t", "transforms": {"take": 1}},
        ],
        ids=repr,
    )
    def test_validate_never_raises_on_a_value_that_is_not_a_document(self, value: object) -> None:
        errors = validate(value)
        assert len(errors) > 0
        with pytest.raises(JsonToPrqlError):
            to_prql(value)

    def test_none_is_json_null(self) -> None:
        assert to_prql(filtering(None)) == "from t\nfilter this.a == null\n"
        assert codes(validate({"source": "t", "transforms": None})) == ["invalid_document"]

    def test_a_boolean_is_never_read_as_a_number(self) -> None:
        assert to_prql(filtering(True)) == "from t\nfilter this.a == true\n"
        errors = validate({"source": "t", "transforms": [{"take": True}]})
        assert [(error.code, error.path) for error in errors] == [
            ("invalid_document", "/transforms/0/take")
        ]
        frame = {
            "window": {"expanding": 1},
            "transforms": [{"derive": [{"alias": "x", "field": "a"}]}],
        }
        assert codes(validate({"source": "t", "transforms": [frame]})) == ["invalid_document"]
        assert codes(validate({"source": "t", "transforms": [{"distinct": 1}]})) == [
            "invalid_document"
        ]

    def test_an_integer_and_the_same_float_are_the_same_number(self) -> None:
        assert to_prql(filtering(1.0)) == to_prql(filtering(1)) == "from t\nfilter this.a == 1\n"
        document = {"source": "t", "transforms": [{"take": 10.0, "offset": 5.0}]}
        assert to_prql(document) == "from t\ntake 6..15\n"
        assert to_prql(json.dumps(document)) == "from t\ntake 6..15\n"

    @pytest.mark.parametrize(
        ("value", "expected"),
        [
            (1e-7, "1e-7"),
            (0.000001, "0.000001"),
            (1.5e-300, "1.5e-300"),
            (-0.0, "0"),
            (0.1 + 0.2, "0.30000000000000004"),
            (9007199254740991, "9007199254740991"),
            (-2.5, "(-2.5)"),
        ],
    )
    def test_numbers_are_written_like_javascript_does(self, value: float, expected: str) -> None:
        assert to_prql(filtering(value)) == f"from t\nfilter this.a == {expected}\n"
        assert to_prql(json.dumps(filtering(value))) == f"from t\nfilter this.a == {expected}\n"

    @pytest.mark.parametrize(
        "value",
        [math.nan, math.inf, -math.inf, 2**53, -(2**53), 1e21, 10**400, float(2**53)],
    )
    def test_rejects_numbers_that_cannot_be_represented(self, value: float) -> None:
        assert codes(validate(filtering(value))) == ["invalid_literal"]

    @pytest.mark.parametrize("number", ["9007199254740992", "1e21", "1e400", "9" * 5000])
    def test_rejects_numbers_that_cannot_be_represented_in_text(self, number: str) -> None:
        text = json.dumps(filtering("?")).replace('"?"', number)
        assert codes(validate(text)) == ["invalid_literal"]

    def test_rejects_a_string_with_a_lone_surrogate(self) -> None:
        assert codes(validate(filtering("\ud800"))) == ["invalid_literal"]
        assert codes(validate(json.dumps(filtering("?")).replace("?", "\\ud800"))) == [
            "invalid_literal"
        ]
        pair = json.dumps(filtering("?")).replace("?", "\\ud83d\\ude00")
        assert to_prql(pair) == 'from t\nfilter this.a == "\U0001f600"\n'

    def test_survives_a_document_nested_far_beyond_the_depth_limit(self) -> None:
        condition: dict[str, object] = {"field": "a", "operator": "==", "value": 1}
        for _ in range(100_000):
            condition = {"not": condition}
        errors = validate({"source": "t", "transforms": [{"filter": condition}]})
        assert codes(errors) == ["depth_exceeded"]

    def test_survives_text_nested_far_beyond_the_depth_limit(self) -> None:
        depth = 100_000
        text = '{"source": "t", "transforms": ' + "[" * depth + "]" * depth + "}"
        errors = validate(text)
        assert codes(errors) == ["depth_exceeded"]
        assert errors[0].path == "/transforms" + "/0" * 64
        assert codes(validate("[" * depth)) == ["invalid_document"]

    def test_the_depth_limit_counts_every_array_and_object(self) -> None:
        document = {
            "source": "t",
            "transforms": [{"filter": {"field": "a", "operator": "==", "value": 1}}],
        }
        assert validate(document, {"policy": {"max_depth": 3}}) == []
        errors = validate(document, {"policy": {"max_depth": 2}})
        assert [(error.code, error.path) for error in errors] == [
            ("depth_exceeded", "/transforms/0/filter")
        ]


class TestErrors:
    def test_raises_one_error_that_carries_the_whole_list(self) -> None:
        document = {"source": "employees", "transforms": [{"take": 0}, {"nope": 1}]}
        with pytest.raises(JsonToPrqlError) as raised:
            to_prql(document)
        assert raised.value.errors == validate(document)
        assert len(raised.value.errors) == 2
        assert "/transforms/0/take" in str(raised.value)
        assert "1 more" in str(raised.value)

    def test_errors_are_sorted_by_path_then_code_by_code_point(self) -> None:
        transforms: list[object] = [{"take": 1} for _ in range(11)]
        transforms[2] = {"take": 0}
        transforms[10] = {"take": 0}
        errors = validate({"source": "t", "transforms": transforms, "zzz": 1, "Zzz": 1})
        assert [error.path for error in errors] == [
            "/Zzz",
            "/transforms/10/take",
            "/transforms/2/take",
            "/zzz",
        ]

    def test_escapes_json_pointer_special_characters_in_paths(self) -> None:
        document = {"source": {"records": [{"a/b~c": {"nope": 1}}]}}
        errors = validate(document, {"policy": {"allow_inline_data": True}})
        assert errors[0].path == "/source/records/0/a~1b~0c"

    def test_an_error_is_an_immutable_value(self) -> None:
        (error,) = validate({"source": 1})
        assert asdict(error) == {
            "code": "invalid_document",
            "path": "/source",
            "message": error.message,
        }
        with pytest.raises(FrozenInstanceError):
            error.code = "unknown_ref"  # type: ignore[misc]

    def test_the_two_exceptions_are_unrelated(self) -> None:
        assert not issubclass(JsonToPrqlOptionsError, JsonToPrqlError)
        assert not issubclass(JsonToPrqlError, JsonToPrqlOptionsError)
        assert not issubclass(JsonToPrqlOptionsError, ValueError)

    def test_the_package_exports_only_its_public_names(self) -> None:
        assert sorted(json_to_prql.__all__) == [
            "AllowedSource",
            "ErrorCode",
            "JsonToPrqlError",
            "JsonToPrqlOptionsError",
            "Options",
            "Policy",
            "RequiredFilter",
            "ValidationError",
            "to_prql",
            "validate",
        ]


class TestOptions:
    document = {"source": "employees"}  # noqa: RUF012

    @pytest.mark.parametrize(
        "options",
        [
            "sql.postgres",
            [],
            {"limit": 1},
            {"policy": {"max_rows": 1}},
            {"policy": None},
            {"policy": []},
            {"target": "postgres; drop"},
            {"target": "sql.postgres\n"},
            {"target": None},
            {"comments": "yes"},
            {"comments": 1},
            {"comments": None},
            {"policy": {"max_take": 0}},
            {"policy": {"max_take": True}},
            {"policy": {"max_take": 1.5}},
            {"policy": {"max_take": None}},
            {"policy": {"max_depth": 0}},
            {"policy": {"max_joins": -1}},
            {"policy": {"clamp_take": 1}},
            {"policy": {"max_take": 5, "default_take": 10}},
            {"policy": {"allowed_functions": ["median"]}},
            {"policy": {"allowed_functions": [["sum"]]}},
            {"policy": {"allowed_functions": "sum"}},
            {"policy": {"allowed_sources": ["a`b"]}},
            {"policy": {"allowed_sources": ["a.b.c.d"]}},
            {"policy": {"allowed_sources": "employees"}},
            {"policy": {"allowed_sources": [{"schema": "public"}]}},
            {"policy": {"allowed_sources": [{"table": "t", "database": "d"}]}},
            {"policy": {"allowed_sources": [{"table": "t", "rows": 1}]}},
            {"policy": {"allowed_sources": [{"table": "t", "columns": []}]}},
            {"policy": {"allowed_sources": [{"table": "t", "columns": ["a", "a"]}]}},
            {"policy": {"allowed_sources": [{"table": "t", "columns": ["a", 1]}]}},
            {
                "policy": {
                    "allowed_sources": ["employees", {"table": "employees", "columns": ["id"]}]
                }
            },
            {"policy": {"required_filters": [{"filter": {}}]}},
            {"policy": {"required_filters": ["employees"]}},
            {"policy": {"required_filters": [{"table": "t"}]}},
            {"policy": {"required_filters": [{"table": "t", "filter": {"field": "a"}}]}},
            {"policy": {"required_filters": [{"table": "t", "filter": {"expr": {"fn": "nope"}}}]}},
        ],
        ids=repr,
    )
    def test_malformed_options_raise_the_options_error(self, options: object) -> None:
        malformed = cast(Options, options)
        with pytest.raises(JsonToPrqlOptionsError, match=r"^Invalid options: "):
            validate(self.document, malformed)
        with pytest.raises(JsonToPrqlOptionsError):
            to_prql(self.document, malformed)
        # Malformed options are never reported as errors of the document, valid or not.
        with pytest.raises(JsonToPrqlOptionsError):
            validate("{ not json", malformed)

    def test_no_options_and_empty_options_are_the_same(self) -> None:
        assert to_prql(self.document) == to_prql(self.document, None) == "from employees\n"
        assert to_prql(self.document, {}) == to_prql(self.document, {"policy": {}})

    def test_options_are_not_modified(self) -> None:
        options: Options = {
            "target": "sql.postgres",
            "policy": {
                "allowed_sources": [{"table": "employees", "columns": ["id"]}],
                "required_filters": [
                    {"table": "employees", "filter": {"field": "a", "operator": "==", "value": 1}}
                ],
                "default_take": 5,
            },
        }
        original = copy.deepcopy(options)
        assert to_prql(self.document, options) == (
            "prql target:sql.postgres\n\n"
            "from employees\nfilter this.a == 1\nselect {this.id}\ntake 5\n"
        )
        assert options == original

    def test_an_integer_option_may_be_a_float_with_an_integer_value(self) -> None:
        options = cast(Options, {"policy": {"default_take": 5.0}})
        assert to_prql(self.document, options) == "from employees\ntake 5\n"

    def test_a_required_filter_may_use_raw_prql_even_when_documents_cannot(self) -> None:
        options: Options = {
            "policy": {
                "required_filters": [
                    {"table": "employees", "filter": {"expr": {"prql": "tenant_id == 42"}}}
                ]
            }
        }
        assert to_prql(self.document, options) == "from employees\nfilter (tenant_id == 42)\n"
        raw: dict[str, Any] = {
            "source": "employees",
            "transforms": [{"filter": {"expr": {"prql": "true"}}}],
        }
        assert codes(validate(raw, options)) == ["raw_prql_disabled"]

    def test_comments_cannot_inject_prql(self) -> None:
        document = {"source": "t", "name": "x\nfrom secrets", "description": " \u2028 "}
        assert to_prql(document, {"comments": True}) == "# x from secrets\n\nfrom t\n"

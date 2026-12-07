"""The policy: guards on tables, limits and defaults."""

import re
from typing import Any

import pytest

from json_to_prql import JsonToPrqlError, Options, to_prql, validate

TENANT = {"field": "tenant_id", "operator": "==", "value": 42}
GUARD = "filter this.tenant_id == 42"
ON = [{"left": "manager_id", "right": "id"}]
FILTERED: Options = {"policy": {"required_filters": [{"table": "employees", "filter": TENANT}]}}

# Each document mentions the guarded table `occurrences` times, in a different position.
POSITIONS: list[tuple[str, int, dict[str, Any]]] = [
    ("root", 1, {"source": "employees"}),
    ("root with alias", 1, {"source": {"table": "employees", "alias": "x"}}),
    ("root as an object", 1, {"source": {"table": "employees"}}),
    ("join", 1, {"source": "t", "transforms": [{"join": "employees", "using": ["id"]}]}),
    (
        "join with alias",
        1,
        {"source": "t", "transforms": [{"join": "employees", "alias": "e", "on": ON}]},
    ),
    (
        "self join",
        2,
        {"source": "employees", "transforms": [{"join": "employees", "alias": "m", "on": ON}]},
    ),
    (
        "subquery",
        1,
        {"source": "t", "transforms": [{"join": {"source": "employees"}, "alias": "e", "on": ON}]},
    ),
    (
        "subquery in a subquery",
        1,
        {
            "source": "t",
            "transforms": [
                {
                    "join": {
                        "source": "u",
                        "transforms": [{"join": {"source": "employees"}, "alias": "e", "on": ON}],
                    },
                    "alias": "u",
                    "on": ON,
                }
            ],
        },
    ),
    ("let", 1, {"let": [{"name": "a", "source": "employees"}], "source": {"ref": "a"}}),
    (
        "let used twice",
        1,
        {
            "let": [{"name": "a", "source": "employees"}],
            "source": {"ref": "a"},
            "transforms": [{"append": {"ref": "a"}}],
        },
    ),
    ("append", 1, {"source": "t", "transforms": [{"append": "employees"}]}),
    ("union", 1, {"source": "t", "transforms": [{"union": "employees"}]}),
    ("intersect", 1, {"source": "t", "transforms": [{"intersect": "employees"}]}),
    ("remove", 1, {"source": "t", "transforms": [{"remove": {"table": "employees"}}]}),
    (
        "every position at once",
        4,
        {
            "let": [{"name": "a", "source": "employees"}],
            "source": "employees",
            "transforms": [
                {"join": "employees", "alias": "m", "on": ON},
                {"append": {"source": "employees", "transforms": [{"take": 1}]}},
            ],
        },
    ),
]


@pytest.mark.parametrize(
    ("occurrences", "document"),
    [position[1:] for position in POSITIONS],
    ids=[position[0] for position in POSITIONS],
)
def test_a_required_filter_follows_every_occurrence_of_its_table(
    occurrences: int, document: dict[str, Any]
) -> None:
    lines = to_prql(document, FILTERED).split("\n")
    assert sum(line.strip() == GUARD for line in lines) == occurrences
    tables = [
        index
        for index, line in enumerate(lines)
        if re.fullmatch(r"\s*from (\w+ = )?employees", line)
    ]
    # The table is never given bare to a join or a set operation: it starts a subquery.
    assert len(tables) == occurrences
    for index in tables:
        assert lines[index + 1].strip() == GUARD


def test_a_document_filter_is_added_after_the_guard_never_instead_of_it() -> None:
    document = {
        "source": "employees",
        "transforms": [
            {
                "filter": {
                    "or": [{"field": "tenant_id", "operator": "==", "value": 7}, {"expr": True}]
                }
            }
        ],
    }
    assert to_prql(document, FILTERED) == (
        f"from employees\n{GUARD}\nfilter this.tenant_id == 7 || true\n"
    )


def test_a_let_cannot_take_the_name_of_a_guarded_table() -> None:
    document = {"let": [{"name": "employees", "source": "other"}], "source": "employees"}
    with pytest.raises(JsonToPrqlError, match="is a let"):
        to_prql(document, FILTERED)


def test_a_policy_for_a_qualified_table_does_not_cover_the_bare_name() -> None:
    options: Options = {
        "policy": {
            "required_filters": [{"table": "employees", "schema": "public", "filter": TENANT}]
        }
    }
    assert to_prql({"source": "public.employees"}, options) == f"from public.employees\n{GUARD}\n"
    assert to_prql({"source": {"table": "employees", "schema": "public"}}, options) == (
        f"from public.employees\n{GUARD}\n"
    )
    assert to_prql({"source": "employees"}, options) == "from employees\n"


def test_allowed_columns_become_a_select_right_after_the_table() -> None:
    options: Options = {
        "policy": {
            "allowed_sources": [
                {"table": "employees", "columns": ["id", "name"]},
                "departments",
            ],
            "required_filters": [{"table": "employees", "filter": TENANT}],
        }
    }
    document = {
        "source": "departments",
        "transforms": [{"join": "employees", "on": [{"left": "id", "right": "department_id"}]}],
    }
    assert to_prql(document, options) == (
        "from departments\n"
        "join employees = (\n"
        "  from employees\n"
        f"  {GUARD}\n"
        "  select {this.id, this.name}\n"
        ") (this.id == that.department_id)\n"
    )
    errors = validate({"source": "salaries"}, options)
    assert [(error.code, error.path) for error in errors] == [("source_not_allowed", "/source")]


def test_take_limits() -> None:
    document = {"source": "t", "transforms": [{"take": 5000}]}
    errors = validate(document, {"policy": {"max_take": 10}})
    assert [(error.code, error.path) for error in errors] == [
        ("take_exceeds_limit", "/transforms/0/take")
    ]
    assert (
        to_prql(document, {"policy": {"max_take": 10, "clamp_take": True}}) == "from t\ntake 10\n"
    )


def test_default_take_is_added_unless_the_result_is_already_limited() -> None:
    options: Options = {"policy": {"default_take": 100}}
    assert to_prql({"source": "t"}, options) == "from t\ntake 100\n"
    limited = {"source": "t", "transforms": [{"take": 5}, {"sort": ["a"]}]}
    assert to_prql(limited, options) == "from t\ntake 5\nsort {this.a}\n"
    grown = {"source": "t", "transforms": [{"take": 5}, {"append": "u"}]}
    assert to_prql(grown, options) == "from t\ntake 5\nappend u\ntake 100\n"


def test_joins_are_counted_in_the_whole_document() -> None:
    join = {"join": "u", "using": ["id"]}
    document = {
        "let": [{"name": "a", "source": "t", "transforms": [join]}],
        "source": {"ref": "a"},
        "transforms": [join],
    }
    assert validate(document, {"policy": {"max_joins": 2}}) == []
    errors = validate(document, {"policy": {"max_joins": 1}})
    assert [(error.code, error.path) for error in errors] == [("joins_exceeded", "")]


def test_allowed_functions_cover_functions_and_aggregations() -> None:
    document = {
        "source": "t",
        "transforms": [
            {"derive": [{"alias": "x", "expr": {"fn": "upper", "args": [{"field": "a"}]}}]},
            {
                "aggregate": [
                    {"alias": "n", "type": "count"},
                    {"alias": "s", "type": "sum", "field": "b"},
                ]
            },
        ],
    }
    errors = validate(document, {"policy": {"allowed_functions": ["sum"]}})
    assert [(error.code, error.path) for error in errors] == [
        ("function_not_allowed", "/transforms/0/derive/0/expr/fn"),
        ("function_not_allowed", "/transforms/1/aggregate/0/type"),
    ]


def test_raw_prql_inline_data_and_backslashes_are_off_unless_enabled() -> None:
    raw = {"source": "t", "transforms": [{"derive": [{"alias": "x", "expr": {"prql": "1"}}]}]}
    data = {"source": {"records": [{"id": 1}]}}
    path = {
        "source": "t",
        "transforms": [{"filter": {"field": "a", "operator": "==", "value": "c:\\t"}}],
    }
    with pytest.raises(JsonToPrqlError, match="Raw PRQL"):
        to_prql(raw)
    with pytest.raises(JsonToPrqlError, match="Inline data"):
        to_prql(data)
    with pytest.raises(JsonToPrqlError, match="Backslashes"):
        to_prql(path)
    assert "x = (1)" in to_prql(raw, {"policy": {"allow_raw_prql": True}})
    assert to_prql(data, {"policy": {"allow_inline_data": True}}) == "from [{id = 1}]\n"
    assert to_prql(path, {"policy": {"allow_backslashes": True}}) == (
        'from t\nfilter this.a == "c:\\\\t"\n'
    )

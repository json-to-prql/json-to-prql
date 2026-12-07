//! The options: malformed ones fail loudly, and the policy guards, limits and defaults.

use json_to_prql::{Error, to_prql, to_prql_str, validate, validate_str};
use serde_json::{Value, json};

const GUARD: &str = "filter this.tenant_id == 42";

fn tenant() -> Value {
    json!({ "field": "tenant_id", "operator": "==", "value": 42 })
}

fn on() -> Value {
    json!([{ "left": "manager_id", "right": "id" }])
}

fn filtered() -> Value {
    json!({ "policy": { "required_filters": [{ "table": "employees", "filter": tenant() }] } })
}

fn prql(document: &Value, options: &Value) -> String {
    to_prql(document, Some(options)).unwrap_or_else(|error| panic!("{document}: {error}"))
}

fn found(document: &Value, options: &Value) -> Vec<(&'static str, String)> {
    validate(document, Some(options))
        .expect("valid options")
        .into_iter()
        .map(|error| (error.code.as_str(), error.path))
        .collect()
}

/// The first message of the errors `to_prql` returns without options.
fn message(document: &Value) -> String {
    match to_prql(document, None) {
        Err(Error::InvalidDocument(errors)) => errors[0].message.clone(),
        other => panic!("expected an invalid document, found {other:?}"),
    }
}

mod malformed {
    use super::*;

    fn malformed() -> Vec<Value> {
        vec![
            json!("sql.postgres"),
            json!([]),
            json!(null),
            json!(1),
            json!({ "limit": 1 }),
            json!({ "policy": { "max_rows": 1 } }),
            json!({ "policy": null }),
            json!({ "policy": [] }),
            json!({ "target": "postgres; drop" }),
            json!({ "target": "sql.postgres\n" }),
            json!({ "target": "sql." }),
            json!({ "target": "sql.Postgres" }),
            json!({ "target": "SQL.postgres" }),
            json!({ "target": null }),
            json!({ "comments": "yes" }),
            json!({ "comments": 1 }),
            json!({ "comments": null }),
            json!({ "policy": { "max_take": 0 } }),
            json!({ "policy": { "max_take": true } }),
            json!({ "policy": { "max_take": 1.5 } }),
            json!({ "policy": { "max_take": null } }),
            json!({ "policy": { "max_take": "10" } }),
            json!({ "policy": { "max_take": 9_007_199_254_740_992_u64 } }),
            json!({ "policy": { "max_depth": 0 } }),
            json!({ "policy": { "max_joins": -1 } }),
            json!({ "policy": { "clamp_take": 1 } }),
            json!({ "policy": { "allow_raw_prql": "true" } }),
            json!({ "policy": { "max_take": 5, "default_take": 10 } }),
            json!({ "policy": { "allowed_functions": ["median"] } }),
            json!({ "policy": { "allowed_functions": [["sum"]] } }),
            json!({ "policy": { "allowed_functions": "sum" } }),
            json!({ "policy": { "allowed_sources": ["a`b"] } }),
            json!({ "policy": { "allowed_sources": ["a.b.c.d"] } }),
            json!({ "policy": { "allowed_sources": ["a..b"] } }),
            json!({ "policy": { "allowed_sources": "employees" } }),
            json!({ "policy": { "allowed_sources": [1] } }),
            json!({ "policy": { "allowed_sources": [{ "schema": "public" }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "database": "d" }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": 1 }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "rows": 1 }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "columns": [] }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "columns": "a" }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "columns": ["a", "a"] }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "columns": ["a", 1] }] } }),
            json!({ "policy": { "allowed_sources": [{ "table": "t", "columns": ["a", "this"] }] } }),
            json!({
                "policy": {
                    "allowed_sources": ["employees", { "table": "employees", "columns": ["id"] }]
                }
            }),
            json!({ "policy": { "allowed_sources": ["public.t", { "table": "t", "schema": "public" }] } }),
            json!({ "policy": { "required_filters": {} } }),
            json!({ "policy": { "required_filters": [{ "filter": {} }] } }),
            json!({ "policy": { "required_filters": ["employees"] } }),
            json!({ "policy": { "required_filters": [{ "table": "t" }] } }),
            json!({ "policy": { "required_filters": [{ "table": "t", "filter": null }] } }),
            json!({ "policy": { "required_filters": [{ "table": "t", "filter": tenant(), "x": 1 }] } }),
            json!({ "policy": { "required_filters": [{ "table": "t", "filter": { "field": "a" } }] } }),
            json!({
                "policy": {
                    "required_filters": [{ "table": "t", "filter": { "expr": { "fn": "nope" } } }]
                }
            }),
        ]
    }

    #[test]
    fn malformed_options_are_the_options_error() {
        let document = json!({ "source": "employees" });
        for options in malformed() {
            let error = validate(&document, Some(&options))
                .expect_err(&format!("{options} must be rejected"));
            assert!(
                error.to_string().starts_with("Invalid options: "),
                "{options}: {error}"
            );
            assert!(
                error.message().len() > "Invalid options: ".len(),
                "{options}"
            );
            assert_eq!(
                to_prql(&document, Some(&options)),
                Err(Error::InvalidOptions(error.clone())),
                "{options}"
            );
            let text = options.to_string();
            assert_eq!(
                validate_str(&document.to_string(), Some(&text)),
                Err(error.clone()),
                "{options}"
            );
            // Malformed options are never reported as errors of the document, valid or not.
            assert_eq!(
                validate(&json!({ "source": 1 }), Some(&options)),
                Err(error.clone()),
                "{options}"
            );
            assert_eq!(
                validate_str("{ not json", Some(&text)),
                Err(error.clone()),
                "{options}"
            );
            assert_eq!(
                to_prql_str("{ not json", Some(&text)),
                Err(Error::InvalidOptions(error)),
                "{options}"
            );
        }
    }

    #[test]
    fn options_text_that_is_not_json_is_the_options_error() {
        for options in [
            "",
            "{ policy: {} }",
            "{\"policy\": {}} x",
            "{\"target\": NaN}",
        ] {
            let error = validate_str("{\"source\": \"t\"}", Some(options)).unwrap_err();
            assert!(
                error.to_string().starts_with("Invalid options: "),
                "{options:?}: {error}"
            );
            assert_eq!(
                to_prql_str("{ not json", Some(options)),
                Err(Error::InvalidOptions(error)),
                "{options:?}"
            );
        }
    }

    #[test]
    fn options_text_follows_the_rules_of_the_document_text() {
        let document = "{\"source\": \"employees\"}";
        // A repeated key keeps its last value.
        let options = r#"{ "policy": { "default_take": 1, "default_take": 7 } }"#;
        assert_eq!(
            to_prql_str(document, Some(options)).unwrap(),
            "from employees\ntake 7\n"
        );
        let options = r#"{ "policy": { "default_take": 5.0 } }"#;
        assert_eq!(
            to_prql_str(document, Some(options)).unwrap(),
            "from employees\ntake 5\n"
        );
        for options in [
            r#"{ "policy": { "default_take": 9007199254740993 } }"#,
            r#"{ "policy": { "allowed_sources": ["t\ud800"] } }"#,
            r#"{ "policy": { "allowed_sources": [{ "table": "t", "columns": ["\ud800"] }] } }"#,
            r#"{ "target": "sql.\ud800" }"#,
        ] {
            assert!(validate_str(document, Some(options)).is_err(), "{options}");
        }
    }

    #[test]
    fn options_nested_too_deeply_are_malformed() {
        let mut condition = tenant();
        for _ in 0..200 {
            condition = json!({ "not": condition });
        }
        let options =
            json!({ "policy": { "required_filters": [{ "table": "t", "filter": condition }] } });
        let document = json!({ "source": "t" });
        assert!(validate(&document, Some(&options)).is_err());
        assert!(validate_str(&document.to_string(), Some(&options.to_string())).is_err());
        let text = format!(
            "{{\"policy\": {}{}}}",
            "[".repeat(200_000),
            "]".repeat(200_000)
        );
        assert!(validate_str(&document.to_string(), Some(&text)).is_err());
    }
}

#[test]
fn no_options_and_empty_options_are_the_same() {
    let document = json!({ "source": "employees" });
    assert_eq!(to_prql(&document, None).unwrap(), "from employees\n");
    assert_eq!(prql(&document, &json!({})), "from employees\n");
    assert_eq!(
        prql(&document, &json!({ "policy": {} })),
        "from employees\n"
    );
    assert_eq!(
        to_prql_str(&document.to_string(), Some("{}")).unwrap(),
        "from employees\n"
    );
}

#[test]
fn options_are_not_modified() {
    let options = json!({
        "target": "sql.postgres",
        "policy": {
            "allowed_sources": [{ "table": "employees", "columns": ["id"] }],
            "required_filters": [
                { "table": "employees", "filter": { "field": "a", "operator": "==", "value": 1 } }
            ],
            "default_take": 5
        }
    });
    let original = options.clone();
    assert_eq!(
        prql(&json!({ "source": "employees" }), &options),
        "prql target:sql.postgres\n\nfrom employees\nfilter this.a == 1\nselect {this.id}\ntake 5\n"
    );
    assert_eq!(options, original);
}

#[test]
fn an_integer_option_may_be_a_float_with_an_integer_value() {
    let options = json!({ "policy": { "default_take": 5.0 } });
    assert_eq!(
        prql(&json!({ "source": "employees" }), &options),
        "from employees\ntake 5\n"
    );
}

#[test]
fn a_required_filter_may_use_raw_prql_even_when_documents_cannot() {
    let options = json!({
        "policy": {
            "required_filters": [
                { "table": "employees", "filter": { "expr": { "prql": "tenant_id == 42" } } }
            ]
        }
    });
    assert_eq!(
        prql(&json!({ "source": "employees" }), &options),
        "from employees\nfilter (tenant_id == 42)\n"
    );
    let raw = json!({
        "source": "employees",
        "transforms": [{ "filter": { "expr": { "prql": "true" } } }]
    });
    assert_eq!(
        found(&raw, &options),
        [(
            "raw_prql_disabled",
            String::from("/transforms/0/filter/expr")
        )]
    );
}

#[test]
fn comments_cannot_inject_prql() {
    let document = json!({ "source": "t", "name": "x\nfrom secrets", "description": " \u{2028} " });
    assert_eq!(
        prql(&document, &json!({ "comments": true })),
        "# x from secrets\n\nfrom t\n"
    );
    let document = json!({ "source": "t", "name": " a ", "description": "b\r\nc" });
    assert_eq!(
        prql(&document, &json!({ "comments": true })),
        "# a\n# b  c\n\nfrom t\n"
    );
    assert_eq!(prql(&document, &json!({})), "from t\n");
}

#[test]
fn a_required_filter_follows_every_occurrence_of_its_table() {
    // Each document mentions the guarded table a number of times, in a different position.
    let positions = [
        ("root", 1, json!({ "source": "employees" })),
        (
            "root with alias",
            1,
            json!({ "source": { "table": "employees", "alias": "x" } }),
        ),
        (
            "root as an object",
            1,
            json!({ "source": { "table": "employees" } }),
        ),
        (
            "join",
            1,
            json!({ "source": "t", "transforms": [{ "join": "employees", "using": ["id"] }] }),
        ),
        (
            "join with alias",
            1,
            json!({ "source": "t", "transforms": [{ "join": "employees", "alias": "e", "on": on() }] }),
        ),
        (
            "self join",
            2,
            json!({
                "source": "employees",
                "transforms": [{ "join": "employees", "alias": "m", "on": on() }]
            }),
        ),
        (
            "subquery",
            1,
            json!({
                "source": "t",
                "transforms": [{ "join": { "source": "employees" }, "alias": "e", "on": on() }]
            }),
        ),
        (
            "subquery in a subquery",
            1,
            json!({
                "source": "t",
                "transforms": [{
                    "join": {
                        "source": "u",
                        "transforms": [{ "join": { "source": "employees" }, "alias": "e", "on": on() }]
                    },
                    "alias": "u",
                    "on": on()
                }]
            }),
        ),
        (
            "let",
            1,
            json!({ "let": [{ "name": "a", "source": "employees" }], "source": { "ref": "a" } }),
        ),
        (
            "let used twice",
            1,
            json!({
                "let": [{ "name": "a", "source": "employees" }],
                "source": { "ref": "a" },
                "transforms": [{ "append": { "ref": "a" } }]
            }),
        ),
        (
            "append",
            1,
            json!({ "source": "t", "transforms": [{ "append": "employees" }] }),
        ),
        (
            "union",
            1,
            json!({ "source": "t", "transforms": [{ "union": "employees" }] }),
        ),
        (
            "intersect",
            1,
            json!({ "source": "t", "transforms": [{ "intersect": "employees" }] }),
        ),
        (
            "remove",
            1,
            json!({ "source": "t", "transforms": [{ "remove": { "table": "employees" } }] }),
        ),
        (
            "every position at once",
            4,
            json!({
                "let": [{ "name": "a", "source": "employees" }],
                "source": "employees",
                "transforms": [
                    { "join": "employees", "alias": "m", "on": on() },
                    { "append": { "source": "employees", "transforms": [{ "take": 1 }] } }
                ]
            }),
        ),
    ];
    for (name, occurrences, document) in positions {
        let text = prql(&document, &filtered());
        let lines: Vec<&str> = text.split('\n').map(str::trim).collect();
        let guards = lines.iter().filter(|line| **line == GUARD).count();
        assert_eq!(guards, occurrences, "{name}:\n{text}");
        // The table is never given bare to a join or a set operation: it starts a subquery.
        let tables: Vec<usize> = (0..lines.len())
            .filter(|index| {
                lines[*index].starts_with("from ")
                    && (lines[*index] == "from employees"
                        || lines[*index].ends_with(" = employees"))
            })
            .collect();
        assert_eq!(tables.len(), occurrences, "{name}:\n{text}");
        for index in tables {
            assert_eq!(lines[index + 1], GUARD, "{name}:\n{text}");
        }
    }
}

#[test]
fn a_join_without_alias_keeps_the_table_name_for_its_guarded_subquery() {
    let document =
        json!({ "source": "t", "transforms": [{ "join": "public.employees", "using": ["id"] }] });
    let options = json!({
        "policy": { "required_filters": [{ "table": "employees", "schema": "public", "filter": tenant() }] }
    });
    assert_eq!(
        prql(&document, &options),
        format!("from t\njoin employees = (\n  from public.employees\n  {GUARD}\n) (==id)\n")
    );
    let document = json!({ "source": "t", "transforms": [{ "join": "u", "using": ["id"] }] });
    assert_eq!(prql(&document, &options), "from t\njoin u (==id)\n");
}

#[test]
fn a_document_filter_is_added_after_the_guard_never_instead_of_it() {
    let document = json!({
        "source": "employees",
        "transforms": [{
            "filter": {
                "or": [{ "field": "tenant_id", "operator": "==", "value": 7 }, { "expr": true }]
            }
        }]
    });
    assert_eq!(
        prql(&document, &filtered()),
        format!("from employees\n{GUARD}\nfilter this.tenant_id == 7 || true\n")
    );
}

#[test]
fn a_let_cannot_take_the_name_of_a_guarded_table() {
    let document =
        json!({ "let": [{ "name": "employees", "source": "other" }], "source": "employees" });
    assert_eq!(
        found(&document, &filtered()),
        [("duplicate_name", String::from("/source"))]
    );
}

#[test]
fn a_policy_for_a_qualified_table_does_not_cover_the_bare_name() {
    let options = json!({
        "policy": {
            "required_filters": [{ "table": "employees", "schema": "public", "filter": tenant() }]
        }
    });
    let guarded = format!("from public.employees\n{GUARD}\n");
    assert_eq!(
        prql(&json!({ "source": "public.employees" }), &options),
        guarded
    );
    assert_eq!(
        prql(
            &json!({ "source": { "table": "employees", "schema": "public" } }),
            &options
        ),
        guarded
    );
    assert_eq!(
        prql(&json!({ "source": "employees" }), &options),
        "from employees\n"
    );
}

#[test]
fn allowed_columns_become_a_select_right_after_the_table() {
    let options = json!({
        "policy": {
            "allowed_sources": [{ "table": "employees", "columns": ["id", "name"] }, "departments"],
            "required_filters": [{ "table": "employees", "filter": tenant() }]
        }
    });
    let document = json!({
        "source": "departments",
        "transforms": [{ "join": "employees", "on": [{ "left": "id", "right": "department_id" }] }]
    });
    assert_eq!(
        prql(&document, &options),
        format!(
            "from departments\njoin employees = (\n  from employees\n  {GUARD}\n  select {{this.id, this.name}}\n) (this.id == that.department_id)\n"
        )
    );
    assert_eq!(
        found(&json!({ "source": "salaries" }), &options),
        [("source_not_allowed", String::from("/source"))]
    );
}

#[test]
fn take_limits() {
    let document = json!({ "source": "t", "transforms": [{ "take": 5000 }] });
    assert_eq!(
        found(&document, &json!({ "policy": { "max_take": 10 } })),
        [("take_exceeds_limit", String::from("/transforms/0/take"))]
    );
    let options = json!({ "policy": { "max_take": 10, "clamp_take": true } });
    assert_eq!(prql(&document, &options), "from t\ntake 10\n");
    let document = json!({ "source": "t", "transforms": [{ "take": 5000, "offset": 20 }] });
    assert_eq!(prql(&document, &options), "from t\ntake 21..30\n");
}

#[test]
fn default_take_is_added_unless_the_result_is_already_limited() {
    let options = json!({ "policy": { "default_take": 100 } });
    assert_eq!(
        prql(&json!({ "source": "t" }), &options),
        "from t\ntake 100\n"
    );
    let limited = json!({ "source": "t", "transforms": [{ "take": 5 }, { "sort": ["a"] }] });
    assert_eq!(prql(&limited, &options), "from t\ntake 5\nsort {this.a}\n");
    for (key, lines) in [
        ("append", "append u\n"),
        ("union", "append u\ngroup this (take 1)\n"),
    ] {
        let grown = json!({ "source": "t", "transforms": [{ "take": 5 }, { key: "u" }] });
        assert_eq!(
            prql(&grown, &options),
            format!("from t\ntake 5\n{lines}take 100\n")
        );
    }
    let joined =
        json!({ "source": "t", "transforms": [{ "take": 5 }, { "join": "u", "using": ["id"] }] });
    assert_eq!(
        prql(&joined, &options),
        "from t\ntake 5\njoin u (==id)\ntake 100\n"
    );
    let narrowed = json!({ "source": "t", "transforms": [{ "take": 5 }, { "intersect": "u" }] });
    assert_eq!(prql(&narrowed, &options), "from t\ntake 5\nintersect u\n");
    let nested = json!({
        "source": "t",
        "transforms": [{ "group": ["a"], "transforms": [{ "take": 1 }] }]
    });
    assert_eq!(
        prql(&nested, &options),
        "from t\ngroup {this.a} (take 1)\ntake 100\n"
    );
}

#[test]
fn joins_are_counted_in_the_whole_document() {
    let join = json!({ "join": "u", "using": ["id"] });
    let document = json!({
        "let": [{ "name": "a", "source": "t", "transforms": [join] }],
        "source": { "ref": "a" },
        "transforms": [join]
    });
    assert_eq!(
        found(&document, &json!({ "policy": { "max_joins": 2 } })),
        []
    );
    assert_eq!(
        found(&document, &json!({ "policy": { "max_joins": 1 } })),
        [("joins_exceeded", String::new())]
    );
}

#[test]
fn allowed_functions_cover_functions_and_aggregations() {
    let document = json!({
        "source": "t",
        "transforms": [
            { "derive": [{ "alias": "x", "expr": { "fn": "upper", "args": [{ "field": "a" }] } }] },
            {
                "aggregate": [
                    { "alias": "n", "type": "count" },
                    { "alias": "s", "type": "sum", "field": "b" }
                ]
            }
        ]
    });
    assert_eq!(
        found(
            &document,
            &json!({ "policy": { "allowed_functions": ["sum"] } })
        ),
        [
            (
                "function_not_allowed",
                String::from("/transforms/0/derive/0/expr/fn")
            ),
            (
                "function_not_allowed",
                String::from("/transforms/1/aggregate/0/type")
            ),
        ]
    );
}

#[test]
fn raw_prql_inline_data_and_backslashes_are_off_unless_enabled() {
    let raw = json!({
        "source": "t",
        "transforms": [{ "derive": [{ "alias": "x", "expr": { "prql": "1" } }] }]
    });
    let data = json!({ "source": { "records": [{ "id": 1 }] } });
    let path = json!({
        "source": "t",
        "transforms": [{ "filter": { "field": "a", "operator": "==", "value": "c:\\t" } }]
    });
    assert!(message(&raw).contains("Raw PRQL"));
    assert!(message(&data).contains("Inline data"));
    assert!(message(&path).contains("Backslashes"));
    assert!(prql(&raw, &json!({ "policy": { "allow_raw_prql": true } })).contains("x = (1)"));
    assert_eq!(
        prql(&data, &json!({ "policy": { "allow_inline_data": true } })),
        "from [{id = 1}]\n"
    );
    assert_eq!(
        prql(&path, &json!({ "policy": { "allow_backslashes": true } })),
        "from t\nfilter this.a == \"c:\\\\t\"\n"
    );
}

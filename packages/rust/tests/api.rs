//! The public functions: what they accept, return and report.

mod support;

use std::error::Error as _;

use json_to_prql::{
    Error, ErrorCode, OptionsError, ValidationError, to_prql, to_prql_str, validate, validate_str,
};
use serde_json::{Value, json};
use support::summary;

fn codes(errors: &[ValidationError]) -> Vec<&'static str> {
    errors.iter().map(|error| error.code.as_str()).collect()
}

fn filtering(value: Value) -> Value {
    json!({
        "source": "t",
        "transforms": [{ "filter": { "field": "a", "operator": "==", "value": value } }]
    })
}

/// The text of `filtering`, with `value` written as it is given.
fn filtering_text(value: &str) -> String {
    filtering(json!("?")).to_string().replace("\"?\"", value)
}

fn check(document: &Value) -> Vec<ValidationError> {
    validate(document, None).expect("valid options")
}

fn check_text(text: &str) -> Vec<ValidationError> {
    validate_str(text, None).expect("valid options")
}

fn not_json() -> Vec<ValidationError> {
    vec![ValidationError {
        code: ErrorCode::InvalidDocument,
        path: String::new(),
        message: String::from("The input is not valid JSON"),
    }]
}

mod input {
    use super::*;

    #[test]
    fn accepts_json_text_or_a_decoded_value() {
        let document = json!({ "source": "employees", "transforms": [{ "take": 1 }] });
        assert_eq!(
            to_prql(&document, None).unwrap(),
            "from employees\ntake 1\n"
        );
        assert_eq!(
            to_prql_str(&document.to_string(), None).unwrap(),
            "from employees\ntake 1\n"
        );
    }

    #[test]
    fn reports_text_that_is_not_json_as_an_invalid_document() {
        for text in [
            "{ source: ",
            "",
            "employees",
            "{\"source\": \"t\"} x",
            "\u{feff}{}",
        ] {
            assert_eq!(check_text(text), not_json(), "{text:?}");
            assert_eq!(
                to_prql_str(text, None),
                Err(Error::InvalidDocument(not_json())),
                "{text:?}"
            );
        }
    }

    #[test]
    fn text_with_a_non_finite_number_is_not_json() {
        for constant in ["NaN", "Infinity", "-Infinity"] {
            assert_eq!(
                check_text(&filtering_text(constant)),
                not_json(),
                "{constant}"
            );
        }
    }

    #[test]
    fn json_text_that_is_not_an_object_is_an_invalid_document() {
        for text in ["\"employees\"", "42", "null", "true", "[]"] {
            let errors = check_text(text);
            assert_eq!(
                summary(&errors),
                [(String::from("invalid_document"), String::new())]
            );
            assert_ne!(errors, not_json(), "{text}");
        }
    }

    #[test]
    fn a_repeated_key_keeps_its_last_value() {
        let text = r#"{"source": "a", "source": "b"}"#;
        assert_eq!(to_prql_str(text, None).unwrap(), "from b\n");
        let text = r#"{"source": "a", "transforms": [{"take": 0}], "transforms": []}"#;
        assert_eq!(to_prql_str(text, None).unwrap(), "from a\n");
    }

    #[test]
    fn a_value_that_is_not_a_document_is_reported() {
        let values = [
            json!(null),
            json!(42),
            json!(true),
            json!("employees"),
            json!([]),
            json!({}),
            json!({ "source": "t", "transforms": [{ "take": 1.5 }] }),
            json!({ "source": "t", "transforms": { "take": 1 } }),
            json!({ "source": "t", "transforms": [[]] }),
        ];
        for value in values {
            let errors = check(&value);
            assert!(!errors.is_empty(), "{value}");
            assert_eq!(
                to_prql(&value, None),
                Err(Error::InvalidDocument(errors)),
                "{value}"
            );
        }
    }

    #[test]
    fn null_is_a_value() {
        assert_eq!(
            to_prql(&filtering(json!(null)), None).unwrap(),
            "from t\nfilter this.a == null\n"
        );
        let document = json!({ "source": "t", "transforms": null });
        assert_eq!(codes(&check(&document)), ["invalid_document"]);
        let document = json!({ "source": "t", "transforms": [{ "take": 1, "offset": null }] });
        assert_eq!(
            summary(&check(&document)),
            [(
                String::from("invalid_document"),
                String::from("/transforms/0/offset")
            )]
        );
    }

    #[test]
    fn a_boolean_is_never_read_as_a_number() {
        assert_eq!(
            to_prql(&filtering(json!(true)), None).unwrap(),
            "from t\nfilter this.a == true\n"
        );
        let document = json!({ "source": "t", "transforms": [{ "take": true }] });
        assert_eq!(
            summary(&check(&document)),
            [(
                String::from("invalid_document"),
                String::from("/transforms/0/take")
            )]
        );
        let frame = json!({
            "window": { "expanding": 1 },
            "transforms": [{ "derive": [{ "alias": "x", "field": "a" }] }]
        });
        let document = json!({ "source": "t", "transforms": [frame] });
        assert_eq!(codes(&check(&document)), ["invalid_document"]);
        let document = json!({ "source": "t", "transforms": [{ "distinct": 1 }] });
        assert_eq!(codes(&check(&document)), ["invalid_document"]);
    }

    #[test]
    fn an_integer_and_the_same_float_are_the_same_number() {
        let expected = "from t\nfilter this.a == 1\n";
        assert_eq!(to_prql(&filtering(json!(1.0)), None).unwrap(), expected);
        assert_eq!(to_prql(&filtering(json!(1)), None).unwrap(), expected);
        assert_eq!(to_prql(&filtering(json!(1_u64)), None).unwrap(), expected);
        for number in ["1", "1.0", "1e0", "10e-1", "0.1e1"] {
            assert_eq!(
                to_prql_str(&filtering_text(number), None).unwrap(),
                expected,
                "{number}"
            );
        }
        let document = json!({ "source": "t", "transforms": [{ "take": 10.0, "offset": 5.0 }] });
        assert_eq!(to_prql(&document, None).unwrap(), "from t\ntake 6..15\n");
        assert_eq!(
            to_prql_str(&document.to_string(), None).unwrap(),
            "from t\ntake 6..15\n"
        );
        let text = r#"{ "source": "t", "transforms": [{ "take": 1e1, "offset": 5.0 }] }"#;
        assert_eq!(to_prql_str(text, None).unwrap(), "from t\ntake 6..15\n");
    }

    #[test]
    fn numbers_are_written_like_javascript_does() {
        let cases: &[(f64, &str, &str)] = &[
            (1e-7, "1e-7", "1e-7"),
            (1e-7, "0.0000001", "1e-7"),
            (0.000001, "0.000001", "0.000001"),
            (0.000001, "1e-6", "0.000001"),
            (1.5e-300, "1.5e-300", "1.5e-300"),
            (-0.0, "-0.0", "0"),
            (-0.0, "-0", "0"),
            (0.1 + 0.2, "0.30000000000000004", "0.30000000000000004"),
            (9007199254740991.0, "9007199254740991", "9007199254740991"),
            (-2.5, "-2.5", "(-2.5)"),
            (-2.5, "-25E-1", "(-2.5)"),
            (123456.789, "123456.789", "123456.789"),
        ];
        for (value, text, written) in cases {
            let expected = format!("from t\nfilter this.a == {written}\n");
            assert_eq!(
                to_prql(&filtering(json!(value)), None).unwrap(),
                expected,
                "{value}"
            );
            assert_eq!(
                to_prql_str(&filtering_text(text), None).unwrap(),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn rejects_numbers_that_cannot_be_represented() {
        let values = [
            json!(9_007_199_254_740_992_u64),
            json!(-9_007_199_254_740_992_i64),
            json!(9_007_199_254_740_993_u64),
            json!(u64::MAX),
            json!(i64::MIN),
            json!(9007199254740992.0),
            json!(1e21),
            json!(-1e300),
        ];
        for value in values {
            let document = filtering(value.clone());
            assert_eq!(codes(&check(&document)), ["invalid_literal"], "{value}");
            // The text `serde_json` writes for the value is rejected too.
            assert_eq!(
                codes(&check_text(&document.to_string())),
                ["invalid_literal"],
                "{value}"
            );
        }
    }

    #[test]
    fn rejects_numbers_that_cannot_be_represented_in_text() {
        let long = "9".repeat(5000);
        let numbers = [
            "9007199254740992",
            "-9007199254740992",
            "9007199254740993",
            "18446744073709551616",
            "123456789012345678901234567890",
            "1e21",
            "1e400",
            "-1e400",
            long.as_str(),
        ];
        for number in numbers {
            let errors = check_text(&filtering_text(number));
            assert_eq!(
                summary(&errors),
                [(
                    String::from("invalid_literal"),
                    String::from("/transforms/0/filter/value")
                )],
                "{number}"
            );
        }
        // The largest integers that are exact are accepted, in both signs.
        for number in ["9007199254740991", "-9007199254740991"] {
            assert_eq!(check_text(&filtering_text(number)), [], "{number}");
        }
    }

    #[test]
    fn a_number_that_serde_json_keeps_as_text_is_still_a_double() {
        // `serde_json` decodes the first number only with its `arbitrary_precision` feature,
        // which keeps every number as the text it had.
        for number in [
            "1e400",
            "123456789012345678901234567890",
            "9007199254740993",
        ] {
            if let Ok(document) = serde_json::from_str::<Value>(&filtering_text(number)) {
                assert_eq!(codes(&check(&document)), ["invalid_literal"], "{number}");
            }
        }
        for number in ["1.0", "1e0", "1", "0.1e1"] {
            let document: Value = serde_json::from_str(&filtering_text(number)).unwrap();
            assert_eq!(
                to_prql(&document, None).unwrap(),
                "from t\nfilter this.a == 1\n",
                "{number}"
            );
        }
        let text = r#"{ "source": "t", "transforms": [{ "take": 1e1, "offset": 5.0 }] }"#;
        let document: Value = serde_json::from_str(text).unwrap();
        assert_eq!(to_prql(&document, None).unwrap(), "from t\ntake 6..15\n");
    }

    #[test]
    fn an_integer_out_of_range_is_never_rounded_into_a_limit() {
        let text = r#"{ "source": "t", "transforms": [{ "take": 9007199254740993 }] }"#;
        assert_eq!(
            summary(&check_text(text)),
            [(
                String::from("invalid_document"),
                String::from("/transforms/0/take")
            )]
        );
        let document = json!({ "source": "t", "transforms": [{ "take": u64::MAX }] });
        assert_eq!(codes(&check(&document)), ["invalid_document"]);
        let document = json!({
            "source": "t",
            "transforms": [{ "take": 9_007_199_254_740_991_u64, "offset": 1 }]
        });
        assert_eq!(
            summary(&check(&document)),
            [(
                String::from("invalid_document"),
                String::from("/transforms/0")
            )]
        );
    }

    #[test]
    fn rejects_a_string_with_a_lone_surrogate() {
        for escape in ["\\ud800", "a\\udfffb", "\\ud83d", "\\ude00\\ud83d"] {
            let errors = check_text(&filtering_text(&format!("\"{escape}\"")));
            assert_eq!(
                summary(&errors),
                [(
                    String::from("invalid_literal"),
                    String::from("/transforms/0/filter/value")
                )],
                "{escape}"
            );
        }
        let pair = filtering_text("\"\\ud83d\\ude00\"");
        assert_eq!(
            to_prql_str(&pair, None).unwrap(),
            "from t\nfilter this.a == \"\u{1f600}\"\n"
        );
    }

    #[test]
    fn rejects_a_name_with_a_lone_surrogate() {
        let cases = [
            (r#"{ "source": "t\ud800" }"#, "/source"),
            (
                r#"{ "source": { "table": "t", "alias": "\ud800" } }"#,
                "/source/alias",
            ),
            (
                r#"{ "source": "t", "transforms": [{ "select": ["a.\udc00"] }] }"#,
                "/transforms/0/select/0",
            ),
            (
                r#"{ "source": "t", "transforms": [{ "sort": ["-\ud800"] }] }"#,
                "/transforms/0/sort/0",
            ),
            (
                r#"{ "source": "t", "transforms": [{ "join": "u", "using": ["\ud800"] }] }"#,
                "/transforms/0/using/0",
            ),
        ];
        for (text, path) in cases {
            assert_eq!(
                summary(&check_text(text)),
                [(String::from("invalid_identifier"), String::from(path))],
                "{text}"
            );
        }
        let text = r#"{ "source": { "records": [{ "\ud800": 1 }] } }"#;
        let options = r#"{ "policy": { "allow_inline_data": true } }"#;
        let errors = validate_str(text, Some(options)).unwrap();
        assert_eq!(
            summary(&errors),
            [(
                String::from("invalid_identifier"),
                String::from("/source/records/0/\u{fffd}")
            )]
        );
        // The replacement character itself is an ordinary character.
        let text = r#"{ "source": { "records": [{ "\ufffd": 1 }] } }"#;
        assert_eq!(
            to_prql_str(text, Some(options)).unwrap(),
            "from [{`\u{fffd}` = 1}]\n"
        );
    }

    #[test]
    fn survives_a_document_nested_far_beyond_the_depth_limit() {
        let mut condition = json!({ "field": "a", "operator": "==", "value": 1 });
        for _ in 0..500 {
            condition = json!({ "not": condition });
        }
        let document = json!({ "source": "t", "transforms": [{ "filter": condition }] });
        let errors = check(&document);
        assert_eq!(codes(&errors), ["depth_exceeded"]);
        assert_eq!(
            errors[0].path,
            format!("/transforms/0/filter{}", "/not".repeat(62))
        );
        assert_eq!(check_text(&document.to_string()), errors);
    }

    #[test]
    fn survives_text_nested_far_beyond_the_depth_limit() {
        let depth = 200_000;
        let text = format!(
            "{{\"source\": \"t\", \"transforms\": {}{}}}",
            "[".repeat(depth),
            "]".repeat(depth)
        );
        let errors = check_text(&text);
        assert_eq!(codes(&errors), ["depth_exceeded"]);
        assert_eq!(errors[0].path, format!("/transforms{}", "/0".repeat(64)));
        assert_eq!(check_text(&"[".repeat(depth)), not_json());
        let unclosed = format!("{{\"source\": \"t\", \"transforms\": {}", "[".repeat(depth));
        assert_eq!(check_text(&unclosed), not_json());
    }

    #[test]
    fn the_depth_limit_counts_every_array_and_object() {
        let document = json!({
            "source": "t",
            "transforms": [{ "filter": { "field": "a", "operator": "==", "value": 1 } }]
        });
        let options = |depth: u32| json!({ "policy": { "max_depth": depth } });
        assert_eq!(validate(&document, Some(&options(3))).unwrap(), []);
        for errors in [
            validate(&document, Some(&options(2))).unwrap(),
            validate_str(&document.to_string(), Some(&options(2).to_string())).unwrap(),
        ] {
            assert_eq!(
                summary(&errors),
                [(
                    String::from("depth_exceeded"),
                    String::from("/transforms/0/filter")
                )]
            );
        }
        // Only the depth is reported, and one error per shallowest node that is too deep.
        let document = json!({ "source": 1, "transforms": [[[1]], { "take": [[]] }, 2] });
        assert_eq!(
            summary(&validate(&document, Some(&options(1))).unwrap()),
            [
                (
                    String::from("depth_exceeded"),
                    String::from("/transforms/0")
                ),
                (
                    String::from("depth_exceeded"),
                    String::from("/transforms/1")
                ),
            ]
        );
    }

    #[test]
    fn object_keys_never_decide_the_order_of_the_output() {
        let options = json!({ "policy": { "allow_inline_data": true } });
        let first = r#"{ "source": { "records": [{ "b": 1, "a": 2, "é": 3, "B": 4 }] } }"#;
        let second = r#"{ "source": { "records": [{ "é": 3, "B": 4, "a": 2, "b": 1 }] } }"#;
        let expected = "from [{B = 4, a = 2, b = 1, `é` = 3}]\n";
        for text in [first, second] {
            assert_eq!(
                to_prql_str(text, Some(&options.to_string())).unwrap(),
                expected
            );
            let decoded: Value = serde_json::from_str(text).unwrap();
            assert_eq!(to_prql(&decoded, Some(&options)).unwrap(), expected);
        }
    }
}

mod errors {
    use super::*;

    #[test]
    fn one_error_carries_the_whole_list() {
        let document =
            json!({ "source": "employees", "transforms": [{ "take": 0 }, { "nope": 1 }] });
        let error = to_prql(&document, None).unwrap_err();
        let errors = check(&document);
        assert_eq!(errors.len(), 2);
        assert_eq!(error.errors(), errors);
        assert_eq!(error, Error::InvalidDocument(errors));
        assert!(error.to_string().contains("/transforms/0/take"), "{error}");
        assert!(error.to_string().contains("1 more"), "{error}");
        assert!(error.source().is_none());
    }

    #[test]
    fn errors_are_sorted_by_path_then_code_by_code_point() {
        let mut transforms = vec![json!({ "take": 1 }); 11];
        transforms[2] = json!({ "take": 0 });
        transforms[10] = json!({ "take": 0 });
        let document = json!({ "source": "t", "transforms": transforms, "zzz": 1, "Zzz": 1 });
        let paths: Vec<String> = check(&document)
            .into_iter()
            .map(|error| error.path)
            .collect();
        assert_eq!(
            paths,
            ["/Zzz", "/transforms/10/take", "/transforms/2/take", "/zzz"]
        );

        // U+FF5E is a single UTF-16 unit above the surrogates; U+1F600 is a surrogate pair.
        let document = json!({ "source": "t", "\u{1f600}": 1, "\u{ff5e}": 1 });
        let paths: Vec<String> = check(&document)
            .into_iter()
            .map(|error| error.path)
            .collect();
        assert_eq!(paths, ["/\u{ff5e}", "/\u{1f600}"]);

        let document = json!({ "source": 1, "transforms": [{ "filter": 1, "take": 0 }] });
        assert_eq!(
            summary(&check(&document)),
            [
                (String::from("invalid_document"), String::from("/source")),
                (
                    String::from("ambiguous_transform"),
                    String::from("/transforms/0")
                ),
            ]
        );
    }

    #[test]
    fn escapes_json_pointer_special_characters_in_paths() {
        let document = json!({ "source": { "records": [{ "a/b~c": { "nope": 1 } }] } });
        let options = json!({ "policy": { "allow_inline_data": true } });
        let errors = validate(&document, Some(&options)).unwrap();
        assert_eq!(errors[0].path, "/source/records/0/a~1b~0c");
    }

    #[test]
    fn an_error_is_a_plain_value() {
        let errors = check(&json!({ "source": 1 }));
        let [error] = errors.as_slice() else {
            panic!("expected one error, found {errors:?}");
        };
        assert_eq!(error.code, ErrorCode::InvalidDocument);
        assert_eq!(error.code.to_string(), "invalid_document");
        assert_eq!(error.path, "/source");
        assert_eq!(
            error.to_json(),
            json!({ "code": "invalid_document", "path": "/source", "message": error.message })
        );
        assert_eq!(
            error.to_string(),
            format!("{} at \"/source\"", error.message)
        );
        assert_eq!(error.clone(), *error);
    }

    #[test]
    fn every_code_has_its_text() {
        let texts: Vec<&str> = ErrorCode::ALL.iter().map(|code| code.as_str()).collect();
        assert_eq!(texts.len(), 21);
        assert_eq!(texts[0], "invalid_document");
        assert!(texts.contains(&"inline_data_disabled"));
        for text in &texts {
            let valid = text
                .chars()
                .all(|character| character.is_ascii_lowercase() || character == '_');
            assert!(valid, "{text}");
        }
        let mut distinct = texts.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), texts.len());
    }

    #[test]
    fn the_two_kinds_of_error_cannot_be_confused() {
        let options = json!({ "policy": { "max_take": 0 } });
        let error = to_prql(&json!({ "source": 1 }), Some(&options)).unwrap_err();
        let Error::InvalidOptions(inner) = &error else {
            panic!("expected an options error, found {error:?}");
        };
        assert!(error.errors().is_empty());
        assert_eq!(error.to_string(), inner.to_string());
        assert_eq!(inner.message(), inner.to_string());
        assert!(error.source().is_some());
        let from: Error = inner.clone().into();
        assert_eq!(from, error);
        let boxed: Box<dyn std::error::Error + Send + Sync> = Box::new(OptionsError::clone(inner));
        assert!(boxed.to_string().starts_with("Invalid options: "));
        let boxed: Box<dyn std::error::Error + Send + Sync> = Box::new(error);
        assert!(boxed.to_string().starts_with("Invalid options: "));
    }
}

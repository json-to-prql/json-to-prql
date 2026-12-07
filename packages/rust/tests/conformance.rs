//! Every case of the shared suite, as JSON text and as a decoded value.

mod support;

use json_to_prql::{Error, to_prql, to_prql_str, validate, validate_str};
use support::{Fixture, load_fixtures, summary};

/// Runs `check` on every fixture and fails with the names of the cases that did not pass.
fn every_case(check: impl Fn(&Fixture) -> Result<(), String>) {
    let fixtures = load_fixtures();
    let failures: Vec<String> = fixtures
        .iter()
        .filter_map(|fixture| {
            let problem = check(fixture).err()?;
            Some(format!("{}: {problem}", fixture.name))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases failed:\n{}",
        failures.len(),
        fixtures.len(),
        failures.join("\n")
    );
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, found: &T, expected: &T) -> Result<(), String> {
    if found == expected {
        Ok(())
    } else {
        Err(format!("{what}: found {found:?}, expected {expected:?}"))
    }
}

/// What the library answers for one input: the PRQL, or the errors as `(code, path)`.
type Answer = Result<String, Vec<(String, String)>>;

fn expected(fixture: &Fixture) -> Answer {
    match (&fixture.expected_prql, &fixture.expected_errors) {
        (Some(prql), None) => Ok(prql.clone()),
        (None, Some(errors)) => Err(errors.clone()),
        _ => panic!(
            "{} needs exactly one of expected.prql and expected-errors.json",
            fixture.name
        ),
    }
}

fn answer(result: Result<String, Error>) -> Answer {
    result.map_err(|error| match error {
        Error::InvalidDocument(errors) => {
            assert!(errors.iter().all(|error| !error.message.is_empty()));
            summary(&errors)
        }
        other => panic!("unexpected error: {other}"),
    })
}

/// The errors `validate` must return for an answer.
fn listed(answer: &Answer) -> Vec<(String, String)> {
    answer.clone().err().unwrap_or_default()
}

#[test]
fn finds_the_shared_suite() {
    let fixtures = load_fixtures();
    let successes = fixtures
        .iter()
        .filter(|fixture| fixture.expected_prql.is_some())
        .count();
    let failures = fixtures
        .iter()
        .filter(|fixture| fixture.expected_errors.is_some())
        .count();
    assert!(successes > 200, "{successes} cases with expected.prql");
    assert!(failures > 80, "{failures} cases with expected-errors.json");
    assert_eq!(successes + failures, fixtures.len());
}

#[test]
fn decoded_value() {
    every_case(|fixture| {
        let expected = expected(fixture);
        let input = fixture.input();
        let options = fixture.options.as_ref();
        same("to_prql", &answer(to_prql(&input, options)), &expected)?;
        let errors = validate(&input, options).map_err(|error| error.to_string())?;
        same("validate", &summary(&errors), &listed(&expected))?;
        same("the input after the call", &input, &fixture.input())
    });
}

#[test]
fn json_text() {
    every_case(|fixture| {
        let expected = expected(fixture);
        let options = fixture.options.as_ref().map(ToString::to_string);
        let options = options.as_deref();
        same(
            "to_prql_str",
            &answer(to_prql_str(&fixture.text, options)),
            &expected,
        )?;
        let errors = validate_str(&fixture.text, options).map_err(|error| error.to_string())?;
        same("validate_str", &summary(&errors), &listed(&expected))
    });
}

#[test]
fn key_order_and_layout_of_the_text_do_not_matter() {
    every_case(|fixture| {
        let expected = expected(fixture);
        let options = fixture.options.as_ref().map(ToString::to_string);
        // Written again by `serde_json`: on one line, with the keys of every object sorted.
        let compact = fixture.input().to_string();
        let found = answer(to_prql_str(&compact, options.as_deref()));
        same("to_prql_str", &found, &expected)
    });
}

#[test]
fn both_inputs_report_the_same_messages() {
    every_case(|fixture| {
        let options = fixture.options.as_ref();
        let text = options.map(ToString::to_string);
        let decoded = validate(&fixture.input(), options).map_err(|error| error.to_string())?;
        let read =
            validate_str(&fixture.text, text.as_deref()).map_err(|error| error.to_string())?;
        same("errors", &read, &decoded)
    });
}

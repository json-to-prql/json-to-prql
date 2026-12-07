//! Turn a JSON query document into [PRQL](https://prql-lang.org).
//!
//! A front end builds a query as plain JSON. The back end validates it, applies its rules and
//! gets PRQL text, which the [`prqlc`](https://crates.io/crates/prqlc) crate compiles to the SQL
//! dialect of the database. This crate never produces SQL.
//!
//! ```
//! use json_to_prql::to_prql_str;
//!
//! let prql = to_prql_str(
//!     r#"{
//!         "source": "employees",
//!         "transforms": [
//!             { "filter": { "field": "country", "operator": "==", "value": "BR" } },
//!             { "sort": ["-salary"] },
//!             { "take": 10 }
//!         ]
//!     }"#,
//!     None,
//! )?;
//! assert_eq!(
//!     prql,
//!     "from employees\nfilter this.country == \"BR\"\nsort {-this.salary}\ntake 10\n"
//! );
//! # Ok::<(), json_to_prql::Error>(())
//! ```
//!
//! # Input
//!
//! A document is given as JSON text ([`to_prql_str`], [`validate_str`]) or as a decoded
//! [`serde_json::Value`] ([`to_prql`], [`validate`]). Both give the same result.
//!
//! - **Numbers** are IEEE 754 doubles, written like ECMAScript writes them: `1` and `1.0` are the
//!   same number. An integer outside ±(2^53 − 1) is reported as `invalid_literal`, in text and
//!   in a decoded value alike; it is never rounded silently. This holds with and without the
//!   `arbitrary_precision` feature of `serde_json`.
//! - **JSON text** is read by this crate, by the grammar of RFC 8259: a repeated key keeps its
//!   last value, and an escaped lone surrogate (`"\ud800"`) is reported where the string is
//!   used instead of making the whole text invalid. Text that is not JSON is the single error
//!   `invalid_document` at the path `""`.
//! - **Nesting** is limited by the policy key `max_depth` (64 by default). Arrays and objects
//!   beyond the limit are reported as `depth_exceeded` and not read, however deep the input is.
//!   The limit also bounds the recursion of this crate, so keep it small.
//!
//! # Options
//!
//! Options come from the back end, never from the document: the `target` header, `comments`, and
//! the `policy` (allowed tables and columns, mandatory filters, limits). They are given as JSON
//! too, with the shape of
//! [`policy.schema.json`](https://github.com/json-to-prql/json-to-prql/blob/main/spec/v1/policy.schema.json).
//! Malformed options are an [`OptionsError`], which is never mixed with the errors of a document.
//!
//! ```
//! use serde_json::json;
//!
//! let document = json!({ "source": "employees" });
//! let options = json!({
//!     "policy": {
//!         "allowed_sources": [{ "table": "employees", "columns": ["id", "name"] }],
//!         "required_filters": [
//!             { "table": "employees", "filter": { "field": "tenant_id", "operator": "==", "value": 42 } }
//!         ],
//!         "default_take": 100
//!     }
//! });
//! assert_eq!(
//!     json_to_prql::to_prql(&document, Some(&options))?,
//!     "from employees\nfilter this.tenant_id == 42\nselect {this.id, this.name}\ntake 100\n"
//! );
//! # Ok::<(), json_to_prql::Error>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod ast;
mod emit;
mod errors;
#[allow(dead_code)]
#[rustfmt::skip]
mod generated;
mod json;
mod parse;
mod policy;
mod utils;

use serde_json::Value;

pub use errors::{Error, ErrorCode, OptionsError, ValidationError};

use errors::Report;
use json::Node;
use parse::reader::Context;
use policy::settings::Settings;

/// A document, as the caller gave it.
enum Input<'a> {
    Text(&'a str),
    Value(&'a Value),
}

fn settings_of(options: Option<Node>) -> Result<Settings, OptionsError> {
    policy::options::read_options(options.as_ref())
}

fn run(input: &Input, settings: &Settings) -> Result<String, Vec<ValidationError>> {
    let node = match input {
        Input::Value(value) => json::from_value(value, settings.max_depth),
        Input::Text(text) => match json::from_text(text, settings.max_depth) {
            Ok(node) => node,
            Err(json::NotJson) => {
                let mut report = Report::default();
                report.add(
                    ErrorCode::InvalidDocument,
                    "",
                    "The input is not valid JSON",
                );
                return Err(report.into_errors());
            }
        },
    };
    let mut context = Context::new(settings);
    match parse::document::document_at(&mut context, &node) {
        Some(document) => {
            let document = policy::apply::apply_policy(document, settings);
            Ok(emit::document::emit_document(&document, settings))
        }
        None => Err(context.report.into_errors()),
    }
}

fn value_options(options: Option<&Value>) -> Result<Settings, OptionsError> {
    settings_of(options.map(|options| json::from_value(options, policy::options::MAX_DEPTH)))
}

fn text_options(options: Option<&str>) -> Result<Settings, OptionsError> {
    let options = options
        .map(|options| json::from_text(options, policy::options::MAX_DEPTH))
        .transpose()
        .map_err(|json::NotJson| OptionsError::new("the text is not valid JSON"))?;
    settings_of(options)
}

/// Turns a decoded document into PRQL text. Compile the result with `prqlc` to get SQL.
///
/// `options` are the back-end options (`policy`, `target` and `comments`), or `None`.
///
/// ```
/// use serde_json::json;
///
/// let document = json!({ "source": "employees", "transforms": [{ "take": 10 }] });
/// assert_eq!(json_to_prql::to_prql(&document, None)?, "from employees\ntake 10\n");
///
/// let options = json!({ "target": "sql.postgres" });
/// assert_eq!(
///     json_to_prql::to_prql(&document, Some(&options))?,
///     "prql target:sql.postgres\n\nfrom employees\ntake 10\n"
/// );
/// # Ok::<(), json_to_prql::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::InvalidDocument`] when the document is invalid, with every problem that
/// [`validate`] returns for the same arguments; [`Error::InvalidOptions`] when `options` is
/// malformed.
pub fn to_prql(input: &Value, options: Option<&Value>) -> Result<String, Error> {
    let settings = value_options(options)?;
    run(&Input::Value(input), &settings).map_err(Error::InvalidDocument)
}

/// Checks a decoded document without generating anything.
///
/// Returns every error found, sorted by path and then by code; the list is empty when the
/// document is valid. The policy in `options` can add errors, for example a table that is not
/// allowed.
///
/// ```
/// use json_to_prql::ErrorCode;
/// use serde_json::json;
///
/// let document = json!({
///     "source": "employees",
///     "transforms": [
///         { "take": 0 },
///         { "filter": { "field": "a", "operator": "like", "value": "x" } }
///     ]
/// });
/// let errors = json_to_prql::validate(&document, None)?;
/// let found: Vec<_> = errors.iter().map(|error| (error.code, error.path.as_str())).collect();
/// assert_eq!(
///     found,
///     [
///         (ErrorCode::InvalidDocument, "/transforms/0/take"),
///         (ErrorCode::UnknownOperator, "/transforms/1/filter/operator"),
///     ]
/// );
/// # Ok::<(), json_to_prql::OptionsError>(())
/// ```
///
/// # Errors
///
/// [`OptionsError`] when `options` is malformed.
pub fn validate(
    input: &Value,
    options: Option<&Value>,
) -> Result<Vec<ValidationError>, OptionsError> {
    let settings = value_options(options)?;
    Ok(run(&Input::Value(input), &settings)
        .err()
        .unwrap_or_default())
}

/// Turns a document given as JSON text into PRQL text: [`to_prql`] for a request body as it
/// arrived.
///
/// `options` is JSON text too. Options built with `serde_json::json!` are passed with
/// `Some(&options.to_string())`.
///
/// ```
/// let body = r#"{ "source": "employees", "transforms": [{ "take": 10 }] }"#;
/// assert_eq!(json_to_prql::to_prql_str(body, None)?, "from employees\ntake 10\n");
///
/// let options = r#"{ "policy": { "max_take": 5, "clamp_take": true } }"#;
/// assert_eq!(json_to_prql::to_prql_str(body, Some(options))?, "from employees\ntake 5\n");
/// # Ok::<(), json_to_prql::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::InvalidDocument`] when the document is invalid, or when `input` is not JSON (one
/// `invalid_document` error at the path `""`); [`Error::InvalidOptions`] when `options` is
/// malformed or is not JSON.
pub fn to_prql_str(input: &str, options: Option<&str>) -> Result<String, Error> {
    let settings = text_options(options)?;
    run(&Input::Text(input), &settings).map_err(Error::InvalidDocument)
}

/// Checks a document given as JSON text without generating anything: [`validate`] for a request
/// body as it arrived.
///
/// ```
/// let errors = json_to_prql::validate_str("{ source: ", None)?;
/// assert_eq!(errors.len(), 1);
/// assert_eq!(errors[0].code.as_str(), "invalid_document");
/// assert_eq!(errors[0].path, "");
///
/// assert!(json_to_prql::validate_str(r#"{ "source": "employees" }"#, None)?.is_empty());
/// # Ok::<(), json_to_prql::OptionsError>(())
/// ```
///
/// # Errors
///
/// [`OptionsError`] when `options` is malformed or is not JSON.
pub fn validate_str(
    input: &str,
    options: Option<&str>,
) -> Result<Vec<ValidationError>, OptionsError> {
    let settings = text_options(options)?;
    Ok(run(&Input::Text(input), &settings)
        .err()
        .unwrap_or_default())
}

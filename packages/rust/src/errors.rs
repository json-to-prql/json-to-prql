//! Errors: what the public functions report and return.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value;

pub use crate::generated::constants::ErrorCode;

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One problem found in a document.
///
/// ```
/// use json_to_prql::{ErrorCode, validate_str};
///
/// let errors = validate_str(r#"{ "source": "employees", "transforms": [{ "take": 0 }] }"#, None)?;
/// assert_eq!(errors[0].code, ErrorCode::InvalidDocument);
/// assert_eq!(errors[0].code.as_str(), "invalid_document");
/// assert_eq!(errors[0].path, "/transforms/0/take");
/// # Ok::<(), json_to_prql::OptionsError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ValidationError {
    /// Stable, and identical in every json-to-prql library.
    pub code: ErrorCode,
    /// A JSON Pointer (RFC 6901) to the offending node; `""` is the document itself.
    pub path: String,
    /// English text for developers. It may change between versions: map `code` instead.
    pub message: String,
}

impl ValidationError {
    /// The error as the JSON object `{ "code", "path", "message" }`, ready to send to a front
    /// end.
    ///
    /// ```
    /// use serde_json::json;
    ///
    /// let errors = json_to_prql::validate(&json!({ "source": 1 }), None)?;
    /// assert_eq!(errors[0].to_json()["code"], "invalid_document");
    /// assert_eq!(errors[0].to_json()["path"], "/source");
    /// # Ok::<(), json_to_prql::OptionsError>(())
    /// ```
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut object = serde_json::Map::new();
        object.insert(String::from("code"), Value::from(self.code.as_str()));
        object.insert(String::from("path"), Value::from(self.path.as_str()));
        object.insert(String::from("message"), Value::from(self.message.as_str()));
        Value::Object(object)
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at \"{}\"", self.message, self.path)
    }
}

/// The `options` given by the back end are malformed. A mistake in the calling code, never in
/// the document.
///
/// ```
/// use serde_json::json;
///
/// let options = json!({ "policy": { "max_take": 0 } });
/// let error = json_to_prql::validate(&json!({ "source": "employees" }), Some(&options)).unwrap_err();
/// assert!(error.to_string().starts_with("Invalid options: "));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionsError {
    message: String,
}

impl OptionsError {
    pub(crate) fn new(problem: impl fmt::Display) -> Self {
        Self {
            message: format!("Invalid options: {problem}"),
        }
    }

    /// What is wrong with the options, in English. The same text as `to_string()`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for OptionsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for OptionsError {}

/// Why [`to_prql`](crate::to_prql) did not return PRQL.
///
/// ```
/// use json_to_prql::{Error, to_prql_str};
///
/// match to_prql_str(r#"{ "source": "employees", "transforms": [{ "take": 0 }] }"#, None) {
///     Ok(prql) => println!("{prql}"),
///     Err(Error::InvalidDocument(errors)) => assert_eq!(errors[0].path, "/transforms/0/take"),
///     Err(error) => panic!("{error}"),
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The document is invalid. Carries every problem, sorted by path and then by code, and
    /// never empty.
    InvalidDocument(Vec<ValidationError>),
    /// The options are malformed.
    InvalidOptions(OptionsError),
}

impl Error {
    /// The problems of the document; empty when the error is about the options.
    #[must_use]
    pub fn errors(&self) -> &[ValidationError] {
        match self {
            Error::InvalidDocument(errors) => errors,
            Error::InvalidOptions(_) => &[],
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidDocument(errors) => match errors.split_first() {
                None => formatter.write_str("Invalid document"),
                Some((first, [])) => write!(formatter, "{first}"),
                Some((first, rest)) => write!(formatter, "{first} (and {} more)", rest.len()),
            },
            Error::InvalidOptions(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::InvalidDocument(_) => None,
            Error::InvalidOptions(error) => Some(error),
        }
    }
}

impl From<OptionsError> for Error {
    fn from(error: OptionsError) -> Self {
        Error::InvalidOptions(error)
    }
}

/// The JSON Pointer of the member `key` of the node at `path`.
pub(crate) fn at(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// The JSON Pointer of the item `index` of the array at `path`.
pub(crate) fn item(path: &str, index: usize) -> String {
    format!("{path}/{index}")
}

/// Collects errors and returns them in the order the spec defines: by path, then by code.
#[derive(Default)]
pub(crate) struct Report {
    // The key orders the errors: Rust compares strings by code point, as the spec asks.
    found: BTreeMap<(String, &'static str), (ErrorCode, String)>,
}

impl Report {
    pub(crate) fn add(&mut self, code: ErrorCode, path: &str, message: impl Into<String>) {
        self.found
            .entry((path.to_owned(), code.as_str()))
            .or_insert_with(|| (code, message.into()));
    }

    pub(crate) fn failed(&self) -> bool {
        !self.found.is_empty()
    }

    pub(crate) fn into_errors(self) -> Vec<ValidationError> {
        self.found
            .into_iter()
            .map(|((path, _), (code, message))| ValidationError {
                code,
                path,
                message,
            })
            .collect()
    }
}

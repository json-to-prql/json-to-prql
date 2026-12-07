//! The shared conformance suite in `fixtures/` at the repository root, and the documentation.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use json_to_prql::ValidationError;
use serde_json::Value;

pub struct Fixture {
    pub name: String,
    /// `input.json` as it is on disk.
    pub text: String,
    pub options: Option<Value>,
    pub expected_prql: Option<String>,
    /// The expected errors, as `(code, path)`.
    pub expected_errors: Option<Vec<(String, String)>>,
}

impl Fixture {
    /// `input.json` decoded.
    pub fn input(&self) -> Value {
        decode(&self.text, &self.name)
    }
}

pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn decode(text: &str, name: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{name} is not JSON: {error}"))
}

fn read(path: &Path) -> Option<String> {
    path.exists().then(|| {
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    })
}

fn directories(path: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut found: Vec<PathBuf> = entries
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .expect("a file name")
        .to_string_lossy()
        .into_owned()
}

pub fn load_fixtures() -> Vec<Fixture> {
    let mut fixtures = Vec::new();
    for area in directories(&repository_root().join("fixtures")) {
        for case in directories(&area) {
            let name = format!("{}/{}", name_of(&area), name_of(&case));
            let text = read(&case.join("input.json"))
                .unwrap_or_else(|| panic!("{name} has no input.json"));
            let errors = read(&case.join("expected-errors.json")).map(|errors| {
                let errors = decode(&errors, &name);
                let errors = errors.as_array().expect("a list of errors");
                let field =
                    |error: &Value, key: &str| error[key].as_str().expect("a string").to_owned();
                errors
                    .iter()
                    .map(|error| (field(error, "code"), field(error, "path")))
                    .collect()
            });
            fixtures.push(Fixture {
                options: read(&case.join("options.json")).map(|options| decode(&options, &name)),
                expected_prql: read(&case.join("expected.prql")),
                expected_errors: errors,
                text,
                name,
            });
        }
    }
    fixtures
}

/// The part of the errors that every library must agree on.
pub fn summary(errors: &[ValidationError]) -> Vec<(String, String)> {
    errors
        .iter()
        .map(|error| (error.code.as_str().to_owned(), error.path.clone()))
        .collect()
}

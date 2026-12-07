//! The examples of the documentation are reproduced exactly.

mod support;

use std::fs;

use json_to_prql::{to_prql, to_prql_str};
use serde_json::Value;
use support::{decode, repository_root};

struct Example {
    name: String,
    options: Option<Value>,
    document: String,
    prql: String,
}

/// The options written before an example, as `<!-- options: {...} -->` on the line above it.
fn options_before(content: &str, name: &str) -> Option<Value> {
    let line = content.strip_suffix(" -->\n")?.rsplit('\n').next()?;
    Some(decode(line.strip_prefix("<!-- options: ")?, name))
}

/// A ```json block that is a document, directly followed by a ```prql block, is an example the
/// library must reproduce exactly.
fn examples_of(page: &str) -> Vec<Example> {
    let path = repository_root().join(page);
    let content =
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut examples = Vec::new();
    let mut position = 0;
    while let Some(found) = content[position..].find("```json\n") {
        let start = position + found;
        let body = start + "```json\n".len();
        position = body;
        let Some(length) = content[body..].find("```") else {
            break;
        };
        let end = body + length;
        let Some(rest) = content[end..].strip_prefix("```\n```prql\n") else {
            continue;
        };
        let prql = rest.find("```").expect("the end of the prql block");
        let name = format!("{page} #{}", examples.len() + 1);
        examples.push(Example {
            options: options_before(&content[..start], &name),
            document: content[body..end].to_owned(),
            prql: rest[..prql].to_owned(),
            name,
        });
    }
    examples
}

fn pages() -> Vec<String> {
    let spec = repository_root().join("spec/v1");
    let mut pages: Vec<String> = fs::read_dir(&spec)
        .expect("spec/v1")
        .map(|entry| entry.expect("a directory entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .map(|name| format!("spec/v1/{name}"))
        .collect();
    pages.sort();
    pages.insert(0, String::from("packages/rust/README.md"));
    pages.insert(0, String::from("README.md"));
    pages
}

#[test]
fn finds_the_examples() {
    let counts: Vec<(String, usize)> = pages()
        .into_iter()
        .map(|page| {
            let count = examples_of(&page).len();
            (page, count)
        })
        .collect();
    let total: usize = counts.iter().map(|(_, count)| count).sum();
    assert!(total > 15, "{counts:?}");
    assert!(
        counts.contains(&(String::from("packages/rust/README.md"), 2)),
        "{counts:?}"
    );
    let with_options = examples_of("packages/rust/README.md")
        .iter()
        .filter(|example| example.options.is_some())
        .count();
    assert_eq!(with_options, 1);
}

#[test]
fn every_example_is_reproduced() {
    let mut failures = Vec::new();
    for example in pages().iter().flat_map(|page| examples_of(page)) {
        let options = example.options.as_ref();
        let text = options.map(ToString::to_string);
        let decoded = to_prql(&decode(&example.document, &example.name), options);
        let read = to_prql_str(&example.document, text.as_deref());
        if decoded.as_ref() != Ok(&example.prql) || read.as_ref() != Ok(&example.prql) {
            failures.push(format!("{}: {decoded:?} / {read:?}", example.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

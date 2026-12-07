//! What every parser shares: the context, and the checks on raw values.

use std::collections::BTreeSet;

use crate::errors::{ErrorCode, Report, at};
use crate::json::{Node, Object};
use crate::policy::settings::Settings;
use crate::utils::identifier;

pub(crate) struct Context<'a> {
    pub(crate) report: Report,
    pub(crate) settings: &'a Settings,
    /// Every `let` name of the document, to catch a table that would silently resolve to one.
    pub(crate) let_names: BTreeSet<String>,
    /// The `let` names a `ref` may point to at the current position.
    pub(crate) visible_lets: BTreeSet<String>,
    /// How many `join` transforms were met so far.
    pub(crate) joins: i64,
}

impl<'a> Context<'a> {
    pub(crate) fn new(settings: &'a Settings) -> Self {
        Self {
            report: Report::default(),
            settings,
            let_names: BTreeSet::new(),
            visible_lets: BTreeSet::new(),
            joins: 0,
        }
    }

    pub(crate) fn add(&mut self, code: ErrorCode, path: &str, message: impl Into<String>) {
        self.report.add(code, path, message);
    }

    /// Reports a node of the wrong shape.
    pub(crate) fn invalid(&mut self, path: &str, message: impl Into<String>) {
        self.add(ErrorCode::InvalidDocument, path, message);
    }
}

/// What stands at a key that may be absent, for messages.
pub(crate) fn describe(value: Option<&Node>) -> &'static str {
    value.map_or("nothing", Node::describe)
}

/// Checks the keys of an object: reports unknown keys (at the key) and missing required keys
/// (at the object). Returns false when a required key is missing.
pub(crate) fn shape(
    context: &mut Context,
    value: &Object,
    path: &str,
    allowed: &[&str],
    required: &[&str],
) -> bool {
    for key in value.keys() {
        if !allowed.contains(&key) {
            context.invalid(&at(path, key), format!("Unknown key {key:?}"));
        }
    }
    let mut complete = true;
    for key in required {
        if !value.has(key) {
            context.invalid(path, format!("Missing required key \"{key}\""));
            complete = false;
        }
    }
    complete
}

/// A non-empty array, or `None` after reporting.
pub(crate) fn list_at<'n>(
    context: &mut Context,
    value: Option<&'n Node>,
    path: &str,
) -> Option<&'n [Node]> {
    let Some(items) = value.and_then(Node::as_array) else {
        context.invalid(
            path,
            format!("Expected an array, found {}", describe(value)),
        );
        return None;
    };
    if items.is_empty() {
        context.invalid(path, "Expected at least one item");
        return None;
    }
    Some(items)
}

/// A single identifier segment given as text, or `None` after reporting. `broken` tells that the
/// text was written with a lone surrogate.
pub(crate) fn name_of(
    context: &mut Context,
    value: &str,
    broken: bool,
    path: &str,
) -> Option<String> {
    if broken || !identifier::is_valid(value) {
        context.add(
            ErrorCode::InvalidIdentifier,
            path,
            format!("{value:?} cannot be used as a name"),
        );
        return None;
    }
    Some(value.to_owned())
}

/// A single identifier segment (alias, `let` name, column of `using`), or `None`.
pub(crate) fn name_at(context: &mut Context, value: Option<&Node>, path: &str) -> Option<String> {
    let Some(text) = value.and_then(Node::as_text) else {
        context.invalid(
            path,
            format!("Expected a string, found {}", describe(value)),
        );
        return None;
    };
    name_of(context, &text.value, text.lone_surrogate, path)
}

/// A column reference given as text, split on dots. See [`column_at`].
pub(crate) fn column_of(
    context: &mut Context,
    value: &str,
    broken: bool,
    path: &str,
    root: &str,
) -> Option<Vec<String>> {
    let mut segments: Vec<String> = value.split('.').map(str::to_owned).collect();
    if broken || !segments.iter().all(|segment| identifier::is_valid(segment)) {
        context.add(
            ErrorCode::InvalidIdentifier,
            path,
            format!("{value:?} is not a valid column reference"),
        );
        return None;
    }
    if segments.len() == 1 {
        segments.insert(0, root.to_owned());
    }
    Some(segments)
}

/// A column reference such as "salary" or "e.salary", split on dots. A column without a relation
/// is prefixed with `root` (`this`, or `that` for the right side of a join).
pub(crate) fn column_at(
    context: &mut Context,
    value: Option<&Node>,
    path: &str,
    root: &str,
) -> Option<Vec<String>> {
    let Some(text) = value.and_then(Node::as_text) else {
        context.invalid(
            path,
            format!("Expected a string, found {}", describe(value)),
        );
        return None;
    };
    column_of(context, &text.value, text.lone_surrogate, path, root)
}

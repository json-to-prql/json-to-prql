//! The document: the depth check, the `let` list and the main query.

use std::collections::BTreeSet;

use super::reader::{Context, describe, name_at};
use super::source::query_at;
use crate::ast::{Document, Let};
use crate::errors::{ErrorCode, at, item};
use crate::json::{Node, Object};
use crate::utils::identifier;

/// Reports every node nested deeper than the limit. Such a node was not built, so nothing below
/// it is visited.
fn too_deep(context: &mut Context, value: &Node, path: &str) {
    match value {
        Node::Deep => context.add(
            ErrorCode::DepthExceeded,
            path,
            "The document is nested too deeply",
        ),
        Node::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                too_deep(context, child, &item(path, index));
            }
        }
        Node::Object(object) => {
            for key in object.keys() {
                if let Some(child) = object.get(key) {
                    too_deep(context, child, &at(path, key));
                }
            }
        }
        _ => {}
    }
}

fn let_at(
    context: &mut Context,
    value: &Node,
    path: &str,
    visible: &mut BTreeSet<String>,
) -> Option<Let> {
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected an object, found {}", value.describe()),
        );
        return None;
    };
    context.visible_lets.clone_from(visible);
    let query = query_at(context, object, path, &["name"]);
    if !object.has("name") {
        context.invalid(path, "Missing required key \"name\"");
        return None;
    }
    let at_name = at(path, "name");
    let name = name_at(context, object.get("name"), &at_name)?;
    if identifier::is_reserved(&name) {
        context.add(
            ErrorCode::TableNameConflict,
            &at_name,
            format!("\"{name}\" is a name of the PRQL standard library"),
        );
        return None;
    }
    if !visible.insert(name.clone()) {
        context.add(
            ErrorCode::DuplicateName,
            &at_name,
            format!("Let \"{name}\" is defined twice"),
        );
        return None;
    }
    Some(Let {
        name,
        query: query?,
    })
}

fn lets_at(context: &mut Context, value: Option<&Node>) -> Option<Vec<Let>> {
    let Some(value) = value else {
        return Some(Vec::new());
    };
    let Some(raw) = value.as_array() else {
        context.invalid(
            "/let",
            format!("Expected an array, found {}", value.describe()),
        );
        return None;
    };
    let mut visible = BTreeSet::new();
    let lets: Vec<_> = raw
        .iter()
        .enumerate()
        .map(|(index, value)| let_at(context, value, &item("/let", index), &mut visible))
        .collect();
    context.visible_lets = visible;
    lets.into_iter().collect()
}

fn let_names(value: &Object) -> BTreeSet<String> {
    value
        .get("let")
        .and_then(Node::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|definition| definition.as_object()?.get("name")?.as_text())
        .filter(|name| !name.lone_surrogate)
        .map(|name| name.value.clone())
        .collect()
}

/// Validates a document and builds the internal AST. Errors go to the report of the context.
pub(crate) fn document_at(context: &mut Context, value: &Node) -> Option<Document> {
    too_deep(context, value, "");
    if context.report.failed() {
        return None;
    }
    let Some(object) = value.as_object() else {
        context.invalid(
            "",
            format!("Expected an object, found {}", value.describe()),
        );
        return None;
    };
    context.let_names = let_names(object);
    if object
        .get("version")
        .is_some_and(|version| version.as_str() != Some("1"))
    {
        context.invalid("/version", "Unsupported version: expected \"1\"");
    }
    for key in ["name", "description"] {
        let text = object.get(key);
        if text.is_some_and(|text| text.as_text().is_none()) {
            context.invalid(
                &at("", key),
                format!("Expected a string, found {}", describe(text)),
            );
        }
    }
    let lets = lets_at(context, object.get("let"));
    let query = query_at(
        context,
        object,
        "",
        &["version", "name", "description", "let"],
    );
    if let Some(max_joins) = context
        .settings
        .max_joins
        .filter(|max| context.joins > *max)
    {
        context.add(
            ErrorCode::JoinsExceeded,
            "",
            format!("The document has more than {max_joins} join(s)"),
        );
    }
    if context.report.failed() {
        return None;
    }
    let text = |key| object.get(key).and_then(Node::as_str).map(str::to_owned);
    Some(Document {
        name: text("name"),
        description: text("description"),
        lets: lets?,
        query: query?,
    })
}

//! Sources, queries and the relations given to `join` and to the set operations.

use std::collections::BTreeSet;

use super::expression::{complete, literal_at};
use super::reader::{Context, list_at, name_at, name_of, shape};
use super::transform::{Pipeline, Scope, pipeline_at};
use crate::ast::{Query, Relation, Source};
use crate::errors::{ErrorCode, at, item};
use crate::json::{Node, Object};
use crate::policy::settings::same_table;
use crate::utils::identifier;

fn table_at(context: &mut Context, segments: Vec<String>, path: &str) -> Option<Vec<String>> {
    if let [name] = segments.as_slice() {
        if identifier::is_reserved(name) {
            context.add(
                ErrorCode::TableNameConflict,
                path,
                format!(
                    "\"{name}\" is a name of the PRQL standard library; give the table a schema"
                ),
            );
            return None;
        }
        if context.let_names.contains(name) {
            context.add(
                ErrorCode::DuplicateName,
                path,
                format!("\"{name}\" is a let; use {{ \"ref\": \"{name}\" }}"),
            );
            return None;
        }
    }
    let allowed = context.settings.allowed_sources.as_ref();
    if allowed.is_some_and(|allowed| {
        !allowed
            .iter()
            .any(|entry| same_table(&entry.path, &segments))
    }) {
        context.add(
            ErrorCode::SourceNotAllowed,
            path,
            format!("Table \"{}\" is not allowed", segments.join(".")),
        );
        return None;
    }
    Some(segments)
}

fn table_name_at(
    context: &mut Context,
    value: &str,
    broken: bool,
    path: &str,
) -> Option<Vec<String>> {
    let segments: Vec<String> = value.split('.').map(str::to_owned).collect();
    let valid = segments.iter().all(|segment| identifier::is_valid(segment));
    if broken || segments.len() > 3 || !valid {
        context.add(
            ErrorCode::InvalidIdentifier,
            path,
            format!("{value:?} is not a valid table name"),
        );
        return None;
    }
    table_at(context, segments, path)
}

fn table_object_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    keys: &[&str],
) -> Option<Vec<String>> {
    shape(context, value, path, keys, &[]);
    if value.has("database") && !value.has("schema") {
        context.invalid(path, "\"database\" needs \"schema\"");
        return None;
    }
    let segments = ["database", "schema", "table"]
        .into_iter()
        .filter(|key| value.has(key))
        .map(|key| name_at(context, value.get(key), &at(path, key)))
        .collect();
    table_at(context, complete(segments)?, path)
}

fn records_at(context: &mut Context, value: &Object, path: &str) -> Option<Source> {
    shape(context, value, path, &["records"], &[]);
    let records_path = at(path, "records");
    let records = list_at(context, value.get("records"), &records_path)?;
    let mut columns: Option<Vec<&str>> = None;
    let rows = records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            let at_record = item(&records_path, index);
            let Some(record) = record.as_object().filter(|record| record.len() > 0) else {
                context.invalid(&at_record, "Expected an object with at least one key");
                return None;
            };
            // Object keys have no portable order, so the columns are sorted by code point.
            let keys: Vec<&str> = record.keys().collect();
            if *columns.get_or_insert_with(|| keys.clone()) != keys {
                context.invalid(&at_record, "Every record must have the same keys");
                return None;
            }
            let names: Vec<_> = keys
                .iter()
                .map(|key| {
                    let broken = record.is_broken_key(key);
                    name_of(context, key, broken, &at(&at_record, key))
                })
                .collect();
            let cells = keys
                .iter()
                .filter_map(|key| Some((key, record.get(key)?)))
                .map(|(key, cell)| literal_at(context, cell, &at(&at_record, key)))
                .collect();
            complete(names)?;
            complete(cells)
        })
        .collect();
    let rows = complete(rows)?;
    Some(Source::Data {
        columns: columns?.into_iter().map(str::to_owned).collect(),
        rows,
    })
}

fn columns_at(context: &mut Context, value: &Object, path: &str) -> Option<Source> {
    let keys = &["columns", "data"];
    if !shape(context, value, path, keys, keys) {
        return None;
    }
    let columns_path = at(path, "columns");
    let data_path = at(path, "data");
    let raw_columns = list_at(context, value.get("columns"), &columns_path);
    let raw_rows = list_at(context, value.get("data"), &data_path);
    let (raw_columns, raw_rows) = (raw_columns?, raw_rows?);
    let mut seen = BTreeSet::new();
    let columns = raw_columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let at_column = item(&columns_path, index);
            let name = name_at(context, Some(column), &at_column)?;
            if !seen.insert(name.clone()) {
                context.add(
                    ErrorCode::DuplicateColumnName,
                    &at_column,
                    format!("Column \"{name}\" is repeated"),
                );
                return None;
            }
            Some(name)
        })
        .collect();
    let rows = raw_rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let at_row = item(&data_path, index);
            let Some(row) = row.as_array().filter(|row| row.len() == raw_columns.len()) else {
                context.invalid(
                    &at_row,
                    format!("Expected an array of {} value(s)", raw_columns.len()),
                );
                return None;
            };
            let cells = row
                .iter()
                .enumerate()
                .map(|(cell_index, cell)| literal_at(context, cell, &item(&at_row, cell_index)))
                .collect();
            complete(cells)
        })
        .collect();
    let columns = complete(columns);
    Some(Source::Data {
        rows: complete(rows)?,
        columns: columns?,
    })
}

/// The alias of a table or `ref` object: `Some(None)` without one, `None` when it is invalid.
fn alias_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    aliasable: bool,
) -> Option<Option<String>> {
    if !aliasable || !value.has("alias") {
        return Some(None);
    }
    name_at(context, value.get("alias"), &at(path, "alias")).map(Some)
}

/// A source. `aliasable` is true for the source of a pipeline (`from e = employees`); a relation
/// given to `join` or to a set operation takes no alias of its own.
pub(crate) fn source_at(
    context: &mut Context,
    value: &Node,
    path: &str,
    aliasable: bool,
) -> Option<Source> {
    if let Some(text) = value.as_text() {
        let path = table_name_at(context, &text.value, text.lone_surrogate, path)?;
        return Some(Source::Table { path, alias: None });
    }
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected a source, found {}", value.describe()),
        );
        return None;
    };
    let alias: &[&str] = if aliasable { &["alias"] } else { &[] };
    if object.has("table") {
        let keys = [&["table", "schema", "database"], alias].concat();
        let table = table_object_at(context, object, path, &keys);
        let alias = alias_at(context, object, path, aliasable);
        return Some(Source::Table {
            path: table?,
            alias: alias?,
        });
    }
    if object.has("ref") {
        shape(context, object, path, &[&["ref"], alias].concat(), &[]);
        let at_ref = at(path, "ref");
        let name = name_at(context, object.get("ref"), &at_ref);
        if let Some(name) = name
            .as_ref()
            .filter(|name| !context.visible_lets.contains(*name))
        {
            context.add(
                ErrorCode::UnknownRef,
                &at_ref,
                format!("No earlier let is named \"{name}\""),
            );
            return None;
        }
        let alias = alias_at(context, object, path, aliasable);
        return Some(Source::Ref {
            name: name?,
            alias: alias?,
        });
    }
    if object.has("records") || object.has("columns") || object.has("data") {
        if !context.settings.allow_inline_data {
            context.add(
                ErrorCode::InlineDataDisabled,
                path,
                "Inline data is not enabled",
            );
            return None;
        }
        return if object.has("records") {
            records_at(context, object, path)
        } else {
            columns_at(context, object, path)
        };
    }
    context.invalid(path, "Unknown source");
    None
}

/// `{ "source", "transforms" }`: the main query, a `let` body or a subquery.
pub(crate) fn query_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    extra_keys: &[&str],
) -> Option<Query> {
    let keys = [&["source", "transforms"], extra_keys].concat();
    shape(context, value, path, &keys, &["source"]);
    let mut scope = Scope::default();
    let source = match value.get("source") {
        Some(source) => source_at(context, source, &at(path, "source"), true),
        None => None,
    };
    if let Some(Source::Table { alias, .. } | Source::Ref { alias, .. }) = &source {
        scope.aliases.extend(alias.clone());
    }
    let transforms = match value.get("transforms") {
        None => Some(Vec::new()),
        Some(transforms) => pipeline_at(
            context,
            transforms,
            &at(path, "transforms"),
            Pipeline::Root,
            &mut scope,
            false,
        ),
    };
    Some(Query {
        source: source?,
        transforms: transforms?,
    })
}

/// What `join` and the set operations receive: a table, a `ref`, inline data or a subquery.
pub(crate) fn relation_at(context: &mut Context, value: &Node, path: &str) -> Option<Relation> {
    if let Some(object) = value.as_object().filter(|object| object.has("source")) {
        return query_at(context, object, path, &[]).map(Relation::Query);
    }
    source_at(context, value, path, false).map(Relation::Source)
}

//! The parts of the policy that change the query instead of rejecting it.

use super::settings::{Settings, same_table};
use crate::ast::{Column, Document, Expr, Let, ListKind, Query, Relation, Source, Transform};

/// The transforms the policy puts right after a table: required filters, then allowed columns.
fn guards(settings: &Settings, table: &[String]) -> Vec<Transform> {
    let mut transforms: Vec<Transform> = settings
        .required_filters
        .iter()
        .filter(|entry| same_table(&entry.path, table))
        .map(|entry| Transform::Filter(entry.condition.clone()))
        .collect();
    let columns = settings
        .allowed_sources
        .iter()
        .flatten()
        .find(|entry| same_table(&entry.path, table))
        .and_then(|entry| entry.columns.as_ref());
    if let Some(columns) = columns {
        transforms.push(Transform::List {
            kind: ListKind::Select,
            items: columns
                .iter()
                .map(|column| Column {
                    expr: Expr::Column(vec![String::from("this"), column.clone()]),
                    alias: None,
                })
                .collect(),
        });
    }
    transforms
}

fn guard_query(settings: &Settings, query: Query) -> Query {
    let mut transforms = match &query.source {
        Source::Table { path, .. } => guards(settings, path),
        _ => Vec::new(),
    };
    transforms.extend(
        query
            .transforms
            .into_iter()
            .map(|transform| guard_transform(settings, transform)),
    );
    Query {
        source: query.source,
        transforms,
    }
}

/// A guarded table outside the start of a pipeline becomes a subquery that carries its guards.
/// Returns the relation and whether it was wrapped.
fn guard_relation(settings: &Settings, relation: Relation) -> (Relation, bool) {
    match relation {
        Relation::Query(query) => (Relation::Query(guard_query(settings, query)), false),
        Relation::Source(source) => {
            let transforms = match &source {
                Source::Table { path, .. } => guards(settings, path),
                _ => Vec::new(),
            };
            if transforms.is_empty() {
                (Relation::Source(source), false)
            } else {
                (Relation::Query(Query { source, transforms }), true)
            }
        }
    }
}

fn guard_transform(settings: &Settings, transform: Transform) -> Transform {
    match transform {
        Transform::Join {
            relation,
            alias,
            side,
            on,
        } => {
            // Keeps the name the document uses for the relation: without an alias, the table
            // name.
            let table = match &relation {
                Relation::Source(Source::Table { path, .. }) => path.last().cloned(),
                _ => None,
            };
            let (relation, wrapped) = guard_relation(settings, relation);
            Transform::Join {
                relation,
                alias: alias.or(if wrapped { table } else { None }),
                side,
                on,
            }
        }
        Transform::Append { relation, by_name } => Transform::Append {
            relation: guard_relation(settings, relation).0,
            by_name,
        },
        Transform::Set { kind, relation } => Transform::Set {
            kind,
            relation: guard_relation(settings, relation).0,
        },
        other => other,
    }
}

/// Applies the parts of the policy that change the query instead of rejecting it.
pub(crate) fn apply_policy(document: Document, settings: &Settings) -> Document {
    let mut query = guard_query(settings, document.query);
    // Bounded after a `take`, until a transform that can add rows again.
    let mut paged = false;
    for transform in &query.transforms {
        match transform {
            Transform::Take { .. } => paged = true,
            Transform::Join { .. } | Transform::Append { .. } => paged = false,
            Transform::Set { kind, .. } if *kind == crate::ast::SetKind::Union => paged = false,
            _ => {}
        }
    }
    if let Some(take) = settings.default_take.filter(|_| !paged) {
        query.transforms.push(Transform::Take { take, offset: 0 });
    }
    Document {
        name: document.name,
        description: document.description,
        lets: document
            .lets
            .into_iter()
            .map(|definition| Let {
                name: definition.name,
                query: guard_query(settings, definition.query),
            })
            .collect(),
        query,
    }
}

//! The whole PRQL text: layout, pipelines and transforms.

use super::expression::{emit_condition, emit_expression, operand};
use crate::ast::{
    Column, Document, Expr, Frame, JoinOn, Query, Relation, SetKind, Source, Transform,
};
use crate::policy::settings::Settings;
use crate::utils::{identifier, text};

const INDENT: &str = "  ";

fn indent(lines: Vec<String>) -> impl Iterator<Item = String> {
    lines.into_iter().map(|line| format!("{INDENT}{line}"))
}

fn tuple(items: &[Column]) -> String {
    let parts: Vec<String> = items
        .iter()
        .map(|item| match &item.alias {
            None => emit_expression(&item.expr),
            Some(alias) => format!(
                "{} = {}",
                identifier::quote(alias),
                emit_expression(&item.expr)
            ),
        })
        .collect();
    format!("{{{}}}", parts.join(", "))
}

/// A nested pipeline: on the same line when it is one single-line transform, else a block.
fn nested(head: String, pipeline: &[Transform]) -> Vec<String> {
    let mut lines: Vec<String> = pipeline.iter().flat_map(transform_lines).collect();
    if lines.len() == 1 {
        return vec![format!("{head} ({})", lines.remove(0))];
    }
    let mut block = vec![format!("{head} (")];
    block.extend(indent(lines));
    block.push(String::from(")"));
    block
}

fn frame(value: &Frame) -> String {
    let bounds = |mode: &str, preceding: &Option<i64>, following: &Option<i64>| {
        let start = match preceding {
            None => String::new(),
            Some(0) => String::from("0"),
            Some(preceding) => format!("-{preceding}"),
        };
        let end = following.map(|following| following.to_string());
        format!(" {mode}:{start}..{}", end.unwrap_or_default())
    };
    match value {
        Frame::None => String::new(),
        Frame::Expanding => String::from(" expanding:true"),
        Frame::Rolling(size) => format!(" rolling:{size}"),
        Frame::Rows {
            preceding,
            following,
        } => bounds("rows", preceding, following),
        Frame::Range {
            preceding,
            following,
        } => bounds("range", preceding, following),
    }
}

fn data(columns: &[String], rows: &[Vec<Expr>]) -> String {
    let rows: Vec<String> = rows
        .iter()
        .map(|row| {
            let cells: Vec<String> = columns
                .iter()
                .zip(row)
                .map(|(column, cell)| {
                    format!("{} = {}", identifier::quote(column), emit_expression(cell))
                })
                .collect();
            format!("{{{}}}", cells.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

fn source_text(source: &Source) -> String {
    let (name, alias) = match source {
        Source::Data { columns, rows } => return data(columns, rows),
        Source::Table { path, alias } => (identifier::path(path), alias),
        Source::Ref { name, alias } => (identifier::quote(name), alias),
    };
    match alias {
        None => name,
        Some(alias) => format!("{} = {name}", identifier::quote(alias)),
    }
}

fn query_lines(source: &Source, transforms: &[Transform]) -> Vec<String> {
    let mut lines = vec![format!("from {}", source_text(source))];
    lines.extend(transforms.iter().flat_map(transform_lines));
    lines
}

/// A relation as the argument of `join` or of a set operation; a subquery spans several lines.
fn relation_lines(relation: &Relation, alias: Option<&str>) -> Vec<String> {
    let prefix = alias.map_or_else(String::new, |alias| {
        format!("{} = ", identifier::quote(alias))
    });
    let lines = match relation {
        Relation::Source(source @ (Source::Table { .. } | Source::Ref { .. })) => {
            return vec![format!("{prefix}{}", source_text(source))];
        }
        Relation::Source(source) => query_lines(source, &[]),
        Relation::Query(Query { source, transforms }) => query_lines(source, transforms),
    };
    let mut block = vec![format!("{prefix}(")];
    block.extend(indent(lines));
    block.push(String::from(")"));
    block
}

/// Puts `head` before the first line and `tail` after the last one.
fn around(head: &str, mut lines: Vec<String>, tail: &str) -> Vec<String> {
    if let Some(first) = lines.first_mut() {
        *first = format!("{head} {first}");
    }
    if let Some(last) = lines.last_mut() {
        last.push_str(tail);
    }
    lines
}

fn transform_lines(transform: &Transform) -> Vec<String> {
    match transform {
        Transform::List { kind, items } => vec![format!("{} {}", kind.key(), tuple(items))],
        Transform::Filter(condition) => vec![format!("filter {}", emit_condition(condition))],
        Transform::Sort(items) => {
            let items: Vec<String> = items
                .iter()
                .map(|item| {
                    let sign = if item.descending { "-" } else { "" };
                    format!("{sign}{}", operand(&item.expr))
                })
                .collect();
            vec![format!("sort {{{}}}", items.join(", "))]
        }
        Transform::Take { take, offset: 0 } => vec![format!("take {take}")],
        Transform::Take { take, offset } => {
            vec![format!("take {}..{}", offset + 1, offset + take)]
        }
        Transform::Group { by, pipeline } => nested(format!("group {}", tuple(by)), pipeline),
        Transform::Window {
            frame: value,
            pipeline,
        } => nested(format!("window{}", frame(value)), pipeline),
        Transform::Join {
            relation,
            alias,
            side,
            on,
        } => {
            let head = if side == "inner" {
                String::from("join")
            } else {
                format!("join side:{side}")
            };
            let condition = match on {
                JoinOn::Using(columns) => columns
                    .iter()
                    .map(|column| format!("=={}", identifier::quote(column)))
                    .collect::<Vec<_>>()
                    .join(" && "),
                JoinOn::Condition(condition) => emit_condition(condition),
            };
            around(
                &head,
                relation_lines(relation, alias.as_deref()),
                &format!(" ({condition})"),
            )
        }
        Transform::Append { relation, by_name } => around(
            if *by_name { "append by:name" } else { "append" },
            relation_lines(relation, None),
            "",
        ),
        Transform::Set {
            kind: SetKind::Union,
            relation,
        } => {
            let mut lines = around("append", relation_lines(relation, None), "");
            lines.push(String::from("group this (take 1)"));
            lines
        }
        Transform::Set { kind, relation } => around(kind.key(), relation_lines(relation, None), ""),
        Transform::Distinct(columns) => {
            let by = match columns {
                None => String::from("this"),
                Some(columns) => {
                    let columns: Vec<String> = columns
                        .iter()
                        .map(|column| identifier::path(column))
                        .collect();
                    format!("{{{}}}", columns.join(", "))
                }
            };
            vec![format!("group {by} (take 1)")]
        }
    }
}

/// The whole PRQL text: blocks separated by one blank line, ending with a line break.
pub(crate) fn emit_document(document: &Document, settings: &Settings) -> String {
    let mut blocks: Vec<Vec<String>> = Vec::new();
    if let Some(target) = &settings.target {
        blocks.push(vec![format!("prql target:{target}")]);
    }
    if settings.comments {
        let comments: Vec<String> = [&document.name, &document.description]
            .into_iter()
            .flatten()
            .map(|value| text::comment(value))
            .filter(|value| !value.is_empty())
            .map(|value| format!("# {value}"))
            .collect();
        if !comments.is_empty() {
            blocks.push(comments);
        }
    }
    for definition in &document.lets {
        let Query { source, transforms } = &definition.query;
        let mut block = vec![format!("let {} = (", identifier::quote(&definition.name))];
        block.extend(indent(query_lines(source, transforms)));
        block.push(String::from(")"));
        blocks.push(block);
    }
    let Query { source, transforms } = &document.query;
    blocks.push(query_lines(source, transforms));
    let blocks: Vec<String> = blocks.iter().map(|block| block.join("\n")).collect();
    format!("{}\n", blocks.join("\n\n"))
}

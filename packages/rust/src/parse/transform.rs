//! Transforms and pipelines.

use std::collections::BTreeSet;

use super::expression::{aggregation_at, all, complete, condition_at, expression_at};
use super::reader::{Context, column_at, column_of, describe, list_at, name_at, shape};
use super::source::relation_at;
use crate::ast::{Column, Condition, Expr, Frame, JoinOn, ListKind, SetKind, SortItem, Transform};
use crate::errors::{ErrorCode, at, item};
use crate::generated::constants::{JOIN_SIDES, TRANSFORMS};
use crate::json::{Node, Object};
use crate::utils::number;

/// Where a pipeline is: it decides which transforms it accepts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pipeline {
    Root,
    Group,
    Window,
}

impl Pipeline {
    fn name(self) -> &'static str {
        match self {
            Pipeline::Root => "root",
            Pipeline::Group => "group",
            Pipeline::Window => "window",
        }
    }
}

/// Relation aliases already taken in the current pipeline.
#[derive(Default)]
pub(crate) struct Scope {
    pub(crate) aliases: BTreeSet<String>,
}

/// An integer of at least `minimum`.
fn integer_at(value: Option<&Node>, minimum: i64) -> Option<i64> {
    value
        .and_then(Node::as_number)
        .and_then(number::integer)
        .filter(|value| *value >= minimum)
}

/// One item of `select`, `group`, `derive` or `aggregate`.
fn item_at(context: &mut Context, value: &Node, path: &str, mode: ListKind) -> Option<Column> {
    let select = mode == ListKind::Select;
    if select && value.as_text().is_some() {
        let expr = column_at(context, Some(value), path, "this").map(Expr::Column)?;
        return Some(Column { expr, alias: None });
    }
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected an item, found {}", value.describe()),
        );
        return None;
    };
    let aggregation = !select && object.has("type");
    if select {
        shape(context, object, path, &["alias", "field", "expr"], &[]);
    } else {
        let keys = &["alias", "field", "expr", "type"];
        shape(context, object, path, keys, &["alias"]);
    }
    let has_field = object.has("field");
    let has_expr = object.has("expr");
    let has_alias = object.has("alias");

    let problem = if has_field && has_expr {
        Some("Expected at most one of \"field\" and \"expr\"")
    } else if !aggregation && !has_field && !has_expr {
        Some("Expected \"field\" or \"expr\"")
    } else if mode == ListKind::Aggregate && !aggregation && has_field {
        Some("\"field\" needs an aggregation \"type\"")
    } else if select && has_expr && !has_alias {
        Some("An item with \"expr\" needs \"alias\"")
    } else {
        None
    };
    if let Some(problem) = problem {
        context.invalid(path, problem);
    }
    let alias = if has_alias {
        Some(name_at(context, object.get("alias"), &at(path, "alias")))
    } else {
        None
    };
    if problem.is_some() {
        return None;
    }

    let operand = match (object.get("field"), object.get("expr")) {
        (Some(field), _) => {
            column_at(context, Some(field), &at(path, "field"), "this").map(Expr::Column)
        }
        (None, Some(expr)) => expression_at(context, expr, &at(path, "expr")),
        (None, None) => None,
    };
    let expr = if aggregation {
        let has_operand = has_field || has_expr;
        aggregation_at(context, object.get("type"), operand, has_operand, path)
    } else {
        operand
    };
    Some(Column {
        expr: expr?,
        alias: match alias {
            None => None,
            Some(alias) => Some(alias?),
        },
    })
}

/// The name of the column an item produces, when it can be known.
fn column_name(column: &Column) -> Option<&str> {
    match (&column.alias, &column.expr) {
        (Some(alias), _) => Some(alias),
        (None, Expr::Column(path)) => path.last().map(String::as_str),
        _ => None,
    }
}

fn items_at(
    context: &mut Context,
    value: Option<&Node>,
    path: &str,
    mode: ListKind,
) -> Option<Vec<Column>> {
    let raw = list_at(context, value, path)?;
    let mut names = BTreeSet::new();
    let items = raw
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let at_item = item(path, index);
            let column = item_at(context, value, &at_item, mode)?;
            if let Some(name) = column_name(&column) {
                if !names.insert(name.to_owned()) {
                    context.add(
                        ErrorCode::DuplicateColumnName,
                        &at_item,
                        format!("Column \"{name}\" is produced twice; give one of them an alias"),
                    );
                    return None;
                }
            }
            Some(column)
        })
        .collect();
    complete(items)
}

fn list_transform_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    kind: ListKind,
) -> Option<Transform> {
    let key = kind.key();
    shape(context, value, path, &[key], &[]);
    let items = items_at(context, value.get(key), &at(path, key), kind)?;
    Some(Transform::List { kind, items })
}

fn filter_at(context: &mut Context, value: &Object, path: &str) -> Option<Transform> {
    shape(context, value, path, &["filter"], &[]);
    let at_filter = at(path, "filter");
    let filter = value.get("filter")?;
    if filter.as_array().is_none() {
        return condition_at(context, filter, &at_filter).map(Transform::Filter);
    }
    let raw = list_at(context, Some(filter), &at_filter)?;
    let conditions = raw
        .iter()
        .enumerate()
        .map(|(index, value)| condition_at(context, value, &item(&at_filter, index)))
        .collect();
    Some(Transform::Filter(all(true, complete(conditions)?)))
}

fn sort_item_at(context: &mut Context, value: &Node, path: &str) -> Option<SortItem> {
    if let Some(text) = value.as_text() {
        let descending = text.value.starts_with('-');
        let name = text
            .value
            .strip_prefix(['-', '+'])
            .unwrap_or(text.value.as_str());
        let column = column_of(context, name, text.lone_surrogate, path, "this")?;
        return Some(SortItem {
            expr: Expr::Column(column),
            descending,
        });
    }
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected a sort item, found {}", value.describe()),
        );
        return None;
    };
    shape(context, object, path, &["field", "expr", "direction"], &[]);
    if object.has("field") == object.has("expr") {
        context.invalid(path, "Expected exactly one of \"field\" and \"expr\"");
        return None;
    }
    let descending = match object.get("direction").map(Node::as_str) {
        None | Some(Some("asc")) => false,
        Some(Some("desc")) => true,
        Some(_) => {
            context.invalid(&at(path, "direction"), "Expected \"asc\" or \"desc\"");
            return None;
        }
    };
    let expr = match (object.get("field"), object.get("expr")) {
        (Some(field), _) => {
            column_at(context, Some(field), &at(path, "field"), "this").map(Expr::Column)
        }
        (None, Some(expr)) => expression_at(context, expr, &at(path, "expr")),
        (None, None) => None,
    };
    Some(SortItem {
        expr: expr?,
        descending,
    })
}

fn sort_at(context: &mut Context, value: &Object, path: &str) -> Option<Transform> {
    shape(context, value, path, &["sort"], &[]);
    let at_sort = at(path, "sort");
    let raw = list_at(context, value.get("sort"), &at_sort)?;
    let items = raw
        .iter()
        .enumerate()
        .map(|(index, value)| sort_item_at(context, value, &item(&at_sort, index)))
        .collect();
    complete(items).map(Transform::Sort)
}

fn take_at(context: &mut Context, value: &Object, path: &str) -> Option<Transform> {
    shape(context, value, path, &["take", "offset"], &[]);
    let take = integer_at(value.get("take"), 1);
    if take.is_none() {
        context.invalid(&at(path, "take"), "Expected an integer of at least 1");
    }
    let offset = if value.has("offset") {
        integer_at(value.get("offset"), 0)
    } else {
        Some(0)
    };
    if offset.is_none() {
        context.invalid(&at(path, "offset"), "Expected an integer of at least 0");
    }
    let (mut take, offset) = (take?, offset?);
    if take + offset > number::MAX_SAFE_INTEGER {
        context.invalid(path, "\"offset\" plus \"take\" is too large");
        return None;
    }
    if let Some(max_take) = context
        .settings
        .max_take
        .filter(|max_take| take > *max_take)
    {
        if !context.settings.clamp_take {
            context.add(
                ErrorCode::TakeExceedsLimit,
                &at(path, "take"),
                format!("\"take\" cannot exceed {max_take}"),
            );
            return None;
        }
        take = max_take;
    }
    Some(Transform::Take { take, offset })
}

fn group_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    scope: &mut Scope,
) -> Option<Transform> {
    shape(
        context,
        value,
        path,
        &["group", "aggregate", "transforms"],
        &[],
    );
    let by = items_at(
        context,
        value.get("group"),
        &at(path, "group"),
        ListKind::Select,
    );
    let pipeline = match (value.get("aggregate"), value.get("transforms")) {
        (Some(aggregate), None) => {
            let at_aggregate = at(path, "aggregate");
            let items = items_at(context, Some(aggregate), &at_aggregate, ListKind::Aggregate);
            let keys: BTreeSet<&str> = by.iter().flatten().filter_map(column_name).collect();
            let mut repeated = false;
            for (index, column) in items.iter().flatten().enumerate() {
                let Some(name) = column_name(column).filter(|name| keys.contains(name)) else {
                    continue;
                };
                context.add(
                    ErrorCode::DuplicateColumnName,
                    &item(&at_aggregate, index),
                    format!("Column \"{name}\" is already a key of the group"),
                );
                repeated = true;
            }
            if repeated {
                return None;
            }
            vec![Transform::List {
                kind: ListKind::Aggregate,
                items: items?,
            }]
        }
        (None, Some(transforms)) => {
            let at_transforms = at(path, "transforms");
            pipeline_at(
                context,
                transforms,
                &at_transforms,
                Pipeline::Group,
                scope,
                true,
            )?
        }
        _ => {
            context.invalid(
                path,
                "Expected exactly one of \"aggregate\" and \"transforms\"",
            );
            return None;
        }
    };
    Some(Transform::Group { by: by?, pipeline })
}

fn join_condition_at(context: &mut Context, value: &Object, path: &str) -> Option<JoinOn> {
    match (value.get("using"), value.get("on")) {
        (Some(using), None) => {
            let at_using = at(path, "using");
            let raw = list_at(context, Some(using), &at_using)?;
            let columns = raw
                .iter()
                .enumerate()
                .map(|(index, value)| name_at(context, Some(value), &item(&at_using, index)))
                .collect();
            complete(columns).map(JoinOn::Using)
        }
        (None, Some(on)) => {
            let at_on = at(path, "on");
            if on.as_array().is_none() {
                return condition_at(context, on, &at_on).map(JoinOn::Condition);
            }
            let raw = list_at(context, Some(on), &at_on)?;
            let pairs = raw
                .iter()
                .enumerate()
                .map(|(index, pair)| {
                    let at_pair = item(&at_on, index);
                    let Some(pair) = pair.as_object() else {
                        context.invalid(
                            &at_pair,
                            format!(
                                "Expected {{ \"left\", \"right\" }}, found {}",
                                pair.describe()
                            ),
                        );
                        return None;
                    };
                    let keys = &["left", "right"];
                    if !shape(context, pair, &at_pair, keys, keys) {
                        return None;
                    }
                    let left = column_at(context, pair.get("left"), &at(&at_pair, "left"), "this");
                    let right =
                        column_at(context, pair.get("right"), &at(&at_pair, "right"), "that");
                    Some(Condition::Compare {
                        left: Expr::Column(left?),
                        symbol: "==",
                        right: Expr::Column(right?),
                    })
                })
                .collect();
            Some(JoinOn::Condition(all(true, complete(pairs)?)))
        }
        _ => {
            context.invalid(path, "Expected exactly one of \"using\" and \"on\"");
            None
        }
    }
}

fn join_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    scope: &mut Scope,
) -> Option<Transform> {
    context.joins += 1;
    shape(
        context,
        value,
        path,
        &["join", "alias", "side", "using", "on"],
        &[],
    );
    let relation = relation_at(context, value.get("join")?, &at(path, "join"));
    let side = match value.get("side").map(Node::as_str) {
        None => Some("inner"),
        Some(side) => side.filter(|side| JOIN_SIDES.contains(side)),
    };
    if side.is_none() {
        context.invalid(
            &at(path, "side"),
            format!("Expected one of: {}", JOIN_SIDES.join(", ")),
        );
    }
    let mut valid = true;
    let mut alias = None;
    if value.has("alias") {
        let at_alias = at(path, "alias");
        alias = name_at(context, value.get("alias"), &at_alias);
        match &alias {
            None => valid = false,
            Some(name) => {
                if !scope.aliases.insert(name.clone()) {
                    context.add(
                        ErrorCode::DuplicateName,
                        &at_alias,
                        format!("Alias \"{name}\" is already in use"),
                    );
                    valid = false;
                }
            }
        }
    }
    let on = join_condition_at(context, value, path);
    if !valid {
        return None;
    }
    Some(Transform::Join {
        relation: relation?,
        alias,
        side: side?.to_owned(),
        on: on?,
    })
}

/// A bound of a frame: `Some(None)` for `null` (unbounded), `None` when it is invalid.
fn bound_at(context: &mut Context, bounds: &Object, path: &str, key: &str) -> Option<Option<i64>> {
    match bounds.get(key) {
        None => None,
        Some(Node::Null) => Some(None),
        bound => {
            let value = integer_at(bound, 0);
            if value.is_none() {
                context.invalid(&at(path, key), "Expected null or an integer of at least 0");
            }
            value.map(Some)
        }
    }
}

fn frame_at(context: &mut Context, value: &Node, path: &str) -> Option<Frame> {
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected a frame object, found {}", value.describe()),
        );
        return None;
    };
    let mut keys = object.keys();
    let mode = match (keys.next(), keys.next()) {
        (None, _) => return Some(Frame::None),
        (Some(mode @ ("rows" | "range" | "expanding" | "rolling")), None) => mode,
        _ => {
            context.invalid(
                path,
                "Expected {} or exactly one of \"rows\", \"range\", \"expanding\", \"rolling\"",
            );
            return None;
        }
    };
    let at_mode = at(path, mode);
    let content = object.get(mode);
    if mode == "expanding" {
        if content == Some(&Node::Bool(true)) {
            return Some(Frame::Expanding);
        }
        context.invalid(&at_mode, "Expected true");
        return None;
    }
    if mode == "rolling" {
        let size = integer_at(content, 1);
        if size.is_none() {
            context.invalid(&at_mode, "Expected an integer of at least 1");
        }
        return size.map(Frame::Rolling);
    }
    let Some(bounds) = content.and_then(Node::as_object) else {
        context.invalid(
            &at_mode,
            format!("Expected an object, found {}", describe(content)),
        );
        return None;
    };
    let keys = &["preceding", "following"];
    shape(context, bounds, &at_mode, keys, keys);
    let preceding = bound_at(context, bounds, &at_mode, "preceding");
    let following = bound_at(context, bounds, &at_mode, "following");
    let (preceding, following) = (preceding?, following?);
    Some(if mode == "rows" {
        Frame::Rows {
            preceding,
            following,
        }
    } else {
        Frame::Range {
            preceding,
            following,
        }
    })
}

fn window_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    scope: &mut Scope,
) -> Option<Transform> {
    let keys = &["window", "transforms"];
    shape(context, value, path, keys, keys);
    let frame = match value.get("window") {
        None => None,
        Some(frame) => frame_at(context, frame, &at(path, "window")),
    };
    let pipeline = match value.get("transforms") {
        None => None,
        Some(transforms) => {
            let at_transforms = at(path, "transforms");
            pipeline_at(
                context,
                transforms,
                &at_transforms,
                Pipeline::Window,
                scope,
                true,
            )
        }
    };
    Some(Transform::Window {
        frame: frame?,
        pipeline: pipeline?,
    })
}

fn append_at(context: &mut Context, value: &Object, path: &str) -> Option<Transform> {
    shape(context, value, path, &["append", "by"], &[]);
    let relation = relation_at(context, value.get("append")?, &at(path, "append"));
    let by_name = match value.get("by").map(Node::as_str) {
        None | Some(Some("position")) => false,
        Some(Some("name")) => true,
        Some(_) => {
            context.invalid(&at(path, "by"), "Expected \"position\" or \"name\"");
            return None;
        }
    };
    Some(Transform::Append {
        relation: relation?,
        by_name,
    })
}

fn set_operation_at(
    context: &mut Context,
    value: &Object,
    path: &str,
    kind: SetKind,
) -> Option<Transform> {
    let key = kind.key();
    shape(context, value, path, &[key], &[]);
    let relation = relation_at(context, value.get(key)?, &at(path, key))?;
    Some(Transform::Set { kind, relation })
}

fn distinct_at(context: &mut Context, value: &Object, path: &str) -> Option<Transform> {
    shape(context, value, path, &["distinct"], &[]);
    let at_distinct = at(path, "distinct");
    let distinct = value.get("distinct");
    if distinct == Some(&Node::Bool(true)) {
        return Some(Transform::Distinct(None));
    }
    if distinct.and_then(Node::as_array).is_none() {
        context.invalid(&at_distinct, "Expected true or a list of columns");
        return None;
    }
    let raw = list_at(context, distinct, &at_distinct)?;
    let columns = raw
        .iter()
        .enumerate()
        .map(|(index, value)| column_at(context, Some(value), &item(&at_distinct, index), "this"))
        .collect();
    complete(columns).map(|columns| Transform::Distinct(Some(columns)))
}

fn principal_key(context: &mut Context, value: &Object, path: &str) -> Option<&'static str> {
    let present: Vec<&str> = TRANSFORMS
        .iter()
        .map(|entry| entry.key)
        .filter(|key| value.has(key))
        .collect();
    // `group` owns `aggregate` as its shorthand; `window` and `group` own `transforms`.
    let grouped = present.contains(&"group");
    let keys: Vec<&str> = present
        .into_iter()
        .filter(|key| !(grouped && *key == "aggregate"))
        .collect();
    match keys.as_slice() {
        [key] => Some(*key),
        [] => {
            let known: Vec<&str> = TRANSFORMS.iter().map(|entry| entry.key).collect();
            context.add(
                ErrorCode::UnknownTransform,
                path,
                format!("Unknown transform: expected one of {}", known.join(", ")),
            );
            None
        }
        _ => {
            context.add(
                ErrorCode::AmbiguousTransform,
                path,
                format!("More than one transform: {}", keys.join(", ")),
            );
            None
        }
    }
}

fn transform_at(
    context: &mut Context,
    value: &Node,
    path: &str,
    pipeline: Pipeline,
    scope: &mut Scope,
) -> Option<Transform> {
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected a transform, found {}", value.describe()),
        );
        return None;
    };
    let key = principal_key(context, object, path)?;
    let allowed = TRANSFORMS
        .iter()
        .any(|entry| entry.key == key && entry.contexts.contains(&pipeline.name()));
    if !allowed {
        context.add(
            ErrorCode::TransformNotAllowedHere,
            path,
            format!("\"{key}\" cannot be used inside \"{}\"", pipeline.name()),
        );
        return None;
    }
    match key {
        "select" => list_transform_at(context, object, path, ListKind::Select),
        "derive" => list_transform_at(context, object, path, ListKind::Derive),
        "aggregate" => list_transform_at(context, object, path, ListKind::Aggregate),
        "filter" => filter_at(context, object, path),
        "sort" => sort_at(context, object, path),
        "take" => take_at(context, object, path),
        "group" => group_at(context, object, path, scope),
        "join" => join_at(context, object, path, scope),
        "window" => window_at(context, object, path, scope),
        "append" => append_at(context, object, path),
        "union" => set_operation_at(context, object, path, SetKind::Union),
        "intersect" => set_operation_at(context, object, path, SetKind::Intersect),
        "remove" => set_operation_at(context, object, path, SetKind::Remove),
        "distinct" => distinct_at(context, object, path),
        _ => {
            // A transform of the data tables that this library does not know how to read.
            context.add(
                ErrorCode::UnknownTransform,
                path,
                format!("Unknown transform \"{key}\""),
            );
            None
        }
    }
}

pub(crate) fn pipeline_at(
    context: &mut Context,
    value: &Node,
    path: &str,
    pipeline: Pipeline,
    scope: &mut Scope,
    required: bool,
) -> Option<Vec<Transform>> {
    let Some(raw) = value.as_array() else {
        context.invalid(
            path,
            format!("Expected an array, found {}", value.describe()),
        );
        return None;
    };
    if required && raw.is_empty() {
        context.invalid(path, "Expected at least one transform");
        return None;
    }
    let transforms = raw
        .iter()
        .enumerate()
        .map(|(index, value)| transform_at(context, value, &item(path, index), pipeline, scope))
        .collect();
    complete(transforms)
}

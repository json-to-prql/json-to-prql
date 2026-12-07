//! Expressions and conditions.

use super::reader::{Context, column_at, describe, list_at, shape};
use crate::ast::{ConcatPart, Condition, Expr, Literal};
use crate::errors::{ErrorCode, at, item};
use crate::generated::constants::{
    Argument, CAST_TYPES, COMPARISON_OPERATORS, DATE_UNITS, EXPRESSION_OPERATORS, FUNCTIONS,
    Function, INTERVAL_UNITS,
};
use crate::json::{Node, Object, Text};
use crate::utils::{identifier, number, temporal, text};

const EXPRESSION_KEYS: &[&str] = &[
    "field",
    "date",
    "time",
    "timestamp",
    "interval",
    "op",
    "fn",
    "case",
    "cast",
    "concat",
    "prql",
];

/// Every item, when none of them failed. The items are all read before, so that each one
/// reports its own errors.
pub(crate) fn complete<T>(items: Vec<Option<T>>) -> Option<Vec<T>> {
    items.into_iter().collect()
}

fn function(name: Option<&Node>) -> Option<&'static Function> {
    let name = name?.as_str()?;
    FUNCTIONS.iter().find(|definition| definition.name == name)
}

/// The values of an `enum` argument, by the name of their list in the data tables.
fn enumeration(name: Option<&str>) -> &'static [&'static str] {
    match name {
        Some("date-units") => DATE_UNITS,
        _ => &[],
    }
}

/// The PRQL function of a text operator, and whether it ignores case.
fn text_operator(operator: &str) -> (&'static str, bool) {
    match operator {
        "contains" => ("text.contains", false),
        "starts_with" => ("text.starts_with", false),
        "ends_with" => ("text.ends_with", false),
        "icontains" => ("text.contains", true),
        "istarts_with" => ("text.starts_with", true),
        _ => ("text.ends_with", true),
    }
}

/// The text of a string literal, or `None` after reporting why it cannot be written.
fn string_at(context: &mut Context, value: &Text, path: &str) -> Option<String> {
    let problem = if value.lone_surrogate {
        "The string contains a lone surrogate"
    } else if text::has_unsafe_quote(&value.value) {
        "A string cannot contain two single quotes in a row, or a backslash and a single quote"
    } else if text::has_backslash(&value.value) && !context.settings.allow_backslashes {
        "Backslashes in strings are not enabled"
    } else {
        return Some(value.value.clone());
    };
    context.add(ErrorCode::InvalidLiteral, path, problem);
    None
}

fn number_at(context: &mut Context, value: f64, path: &str) -> Option<Expr> {
    if !number::is_representable(value) {
        context.add(
            ErrorCode::InvalidLiteral,
            path,
            "The number must be finite, and an integer must be within ±(2^53 − 1)",
        );
        return None;
    }
    Some(Expr::Literal(Literal::Number(value)))
}

/// A string, number, boolean or `null`; `None` when the value is an array or an object.
fn primitive_at(context: &mut Context, value: &Node, path: &str) -> Option<Option<Expr>> {
    match value {
        Node::Null => Some(Some(Expr::Literal(Literal::Null))),
        Node::Bool(flag) => Some(Some(Expr::Literal(Literal::Bool(*flag)))),
        Node::String(value) => {
            Some(string_at(context, value, path).map(|value| Expr::Literal(Literal::String(value))))
        }
        Node::Number(value) => Some(number_at(context, *value, path)),
        Node::Array(_) | Node::Object(_) | Node::Deep => None,
    }
}

fn temporal_at(context: &mut Context, value: &Object, key: &str, path: &str) -> Option<Expr> {
    shape(context, value, path, &[key], &[]);
    let raw = value.get(key);
    let Some(text) = raw.and_then(Node::as_text) else {
        context.invalid(
            &at(path, key),
            format!("Expected a string, found {}", describe(raw)),
        );
        return None;
    };
    let valid = match key {
        "date" => temporal::is_date(&text.value),
        "time" => temporal::is_time(&text.value),
        _ => temporal::is_timestamp(&text.value),
    };
    if !valid || text.lone_surrogate {
        context.add(
            ErrorCode::InvalidLiteral,
            &at(path, key),
            format!("{:?} is not a valid {key}", text.value),
        );
        return None;
    }
    Some(Expr::Temporal(text.value.clone()))
}

/// A value of inline data or of a literal position: a primitive or a date/time/timestamp.
pub(crate) fn literal_at(context: &mut Context, value: &Node, path: &str) -> Option<Expr> {
    if let Some(literal) = primitive_at(context, value, path) {
        return literal;
    }
    if let Some(object) = value.as_object() {
        let mut keys = object.keys();
        if let (Some(key @ ("date" | "time" | "timestamp")), None) = (keys.next(), keys.next()) {
            return temporal_at(context, object, key, path);
        }
    }
    context.invalid(path, "Expected a literal value");
    None
}

fn argument_at(
    context: &mut Context,
    definition: &Argument,
    value: &Node,
    path: &str,
) -> Option<Expr> {
    let name = definition.name;
    match definition.kind {
        "expr" => expression_at(context, value, path),
        "integer" => {
            let minimum = definition.min.unwrap_or(-number::MAX_SAFE_INTEGER);
            match value.as_number() {
                Some(number) if number::integer(number).is_some_and(|value| value >= minimum) => {
                    Some(Expr::Literal(Literal::Number(number)))
                }
                _ => {
                    context.add(
                        ErrorCode::InvalidArguments,
                        path,
                        format!("\"{name}\" must be an integer literal"),
                    );
                    None
                }
            }
        }
        "string" => match value.as_text() {
            Some(text) => {
                string_at(context, text, path).map(|value| Expr::Literal(Literal::String(value)))
            }
            None => {
                context.add(
                    ErrorCode::InvalidArguments,
                    path,
                    format!("\"{name}\" must be a string literal"),
                );
                None
            }
        },
        _ => {
            let values = enumeration(definition.values);
            match value.as_str() {
                Some(value) if values.contains(&value) => {
                    Some(if definition.emit == Some("bare") {
                        Expr::Bare(value.to_owned())
                    } else {
                        Expr::Literal(Literal::String(value.to_owned()))
                    })
                }
                _ => {
                    context.add(
                        ErrorCode::InvalidArguments,
                        path,
                        format!("\"{name}\" must be one of: {}", values.join(", ")),
                    );
                    None
                }
            }
        }
    }
}

/// The expression of a function, with its arguments in the order PRQL takes them.
fn assemble(definition: &'static Function, args: &[Expr]) -> Expr {
    let tokens = definition
        .emit
        .iter()
        .map(|token| {
            token
                .strip_prefix('$')
                .and_then(|index| index.parse::<usize>().ok())
                .and_then(|index| args.get(index).cloned())
                .unwrap_or_else(|| Expr::Bare((*token).to_owned()))
        })
        .collect();
    match (definition.form, args.first()) {
        ("const", _) => Expr::Constant(definition.prql),
        ("pipe", Some(subject)) => Expr::Pipe {
            prql: definition.prql,
            subject: Box::new(subject.clone()),
            args: tokens,
        },
        _ => Expr::Call {
            prql: definition.prql,
            args: tokens,
        },
    }
}

fn permitted(context: &mut Context, name: &str, path: &str) -> bool {
    match &context.settings.allowed_functions {
        Some(allowed) if !allowed.contains(name) => {
            context.add(
                ErrorCode::FunctionNotAllowed,
                path,
                format!("Function \"{name}\" is not allowed"),
            );
            false
        }
        _ => true,
    }
}

fn function_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    shape(context, value, path, &["fn", "args"], &[]);
    let Some(definition) = function(value.get("fn")) else {
        context.add(
            ErrorCode::UnknownFunction,
            &at(path, "fn"),
            format!(
                "Unknown function {}",
                value.get("fn").map_or_else(String::new, Node::show)
            ),
        );
        return None;
    };
    if !permitted(context, definition.name, &at(path, "fn")) {
        return None;
    }
    let raw = match value.get("args") {
        None => &[],
        Some(Node::Array(items)) => items.as_slice(),
        Some(_) => {
            context.invalid(&at(path, "args"), "Expected an array");
            return None;
        }
    };
    let expected = definition.args;
    let required = expected
        .iter()
        .filter(|argument| !argument.optional)
        .count();
    if raw.len() < required || raw.len() > expected.len() {
        let count = if required == expected.len() {
            required.to_string()
        } else {
            format!("{required} to {}", expected.len())
        };
        context.add(
            ErrorCode::InvalidArguments,
            path,
            format!(
                "\"{}\" takes {count} argument(s), found {}",
                definition.name,
                raw.len()
            ),
        );
        return None;
    }
    let args_path = at(path, "args");
    let args = expected
        .iter()
        .enumerate()
        .map(|(index, argument)| match raw.get(index) {
            Some(value) => argument_at(context, argument, value, &item(&args_path, index)),
            None => Some(Expr::Literal(argument.default.map_or(
                Literal::Null,
                // The defaults of the data tables are small integers.
                |default| Literal::Number(default as f64),
            ))),
        })
        .collect();
    complete(args).map(|args| assemble(definition, &args))
}

/// `{ "type": "sum", "field": ... }`: the aggregation shorthand of `aggregate` and `derive`.
pub(crate) fn aggregation_at(
    context: &mut Context,
    kind: Option<&Node>,
    operand: Option<Expr>,
    has_operand: bool,
    path: &str,
) -> Option<Expr> {
    let Some(definition) = function(kind).filter(|definition| definition.category == "aggregate")
    else {
        context.add(
            ErrorCode::UnknownFunction,
            &at(path, "type"),
            format!(
                "Unknown aggregation {}",
                kind.map_or_else(String::new, Node::show)
            ),
        );
        return None;
    };
    if !permitted(context, definition.name, &at(path, "type")) {
        return None;
    }
    if has_operand == definition.args.is_empty() {
        let rule = if has_operand {
            "does not take"
        } else {
            "needs"
        };
        context.add(
            ErrorCode::InvalidArguments,
            path,
            format!("\"{}\" {rule} \"field\" or \"expr\"", definition.name),
        );
        return None;
    }
    if has_operand && operand.is_none() {
        return None;
    }
    Some(assemble(definition, operand.as_slice()))
}

fn operator_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    if !shape(context, value, path, &["op", "args"], &["op", "args"]) {
        return None;
    }
    let name = value.get("op").and_then(Node::as_str);
    let Some(definition) = EXPRESSION_OPERATORS
        .iter()
        .find(|definition| Some(definition.op) == name)
    else {
        context.add(
            ErrorCode::UnknownOperator,
            &at(path, "op"),
            format!(
                "Unknown operator {}",
                value.get("op").map_or_else(String::new, Node::show)
            ),
        );
        return None;
    };
    let args_path = at(path, "args");
    let raw = list_at(context, value.get("args"), &args_path)?;
    if raw.len() < definition.min || definition.max.is_some_and(|max| raw.len() > max) {
        context.add(
            ErrorCode::InvalidArguments,
            path,
            format!(
                "Operator \"{}\" does not take {} argument(s)",
                definition.op,
                raw.len()
            ),
        );
        return None;
    }
    let args = raw
        .iter()
        .enumerate()
        .map(|(index, value)| expression_at(context, value, &item(&args_path, index)))
        .collect();
    Some(Expr::Operator {
        symbol: definition.prql,
        unary: definition.max == Some(1),
        args: complete(args)?,
    })
}

fn case_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    shape(context, value, path, &["case", "else"], &[]);
    let case_path = at(path, "case");
    let raw = list_at(context, value.get("case"), &case_path)?;
    let branches = raw
        .iter()
        .enumerate()
        .map(|(index, branch)| {
            let at_branch = item(&case_path, index);
            let Some(branch) = branch.as_object() else {
                context.invalid(
                    &at_branch,
                    format!("Expected an object, found {}", branch.describe()),
                );
                return None;
            };
            let keys = &["when", "then"];
            if !shape(context, branch, &at_branch, keys, keys) {
                return None;
            }
            let when = condition_at(context, branch.get("when")?, &at(&at_branch, "when"));
            let then = expression_at(context, branch.get("then")?, &at(&at_branch, "then"));
            Some((when?, then?))
        })
        .collect();
    let otherwise = value
        .get("else")
        .map(|otherwise| expression_at(context, otherwise, &at(path, "else")));
    let branches = complete(branches)?;
    Some(Expr::Case {
        branches,
        otherwise: match otherwise {
            None => None,
            Some(otherwise) => Some(Box::new(otherwise?)),
        },
    })
}

fn cast_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    if !shape(context, value, path, &["cast", "to"], &["cast", "to"]) {
        return None;
    }
    let expr = expression_at(context, value.get("cast")?, &at(path, "cast"));
    let to = value.get("to")?;
    let Some(to) = to.as_str().filter(|to| CAST_TYPES.contains(to)) else {
        context.invalid(&at(path, "to"), format!("Unknown type {}", to.show()));
        return None;
    };
    Some(Expr::Cast {
        expr: Box::new(expr?),
        to: to.to_owned(),
    })
}

fn concat_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    shape(context, value, path, &["concat"], &[]);
    let concat_path = at(path, "concat");
    let raw = list_at(context, value.get("concat"), &concat_path)?;
    let parts = raw
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let at_part = item(&concat_path, index);
            match part {
                Node::String(text) => string_at(context, text, &at_part).map(ConcatPart::Text),
                Node::Object(object) => {
                    if !shape(context, object, &at_part, &["field"], &["field"]) {
                        return None;
                    }
                    let at_field = at(&at_part, "field");
                    let column = column_at(context, object.get("field"), &at_field, "this")?;
                    if !column
                        .iter()
                        .all(|segment| identifier::is_interpolable(segment))
                    {
                        context.add(
                            ErrorCode::InvalidIdentifier,
                            &at_field,
                            "A column inside \"concat\" cannot contain \", { or }",
                        );
                        return None;
                    }
                    Some(ConcatPart::Column(column))
                }
                _ => {
                    context.invalid(&at_part, "Expected a string or { \"field\" }");
                    None
                }
            }
        })
        .collect();
    complete(parts).map(Expr::Concat)
}

fn interval_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    shape(context, value, path, &["interval"], &[]);
    let at_interval = at(path, "interval");
    let raw = value.get("interval");
    let Some(interval) = raw.and_then(Node::as_object) else {
        context.invalid(
            &at_interval,
            format!("Expected an object, found {}", describe(raw)),
        );
        return None;
    };
    let keys = &["value", "unit"];
    if !shape(context, interval, &at_interval, keys, keys) {
        return None;
    }
    let amount = interval
        .get("value")
        .and_then(Node::as_number)
        .and_then(number::integer);
    if amount.is_none() {
        context.invalid(&at(&at_interval, "value"), "Expected an integer");
    }
    let unit = interval
        .get("unit")
        .and_then(Node::as_str)
        .filter(|unit| INTERVAL_UNITS.contains(unit));
    if unit.is_none() {
        context.invalid(
            &at(&at_interval, "unit"),
            format!(
                "Unknown unit {}",
                interval.get("unit").map_or_else(String::new, Node::show)
            ),
        );
    }
    Some(Expr::Interval {
        value: amount?,
        unit: unit?.to_owned(),
    })
}

fn raw_at(context: &mut Context, value: &Object, path: &str) -> Option<Expr> {
    shape(context, value, path, &["prql"], &[]);
    if !context.settings.allow_raw_prql {
        context.add(ErrorCode::RawPrqlDisabled, path, "Raw PRQL is not enabled");
        return None;
    }
    match value.get("prql").and_then(Node::as_str) {
        Some(prql) if !prql.is_empty() => Some(Expr::Raw(prql.to_owned())),
        _ => {
            context.invalid(&at(path, "prql"), "Expected a non-empty string");
            None
        }
    }
}

pub(crate) fn expression_at(context: &mut Context, value: &Node, path: &str) -> Option<Expr> {
    if let Some(literal) = primitive_at(context, value, path) {
        return literal;
    }
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected an expression, found {}", value.describe()),
        );
        return None;
    };
    let mut kinds = EXPRESSION_KEYS.iter().filter(|key| object.has(key));
    let (Some(kind), None) = (kinds.next(), kinds.next()) else {
        let problem = if EXPRESSION_KEYS.iter().any(|key| object.has(key)) {
            "Ambiguous expression"
        } else {
            "Unknown expression"
        };
        context.invalid(
            path,
            format!(
                "{problem}: expected exactly one of {}",
                EXPRESSION_KEYS.join(", ")
            ),
        );
        return None;
    };
    match *kind {
        "field" => {
            shape(context, object, path, &["field"], &[]);
            column_at(context, object.get("field"), &at(path, "field"), "this").map(Expr::Column)
        }
        "date" | "time" | "timestamp" => temporal_at(context, object, kind, path),
        "interval" => interval_at(context, object, path),
        "op" => operator_at(context, object, path),
        "fn" => function_at(context, object, path),
        "case" => case_at(context, object, path),
        "cast" => cast_at(context, object, path),
        "concat" => concat_at(context, object, path),
        _ => raw_at(context, object, path),
    }
}

/// Joins conditions with `and` / `or`; a single condition stays as it is.
pub(crate) fn all(and: bool, mut items: Vec<Condition>) -> Condition {
    if items.len() == 1 {
        if let Some(only) = items.pop() {
            return only;
        }
    }
    if and {
        Condition::And(items)
    } else {
        Condition::Or(items)
    }
}

fn logical_at(context: &mut Context, value: &Object, key: &str, path: &str) -> Option<Condition> {
    shape(context, value, path, &[key], &[]);
    let key_path = at(path, key);
    let raw = list_at(context, value.get(key), &key_path)?;
    let items = raw
        .iter()
        .enumerate()
        .map(|(index, value)| condition_at(context, value, &item(&key_path, index)))
        .collect();
    complete(items).map(|items| all(key == "and", items))
}

fn comparison_at(context: &mut Context, value: &Object, path: &str) -> Option<Condition> {
    let keys = &["field", "expr", "operator", "value"];
    shape(context, value, path, keys, &[]);
    let left = match (value.get("field"), value.get("expr")) {
        (Some(field), None) => {
            column_at(context, Some(field), &at(path, "field"), "this").map(Expr::Column)
        }
        (None, Some(expr)) => expression_at(context, expr, &at(path, "expr")),
        _ => {
            context.invalid(path, "Expected exactly one of \"field\" and \"expr\"");
            return None;
        }
    };
    let name = value.get("operator").and_then(Node::as_str);
    let Some(definition) = COMPARISON_OPERATORS
        .iter()
        .find(|definition| Some(definition.operator) == name)
    else {
        context.add(
            ErrorCode::UnknownOperator,
            &at(path, "operator"),
            format!(
                "Unknown operator {}",
                value.get("operator").map_or_else(String::new, Node::show)
            ),
        );
        return None;
    };
    let operator = definition.operator;
    let at_value = at(path, "value");
    let mismatch = |context: &mut Context, message: &str, place: &str| {
        context.add(
            ErrorCode::InvalidOperatorValue,
            place,
            format!("Operator \"{operator}\" {message}"),
        );
        None
    };
    let operand = value.get("value");

    if definition.value == "none" {
        if operand.is_some() {
            return mismatch(context, "does not take a value", &at_value);
        }
        return Some(Condition::Compare {
            left: left?,
            symbol: if operator == "is_null" { "==" } else { "!=" },
            right: Expr::Literal(Literal::Null),
        });
    }
    let Some(operand) = operand else {
        return mismatch(context, "needs a value", path);
    };

    match definition.value {
        "expr" => {
            let right = expression_at(context, operand, &at_value);
            Some(Condition::Compare {
                left: left?,
                symbol: operator,
                right: right?,
            })
        }
        "list" => {
            let Some(raw) = operand.as_array().filter(|items| !items.is_empty()) else {
                return mismatch(context, "expects a non-empty list", &at_value);
            };
            let items = raw
                .iter()
                .enumerate()
                .map(|(index, value)| expression_at(context, value, &item(&at_value, index)))
                .collect();
            Some(Condition::In {
                left: left?,
                items: complete(items)?,
                negated: operator == "not_in",
            })
        }
        "range" => {
            let (min, max) = match operand.as_array() {
                Some([min, max]) if !(*min == Node::Null && *max == Node::Null) => (min, max),
                _ => {
                    let message = "expects [min, max], with at most one of them null";
                    return mismatch(context, message, &at_value);
                }
            };
            let mut bound = |value: &Node, index: usize| match value {
                Node::Null => Some(None),
                value => expression_at(context, value, &item(&at_value, index)).map(Some),
            };
            let (min, max) = (bound(min, 0), bound(max, 1));
            Some(Condition::Between {
                left: left?,
                min: min?,
                max: max?,
            })
        }
        _ => {
            let Some(text) = operand.as_text() else {
                return mismatch(context, "expects a string", &at_value);
            };
            let pattern = string_at(context, text, &at_value)?;
            let left = left?;
            if operator == "regex" {
                return Some(Condition::Compare {
                    left,
                    symbol: "~=",
                    right: Expr::Literal(Literal::String(pattern)),
                });
            }
            let (prql, insensitive) = text_operator(operator);
            Some(Condition::Text {
                left,
                prql,
                value: pattern,
                insensitive,
            })
        }
    }
}

pub(crate) fn condition_at(context: &mut Context, value: &Node, path: &str) -> Option<Condition> {
    let Some(object) = value.as_object() else {
        context.invalid(
            path,
            format!("Expected a condition, found {}", value.describe()),
        );
        return None;
    };
    if object.has("and") {
        return logical_at(context, object, "and", path);
    }
    if object.has("or") {
        return logical_at(context, object, "or", path);
    }
    if let Some(inner) = object.get("not") {
        shape(context, object, path, &["not"], &[]);
        return condition_at(context, inner, &at(path, "not"))
            .map(|inner| Condition::Not(Box::new(inner)));
    }
    if object.has("operator") {
        return comparison_at(context, object, path);
    }
    if let Some(expr) = object.get("expr") {
        shape(context, object, path, &["expr"], &[]);
        return expression_at(context, expr, &at(path, "expr")).map(Condition::Expr);
    }
    context.invalid(path, "Unknown condition");
    None
}

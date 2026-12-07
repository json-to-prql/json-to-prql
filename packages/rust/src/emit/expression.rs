//! Expressions and conditions as PRQL text.

use crate::ast::{ConcatPart, Condition, Expr, Literal};
use crate::utils::{identifier, number, text};

/// PRQL text plus whether it can stand next to an operator or a function name as it is.
struct Piece {
    text: String,
    atomic: bool,
    /// An `and` or an `or`: between parentheses inside another one.
    logical: bool,
}

fn atom(text: impl Into<String>) -> Piece {
    Piece {
        text: text.into(),
        atomic: true,
        logical: false,
    }
}

fn compound(text: impl Into<String>) -> Piece {
    Piece {
        text: text.into(),
        atomic: false,
        logical: false,
    }
}

fn wrap(piece: Piece) -> String {
    if piece.atomic {
        piece.text
    } else {
        format!("({})", piece.text)
    }
}

fn operands(args: &[Expr]) -> Vec<String> {
    args.iter().map(operand).collect()
}

fn piece(expr: &Expr) -> Piece {
    match expr {
        Expr::Literal(Literal::String(value)) => atom(text::quote(value)),
        Expr::Literal(Literal::Bool(value)) => atom(value.to_string()),
        Expr::Literal(Literal::Null) => atom("null"),
        Expr::Literal(Literal::Number(value)) => {
            let formatted = number::format(*value);
            Piece {
                atomic: !formatted.starts_with('-'),
                text: formatted,
                logical: false,
            }
        }
        Expr::Column(path) => atom(identifier::path(path)),
        Expr::Temporal(value) => atom(format!("@{value}")),
        Expr::Interval { value, unit } => Piece {
            text: format!("{value}{unit}"),
            atomic: *value >= 0,
            logical: false,
        },
        Expr::Bare(text) => atom(text.as_str()),
        Expr::Constant(prql) => atom(*prql),
        Expr::Operator {
            symbol,
            unary,
            args,
        } => {
            let operands = operands(args);
            compound(if *unary {
                format!("{symbol}{}", operands.concat())
            } else {
                operands.join(&format!(" {symbol} "))
            })
        }
        Expr::Pipe {
            prql,
            subject,
            args,
        } => {
            let mut parts = vec![operand(subject), String::from("|"), (*prql).to_owned()];
            parts.extend(operands(args));
            atom(format!("({})", parts.join(" ")))
        }
        Expr::Call { prql, args } => {
            let mut parts = vec![(*prql).to_owned()];
            parts.extend(operands(args));
            compound(parts.join(" "))
        }
        Expr::Cast { expr, to } => atom(format!("({} | as {to})", operand(expr))),
        Expr::Case {
            branches,
            otherwise,
        } => {
            let mut parts: Vec<String> = branches
                .iter()
                .map(|(when, then)| {
                    format!("{} => {}", emit_condition(when), emit_expression(then))
                })
                .collect();
            if let Some(otherwise) = otherwise {
                parts.push(format!("true => {}", emit_expression(otherwise)));
            }
            compound(format!("case [{}]", parts.join(", ")))
        }
        Expr::Concat(parts) => {
            let parts: String = parts
                .iter()
                .map(|part| match part {
                    ConcatPart::Text(value) => text::interpolation(value),
                    ConcatPart::Column(path) => format!("{{{}}}", identifier::path(path)),
                })
                .collect();
            atom(format!("f\"{parts}\""))
        }
        Expr::Raw(prql) => atom(format!("({prql})")),
    }
}

/// An expression as a whole value: `x = <here>`, a list item, a `case` result.
pub(crate) fn emit_expression(expr: &Expr) -> String {
    piece(expr).text
}

/// An expression as part of a larger one: parenthesized unless it is atomic.
pub(crate) fn operand(expr: &Expr) -> String {
    wrap(piece(expr))
}

fn logical(items: &[Condition], symbol: &str) -> Piece {
    let items: Vec<String> = items
        .iter()
        .map(|item| {
            let child = condition_piece(item);
            if child.logical || (matches!(item, Condition::Expr(_)) && !child.atomic) {
                format!("({})", child.text)
            } else {
                child.text
            }
        })
        .collect();
    Piece {
        text: items.join(&format!(" {symbol} ")),
        atomic: false,
        logical: true,
    }
}

fn condition_piece(condition: &Condition) -> Piece {
    match condition {
        Condition::Compare {
            left,
            symbol,
            right,
        } => compound(format!("{} {symbol} {}", operand(left), operand(right))),
        Condition::In {
            left,
            items,
            negated,
        } => {
            let items: Vec<String> = items.iter().map(emit_expression).collect();
            let list = format!("({} | in [{}])", operand(left), items.join(", "));
            atom(if *negated { format!("!{list}") } else { list })
        }
        Condition::Between { left, min, max } => {
            let bound = |bound: &Option<Expr>| bound.as_ref().map(operand).unwrap_or_default();
            atom(format!(
                "({} | in {}..{})",
                operand(left),
                bound(min),
                bound(max)
            ))
        }
        Condition::Text {
            left,
            prql,
            value,
            insensitive,
        } => {
            let value = text::quote(value);
            let left = operand(left);
            atom(if *insensitive {
                format!("({left} | text.lower | {prql} (text.lower {value}))")
            } else {
                format!("({left} | {prql} {value})")
            })
        }
        Condition::And(items) => logical(items, "&&"),
        Condition::Or(items) => logical(items, "||"),
        Condition::Not(item) => {
            let item = wrap(condition_piece(item));
            // `!!x` does not parse: a negation that is negated needs its own parentheses.
            atom(if item.starts_with('!') {
                format!("!({item})")
            } else {
                format!("!{item}")
            })
        }
        Condition::Expr(expr) => piece(expr),
    }
}

pub(crate) fn emit_condition(condition: &Condition) -> String {
    condition_piece(condition).text
}

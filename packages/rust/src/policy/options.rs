//! Reading the options given by the back end. A mistake in them is an [`OptionsError`].

use std::collections::BTreeSet;

use super::settings::{AllowedSource, DEFAULT_MAX_DEPTH, RequiredFilter, Settings, same_table};
use crate::errors::OptionsError;
use crate::generated::constants::FUNCTIONS;
use crate::json::{Node, Object};
use crate::parse::expression::condition_at;
use crate::parse::reader::Context;
use crate::utils::{identifier, number};

/// How deep the options may be nested. They hold conditions, which a document can nest 64 deep
/// by default; this leaves room for the keys around them.
pub(crate) const MAX_DEPTH: i64 = 128;

const OPTION_KEYS: &[&str] = &["target", "comments", "policy"];
const POLICY_KEYS: &[&str] = &[
    "allowed_sources",
    "required_filters",
    "allowed_functions",
    "max_take",
    "clamp_take",
    "default_take",
    "max_depth",
    "max_joins",
    "allow_raw_prql",
    "allow_inline_data",
    "allow_backslashes",
];

type Outcome<T> = Result<T, OptionsError>;

fn fail<T>(message: impl std::fmt::Display) -> Outcome<T> {
    Err(OptionsError::new(message))
}

fn known(value: &Object, allowed: &[&str], place: &str) -> Outcome<()> {
    match value.keys().find(|key| !allowed.contains(key)) {
        Some(key) => fail(format!("unknown key {key:?} in {place}")),
        None => Ok(()),
    }
}

fn flag(value: Option<&Node>, name: &str) -> Outcome<bool> {
    match value {
        None => Ok(false),
        Some(Node::Bool(flag)) => Ok(*flag),
        Some(_) => fail(format!("\"{name}\" must be a boolean")),
    }
}

fn integer(value: Option<&Node>, name: &str, minimum: i64) -> Outcome<Option<i64>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value.as_number().and_then(number::integer) {
        Some(value) if value >= minimum => Ok(Some(value)),
        _ => fail(format!(
            "\"{name}\" must be an integer of at least {minimum}"
        )),
    }
}

fn array<'n>(value: &'n Node, name: &str) -> Outcome<&'n [Node]> {
    match value.as_array() {
        Some(items) => Ok(items),
        None => fail(format!("\"{name}\" must be an array")),
    }
}

/// A valid identifier segment, or `None`.
fn segment(value: &Node) -> Option<String> {
    let text = value.as_text()?;
    (!text.lone_surrogate && identifier::is_valid(&text.value)).then(|| text.value.clone())
}

fn table(entry: &Node, place: &str) -> Outcome<Vec<String>> {
    let invalid = || fail(format!("{place} has an invalid table name"));
    if let Some(text) = entry.as_text() {
        let parts: Vec<&str> = text.value.split('.').collect();
        let valid = parts.iter().all(|part| identifier::is_valid(part));
        if text.lone_surrogate || parts.len() > 3 || !valid {
            return invalid();
        }
        return Ok(parts.into_iter().map(str::to_owned).collect());
    }
    let Some(object) = entry.as_object().filter(|object| object.has("table")) else {
        return fail(format!("{place} must name a table"));
    };
    if object.has("database") && !object.has("schema") {
        return fail(format!("{place}: \"database\" needs \"schema\""));
    }
    let parts: Option<Vec<String>> = ["database", "schema", "table"]
        .into_iter()
        .filter_map(|key| object.get(key))
        .map(segment)
        .collect();
    parts.map_or_else(invalid, Ok)
}

fn allowed_sources(value: &Node) -> Outcome<Vec<AllowedSource>> {
    let mut sources: Vec<AllowedSource> = Vec::new();
    for (index, entry) in array(value, "allowed_sources")?.iter().enumerate() {
        let place = format!("allowed_sources[{index}]");
        let path = table(entry, &place)?;
        if sources.iter().any(|other| same_table(&other.path, &path)) {
            return fail(format!("{place} repeats a table"));
        }
        let mut columns = None;
        if let Some(object) = entry.as_object() {
            known(object, &["table", "schema", "database", "columns"], &place)?;
            if let Some(raw) = object.get("columns") {
                let raw = array(raw, &format!("{place}.columns"))?;
                let names: Option<Vec<String>> = raw.iter().map(segment).collect();
                let names = names.filter(|names| {
                    let distinct: BTreeSet<&String> = names.iter().collect();
                    !names.is_empty() && distinct.len() == names.len()
                });
                let Some(names) = names else {
                    return fail(format!(
                        "{place}.columns must be a non-empty list of distinct column names"
                    ));
                };
                columns = Some(names);
            }
        }
        sources.push(AllowedSource { path, columns });
    }
    Ok(sources)
}

fn required_filters(value: &Node) -> Outcome<Vec<RequiredFilter>> {
    let trusted = Settings::trusted();
    let mut filters = Vec::new();
    for (index, entry) in array(value, "required_filters")?.iter().enumerate() {
        let place = format!("required_filters[{index}]");
        let path = table(entry, &place)?;
        let Some(object) = entry.as_object() else {
            return fail(format!(
                "{place} must be an object with \"table\" and \"filter\""
            ));
        };
        known(object, &["table", "schema", "database", "filter"], &place)?;
        let mut context = Context::new(&trusted);
        let condition = object
            .get("filter")
            .and_then(|filter| condition_at(&mut context, filter, ""));
        let problem = context.report.into_errors().into_iter().next();
        match (condition, problem) {
            (Some(condition), None) => filters.push(RequiredFilter { path, condition }),
            (_, Some(problem)) => {
                return fail(format!(
                    "{place}.filter is not a valid condition: {problem}"
                ));
            }
            (None, None) => return fail(format!("{place} needs a \"filter\"")),
        }
    }
    Ok(filters)
}

/// `sql.` followed by lowercase letters, such as `sql.postgres`.
fn is_target(value: &str) -> bool {
    value.strip_prefix("sql.").is_some_and(|dialect| {
        !dialect.is_empty() && dialect.bytes().all(|byte| byte.is_ascii_lowercase())
    })
}

/// Validates the options given by the back end.
pub(crate) fn read_options(options: Option<&Node>) -> Outcome<Settings> {
    let Some(options) = options else {
        return Ok(Settings::defaults());
    };
    let Some(options) = options.as_object() else {
        return fail("expected an object");
    };
    known(options, OPTION_KEYS, "options")?;
    let empty = Object::default();
    let policy = match options.get("policy") {
        None => &empty,
        Some(Node::Object(policy)) => policy,
        Some(_) => return fail("\"policy\" must be an object"),
    };
    known(policy, POLICY_KEYS, "policy")?;

    let target = match options.get("target") {
        None => None,
        Some(target) => match target.as_str().filter(|target| is_target(target)) {
            Some(target) => Some(target.to_owned()),
            None => return fail("\"target\" must look like \"sql.postgres\""),
        },
    };
    let allowed_functions = match policy.get("allowed_functions") {
        None => None,
        Some(raw) => {
            let mut names = BTreeSet::new();
            for name in array(raw, "allowed_functions")? {
                let known = name
                    .as_str()
                    .filter(|name| FUNCTIONS.iter().any(|function| function.name == *name));
                let Some(known) = known else {
                    return fail(format!(
                        "\"allowed_functions\" has an unknown function {}",
                        name.show()
                    ));
                };
                names.insert(known.to_owned());
            }
            Some(names)
        }
    };
    let sources = policy
        .get("allowed_sources")
        .map(allowed_sources)
        .transpose()?;
    let max_take = integer(policy.get("max_take"), "max_take", 1)?;
    let default_take = integer(policy.get("default_take"), "default_take", 1)?;
    let max_joins = integer(policy.get("max_joins"), "max_joins", 0)?;
    if let (Some(max_take), Some(default_take)) = (max_take, default_take) {
        if default_take > max_take {
            return fail("\"default_take\" cannot be larger than \"max_take\"");
        }
    }
    Ok(Settings {
        target,
        comments: flag(options.get("comments"), "comments")?,
        allowed_sources: sources,
        required_filters: match policy.get("required_filters") {
            None => Vec::new(),
            Some(filters) => required_filters(filters)?,
        },
        allowed_functions,
        max_take,
        clamp_take: flag(policy.get("clamp_take"), "clamp_take")?,
        default_take,
        max_depth: integer(policy.get("max_depth"), "max_depth", 1)?.unwrap_or(DEFAULT_MAX_DEPTH),
        max_joins,
        allow_raw_prql: flag(policy.get("allow_raw_prql"), "allow_raw_prql")?,
        allow_inline_data: flag(policy.get("allow_inline_data"), "allow_inline_data")?,
        allow_backslashes: flag(policy.get("allow_backslashes"), "allow_backslashes")?,
    })
}

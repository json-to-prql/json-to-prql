//! The back-end options after validation, in the shape the parser and the rewriter use.

use std::collections::BTreeSet;

use crate::ast::Condition;

pub(crate) const DEFAULT_MAX_DEPTH: i64 = 64;

pub(crate) struct AllowedSource {
    pub(crate) path: Vec<String>,
    pub(crate) columns: Option<Vec<String>>,
}

pub(crate) struct RequiredFilter {
    pub(crate) path: Vec<String>,
    pub(crate) condition: Condition,
}

pub(crate) struct Settings {
    pub(crate) target: Option<String>,
    pub(crate) comments: bool,
    pub(crate) allowed_sources: Option<Vec<AllowedSource>>,
    pub(crate) required_filters: Vec<RequiredFilter>,
    pub(crate) allowed_functions: Option<BTreeSet<String>>,
    pub(crate) max_take: Option<i64>,
    pub(crate) clamp_take: bool,
    pub(crate) default_take: Option<i64>,
    pub(crate) max_depth: i64,
    pub(crate) max_joins: Option<i64>,
    pub(crate) allow_raw_prql: bool,
    pub(crate) allow_inline_data: bool,
    pub(crate) allow_backslashes: bool,
}

impl Settings {
    /// Used to read the conditions of the policy itself, which the back end wrote and trusts.
    pub(crate) fn trusted() -> Self {
        Self {
            target: None,
            comments: false,
            allowed_sources: None,
            required_filters: Vec::new(),
            allowed_functions: None,
            max_take: None,
            clamp_take: false,
            default_take: None,
            max_depth: DEFAULT_MAX_DEPTH,
            max_joins: None,
            allow_raw_prql: true,
            allow_inline_data: true,
            allow_backslashes: true,
        }
    }

    /// What applies when the back end gives no options.
    pub(crate) fn defaults() -> Self {
        Self {
            allow_raw_prql: false,
            allow_inline_data: false,
            allow_backslashes: false,
            ..Self::trusted()
        }
    }
}

/// Tables are compared segment by segment and exactly.
pub(crate) fn same_table(a: &[String], b: &[String]) -> bool {
    a == b
}

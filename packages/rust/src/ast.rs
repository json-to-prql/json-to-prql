//! The internal representation between validation and emission. Not part of the public API.

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
}

/// One part of a `concat`: literal text, or the segments of a column.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ConcatPart {
    Text(String),
    Column(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expr {
    Literal(Literal),
    Column(Vec<String>),
    Temporal(String),
    Interval {
        value: i64,
        unit: String,
    },
    Operator {
        symbol: &'static str,
        unary: bool,
        args: Vec<Expr>,
    },
    Pipe {
        prql: &'static str,
        subject: Box<Expr>,
        args: Vec<Expr>,
    },
    Call {
        prql: &'static str,
        args: Vec<Expr>,
    },
    Constant(&'static str),
    Bare(String),
    Case {
        branches: Vec<(Condition, Expr)>,
        otherwise: Option<Box<Expr>>,
    },
    Cast {
        expr: Box<Expr>,
        to: String,
    },
    Concat(Vec<ConcatPart>),
    Raw(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Condition {
    Compare {
        left: Expr,
        symbol: &'static str,
        right: Expr,
    },
    In {
        left: Expr,
        items: Vec<Expr>,
        negated: bool,
    },
    Between {
        left: Expr,
        min: Option<Expr>,
        max: Option<Expr>,
    },
    Text {
        left: Expr,
        prql: &'static str,
        value: String,
        insensitive: bool,
    },
    And(Vec<Condition>),
    Or(Vec<Condition>),
    Not(Box<Condition>),
    Expr(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    Table {
        path: Vec<String>,
        alias: Option<String>,
    },
    Ref {
        name: String,
        alias: Option<String>,
    },
    Data {
        columns: Vec<String>,
        rows: Vec<Vec<Expr>>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Query {
    pub(crate) source: Source,
    pub(crate) transforms: Vec<Transform>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Relation {
    Source(Source),
    Query(Query),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Column {
    pub(crate) expr: Expr,
    pub(crate) alias: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Frame {
    None,
    Rows {
        preceding: Option<i64>,
        following: Option<i64>,
    },
    Range {
        preceding: Option<i64>,
        following: Option<i64>,
    },
    Expanding,
    Rolling(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SortItem {
    pub(crate) expr: Expr,
    pub(crate) descending: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum JoinOn {
    Using(Vec<String>),
    Condition(Condition),
}

/// The transforms that are a list of items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListKind {
    Select,
    Derive,
    Aggregate,
}

impl ListKind {
    pub(crate) fn key(self) -> &'static str {
        match self {
            ListKind::Select => "select",
            ListKind::Derive => "derive",
            ListKind::Aggregate => "aggregate",
        }
    }
}

/// The set operations that take a relation and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetKind {
    Union,
    Intersect,
    Remove,
}

impl SetKind {
    pub(crate) fn key(self) -> &'static str {
        match self {
            SetKind::Union => "union",
            SetKind::Intersect => "intersect",
            SetKind::Remove => "remove",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Transform {
    List {
        kind: ListKind,
        items: Vec<Column>,
    },
    Filter(Condition),
    Sort(Vec<SortItem>),
    Take {
        take: i64,
        offset: i64,
    },
    Group {
        by: Vec<Column>,
        pipeline: Vec<Transform>,
    },
    Join {
        relation: Relation,
        alias: Option<String>,
        side: String,
        on: JoinOn,
    },
    Window {
        frame: Frame,
        pipeline: Vec<Transform>,
    },
    Append {
        relation: Relation,
        by_name: bool,
    },
    Set {
        kind: SetKind,
        relation: Relation,
    },
    /// `None` for whole rows.
    Distinct(Option<Vec<Vec<String>>>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Let {
    pub(crate) name: String,
    pub(crate) query: Query,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Document {
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) lets: Vec<Let>,
    pub(crate) query: Query,
}

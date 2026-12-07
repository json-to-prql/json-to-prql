# json-to-prql

Turn a JSON query document into [PRQL](https://prql-lang.org).

Your front end builds a query as plain JSON. Your back end validates it, applies your rules and
gets PRQL text, which the official [`prqlc`](https://crates.io/crates/prqlc) crate compiles to the
SQL dialect of your database.

- A small, documented JSON format ([spec](https://github.com/json-to-prql/json-to-prql/tree/main/spec)).
- Every error at once, with a stable `code` and a JSON Pointer `path` for the front end.
- A back-end **policy**: allowed tables and columns, mandatory filters, limits.
- One dependency, `serde_json`, and no `unsafe` code. This crate never produces SQL.

> This is version 0.x: the format may still change.

## Install

```sh
cargo add json-to-prql serde_json prqlc
```

Rust 1.85 or later.

## Use

```rust
use json_to_prql::to_prql;
use prqlc::sql::Dialect;
use prqlc::{Options, Target};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let document = json!({
        "source": "employees",
        "transforms": [
            { "filter": { "field": "country", "operator": "==", "value": "BR" } },
            {
                "group": ["department"],
                "aggregate": [{ "alias": "avg_salary", "type": "average", "field": "salary" }]
            },
            { "sort": ["-avg_salary"] },
            { "take": 10 }
        ]
    });
    let prql = to_prql(&document, None)?;

    let options = Options::default()
        .with_target(Target::Sql(Some(Dialect::Postgres)))
        .no_signature();
    let sql = prqlc::compile(&prql, &options)?;
    println!("{sql}");
    Ok(())
}
```

The document above, as JSON, and the PRQL it produces:

```json
{
  "source": "employees",
  "transforms": [
    { "filter": { "field": "country", "operator": "==", "value": "BR" } },
    {
      "group": ["department"],
      "aggregate": [{ "alias": "avg_salary", "type": "average", "field": "salary" }]
    },
    { "sort": ["-avg_salary"] },
    { "take": 10 }
  ]
}
```
```prql
from employees
filter this.country == "BR"
group {this.department} (aggregate {avg_salary = average this.salary})
sort {-this.avg_salary}
take 10
```

## API

### `to_prql(input, options) -> Result<String, Error>`

Returns the PRQL text for a decoded document, a `&serde_json::Value`. `options` is
`Option<&serde_json::Value>`. The error is `Error::InvalidDocument(errors)` when the document is
invalid and `Error::InvalidOptions(error)` when the options you wrote are malformed.

### `to_prql_str(input, options) -> Result<String, Error>`

The same for JSON text: pass the request body as it arrived. `options` is JSON text too
(`Some(&options.to_string())` for options built with `json!`). Text that is not JSON is the single
error `invalid_document` at the path `""`.

Both functions give the same result for the same document. Numbers are IEEE 754 doubles: `1` and
`1.0` are the same number, and an integer outside ±(2^53 − 1) is reported as `invalid_literal`
instead of being rounded. Send larger identifiers as strings.

### `validate(input, options) -> Result<Vec<ValidationError>, OptionsError>`

Returns every problem, sorted by path and then by code. An empty list means the document is valid.
`validate_str` does the same for JSON text.

```rust
use json_to_prql::validate;
use serde_json::json;

let errors = validate(
    &json!({
        "source": "employees",
        "transforms": [
            { "take": 0 },
            { "filter": { "field": "a", "operator": "like", "value": "x" } }
        ]
    }),
    None,
)?;
// [
//   ValidationError { code: InvalidDocument, path: "/transforms/0/take", message: "Expected an integer of at least 1" },
//   ValidationError { code: UnknownOperator, path: "/transforms/1/filter/operator", message: "Unknown operator \"like\"" },
// ]
```

A `ValidationError` has `code`, `path` and `message`. `code` is an `ErrorCode`; `code.as_str()` is
the text that is stable and identical in every json-to-prql library (`invalid_document`,
`unknown_operator`, ...). `message` is English text for developers. Map `code` to your own messages
in the front end.

### Errors

```rust
use json_to_prql::{Error, ValidationError, to_prql_str};
use serde_json::Value;

match to_prql_str(&body, None) {
    Ok(prql) => run(&prql),
    Err(Error::InvalidDocument(errors)) => {
        let problems: Vec<Value> = errors.iter().map(ValidationError::to_json).collect();
        bad_request(Value::Array(problems))
    }
    Err(error) => server_error(error.to_string()),
}
```

`Error::InvalidOptions` carries an `OptionsError`: the `options` you wrote are malformed. It is a
bug in the calling code, not in the document. `Error` and `OptionsError` implement
`std::error::Error`.

## Options and policy

Options come from your code, never from the document.

```rust
let options = json!({
    "target": "sql.postgres", // adds the header `prql target:sql.postgres`
    "comments": true,         // writes the document's name and description as comments
    "policy": {
        "allowed_sources": [
            { "table": "employees", "columns": ["id", "name", "department_id"] },
            { "table": "departments", "columns": ["id", "title"] }
        ],
        "required_filters": [
            {
                "table": "employees",
                "filter": { "field": "tenant_id", "operator": "==", "value": tenant_id }
            }
        ],
        "max_take": 1000,
        "default_take": 100,
        "max_joins": 3
    }
});
let prql = to_prql(&document, Some(&options))?;
```

With that policy and `tenant_id = 42`, a document only reaches what you allow:

<!-- options: {"target":"sql.postgres","policy":{"allowed_sources":[{"table":"employees","columns":["id","name","department_id"]},{"table":"departments","columns":["id","title"]}],"required_filters":[{"table":"employees","filter":{"field":"tenant_id","operator":"==","value":42}}],"max_take":1000,"default_take":100,"max_joins":3}} -->
```json
{
  "source": "employees",
  "transforms": [
    { "join": "departments", "on": [{ "left": "department_id", "right": "id" }] },
    { "select": ["employees.name", "departments.title"] }
  ]
}
```
```prql
prql target:sql.postgres

from employees
filter this.tenant_id == 42
select {this.id, this.name, this.department_id}
join departments = (
  from departments
  select {this.id, this.title}
) (this.department_id == that.id)
select {employees.name, departments.title}
take 100
```

| Policy key               | Effect                                                                                                                                            |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `allowed_sources`        | Tables a document may read. With `columns`, only those columns exist for the document                                                             |
| `required_filters`       | Conditions added right after every occurrence of a table: root, joins, subqueries, `let`, set operations                                          |
| `allowed_functions`      | Functions and aggregation types a document may use                                                                                                |
| `max_take`, `clamp_take` | Largest `take`. By default a larger one is an error; `clamp_take: true` lowers it instead                                                         |
| `default_take`           | `take` added to the main pipeline when its result is not already limited by one                                                                   |
| `max_depth`              | Deepest JSON nesting accepted (default 64)                                                                                                        |
| `max_joins`              | Largest number of joins in the whole document                                                                                                     |
| `allow_raw_prql`         | Accepts `{ "prql": "..." }` expressions. Off by default                                                                                           |
| `allow_inline_data`      | Accepts `records` and `columns`/`data` sources. Off by default                                                                                    |
| `allow_backslashes`      | Accepts strings with a backslash. Off by default: enable it only if your SQL dialect does not treat a backslash as an escape character in strings |

Things to know:

- **Columns are enforced by `prqlc`, not by this crate.** The library adds a `select` with the
  allowed columns after the table; from then on `prqlc` rejects any other column and `SELECT *`
  returns only the allowed ones. A document that uses a hidden column produces PRQL that fails to
  compile.
- **Tables are matched exactly.** A policy for `public.employees` does not cover `employees`.
  List the spelling you want in `allowed_sources` and the other one is rejected.
- **`allow_raw_prql` removes every guarantee.** Raw PRQL can name any table.
- **`null` is a value.** Leave a key out of the options instead of setting it to `null`.
- **`max_depth` also bounds the recursion of the library.** Input nested deeper is reported as
  `depth_exceeded` without being read, however deep it is; keep the limit small.
- The policy limits what a document can express. Keep your database permissions.

The full rules are in the [spec](https://github.com/json-to-prql/json-to-prql/blob/main/spec/v1/validation.md).

## License

MIT

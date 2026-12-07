# Validation, errors and policy

## What is validated

Always:

- the shape of the document, as in [`schema.json`](schema.json);
- that each transform is allowed where it is used;
- operators, functions and their arguments;
- that `ref` names an earlier `let`, and that names and aliases are unique;
- identifiers and literals ([generation](generation.md));
- the nesting depth of the JSON.

A library **does not know the columns of the database**. A column that does not exist, or a type
mismatch, is reported later by `prqlc` or by the database.

Libraries have no runtime dependencies, so **each one validates by hand**; the JSON Schema is the
reference for the shape and the source of the generated types. The error fixtures keep the two in
step: a document whose only problems have a structural code must be rejected by the schema too.

## Errors

Validation reports **every** error, not only the first. Each one is:

```json
{ "code": "invalid_operator_value", "path": "/transforms/0/filter/value", "message": "..." }
```

- `code` is one of the list below, identical in every library.
- `path` is a JSON Pointer (RFC 6901) to the offending node; `""` is the document itself.
- `message` is in English and free: it may differ between libraries. Front ends map `code`.

### Rules that make the list identical everywhere

1. **Order**: errors are sorted by `path`, then by `code`, comparing strings by Unicode code point.
   (So `/transforms/10` comes before `/transforms/2`.)
2. **No duplicates**: at most one error per `(path, code)`.
3. **No cascade**: when a node is rejected as a whole, nothing inside it is validated. This applies
   to a node of the wrong JSON type, an unknown or ambiguous transform, a transform that is not
   allowed where it is, an unknown or ambiguous expression or condition, an unknown operator or
   function, and inline data or raw PRQL that is disabled.
4. **Unknown keys do not stop validation**: each unknown key is reported at its own path, and the
   known keys of the object are still validated. A missing required key is reported at the object.
5. **`null` is a value**: a key set to `null` is present, not absent. Where `null` is not accepted
   (for example `side`, `by`, `direction`, `offset` or `args`), it is a node of the wrong JSON type.
6. **Depth first**: if any node is nested deeper than `max_depth`, only `depth_exceeded` errors are
   reported (one per shallowest offending node) and nothing else is validated.

### Codes

| Code                         | Meaning                                                                                                                                                                             | Reported at                                                        |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| `invalid_document`           | Wrong JSON type, missing or unknown key, value out of range, text that is not JSON                                                                                                  | the node, or the unknown key                                       |
| `unknown_transform`          | No known principal key                                                                                                                                                              | the transform                                                      |
| `ambiguous_transform`        | More than one principal key                                                                                                                                                         | the transform                                                      |
| `transform_not_allowed_here` | Transform used in a pipeline that does not accept it                                                                                                                                | the transform                                                      |
| `invalid_identifier`         | A name that cannot be written safely                                                                                                                                                | the name                                                           |
| `unknown_operator`           | Unknown `operator` or `op`                                                                                                                                                          | the `operator` / `op` key                                          |
| `invalid_operator_value`     | `value` does not fit the operator                                                                                                                                                   | `value`, or the condition when it is missing                       |
| `unknown_function`           | Unknown `fn` or aggregation `type`                                                                                                                                                  | the `fn` / `type` key                                              |
| `invalid_arguments`          | Wrong number or kind of arguments                                                                                                                                                   | the expression or item; the argument when one is of the wrong kind |
| `unknown_ref`                | `ref` does not name an earlier `let`                                                                                                                                                | the `ref` key                                                      |
| `duplicate_name`             | Repeated `let` name or relation alias; a table named like a `let`                                                                                                                   | the second name                                                    |
| `duplicate_column_name`      | Two items of a list produce the same column; an aggregation named like a group key                                                                                                  | the second item                                                    |
| `table_name_conflict`        | Table without schema, or `let`, named like the standard library                                                                                                                     | the source, or the `name`                                          |
| `invalid_literal`            | Malformed date, time or timestamp; number that cannot be represented; lone surrogate; backslash that is not enabled; two single quotes in a row, or a backslash with a single quote | the literal                                                        |
| `source_not_allowed`         | Policy: table not in `allowed_sources`                                                                                                                                              | the source                                                         |
| `function_not_allowed`       | Policy: function not in `allowed_functions`                                                                                                                                         | the `fn` / `type` key                                              |
| `take_exceeds_limit`         | Policy: `take` above `max_take`                                                                                                                                                     | the `take` key                                                     |
| `depth_exceeded`             | JSON nested deeper than `max_depth`                                                                                                                                                 | the node                                                           |
| `joins_exceeded`             | Policy: more `join` transforms than `max_joins`                                                                                                                                     | `""`                                                               |
| `raw_prql_disabled`          | `{ "prql" }` without `allow_raw_prql`                                                                                                                                               | the expression                                                     |
| `inline_data_disabled`       | Inline data without `allow_inline_data`                                                                                                                                             | the source                                                         |

The list as data, with the structural flag: [`data/error-codes.json`](data/error-codes.json).

## Options

Options come from the **back end**, never from the document. Their shape is
[`policy.schema.json`](policy.schema.json). Malformed options are a programming error: the library
fails loudly (an exception or the equivalent), and does not report them as document errors.

| Option     | Effect                                                                                 |
| ---------- | -------------------------------------------------------------------------------------- |
| `target`   | Adds the header `prql target:<value>`; must match `^sql\.[a-z]+$`                      |
| `comments` | Writes `name` and `description` as comments (see [generation](generation.md#comments)) |
| `policy`   | The limits below                                                                       |

## Policy

| Key                 | Default   | Effect                                                                                                   |
| ------------------- | --------- | -------------------------------------------------------------------------------------------------------- |
| `allowed_sources`   | any table | Tables a document may read, optionally with the columns of each                                          |
| `required_filters`  | none      | Conditions added after every occurrence of a table                                                       |
| `allowed_functions` | all       | Functions and aggregation types a document may use                                                       |
| `max_take`          | none      | Largest `take`; above it is `take_exceeds_limit`                                                         |
| `clamp_take`        | `false`   | With `max_take`: lowers the `take` to the limit instead of failing                                       |
| `default_take`      | none      | `take` appended to the main pipeline when its result is not already limited (see below)                  |
| `max_depth`         | `64`      | Deepest JSON nesting accepted (the document is depth 0, each array or object inside adds 1)              |
| `max_joins`         | none      | Largest number of `join` transforms in the whole document                                                |
| `allow_raw_prql`    | `false`   | Accepts `{ "prql": ... }`                                                                                |
| `allow_inline_data` | `false`   | Accepts `records` and `columns`/`data`                                                                   |
| `allow_backslashes` | `false`   | Accepts strings that contain a backslash (see [generation](generation.md#backslashes-and-single-quotes)) |

`max_take` applies to every `take`, nested ones included, and looks at `take`, not at `offset`.
`default_take` cannot be larger than `max_take`.

The result of the main pipeline is limited when one of its top-level transforms is a `take` and no
`join`, `append` or `union` comes after it (these can add rows again). Otherwise `default_take` is
appended as the last transform.

`allowed_functions` covers `fn` and aggregation `type`. Operators of conditions and expressions
(`contains`, `regex`, `+`, ...) are always available.

A table may appear only once in `allowed_sources`; a repeated table is a malformed option.

### Tables

An entry of `allowed_sources` is a table name (`"public.orders"`) or
`{ "table", "schema"?, "database"?, "columns"? }`. An entry of `required_filters` is
`{ "table", "schema"?, "database"?, "filter": Condition }`.

Tables are compared **segment by segment and exactly**: `"public.employees"` and
`{ "table": "employees", "schema": "public" }` are the same table, and `"employees"` is a different
one. A policy written for `public.employees` does not apply to `employees`; use `allowed_sources`
to make sure only the spelling you guard can be used.

`ref` sources are never checked against `allowed_sources`: the tables inside the `let` are.

### How guards are applied

The policy puts **guards** right after every occurrence of a table that has any: first one
`filter` per required filter, in the order of the policy, then a `select` with the allowed columns.

- When the table is the source of a pipeline (main, `let` or subquery), the guards are the first
  transforms of that pipeline.
- When the table is given directly to `join` or to a set operation, it becomes a subquery that
  holds the guards. In a `join` without `alias`, the table name becomes the alias, so the rest of
  the document keeps referring to it the same way.

<!-- options: {"policy":{"allowed_sources":[{"table":"employees","columns":["id","name","department_id"]},{"table":"departments","columns":["id","title"]}],"required_filters":[{"table":"employees","filter":{"field":"tenant_id","operator":"==","value":42}}]}} -->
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
from employees
filter this.tenant_id == 42
select {this.id, this.name, this.department_id}
join departments = (
  from departments
  select {this.id, this.title}
) (this.department_id == that.id)
select {employees.name, departments.title}
```

(Policy of the example: `employees` exposes `id`, `name`, `department_id` and requires
`tenant_id == 42`; `departments` exposes `id`, `title`.)

### Why columns are enforced with a `select`

A library cannot check column names: it does not resolve them (after a `derive`, a `select` or a
`join` it does not know which columns exist). And checking names would not be enough: a document
without `select` compiles to `SELECT *` and returns every column.

With the injected `select`, **`prqlc` enforces the rule**: it now knows the columns of the table,
`SELECT *` returns only the allowed ones, and any reference to another column fails to compile
(`Unknown name`). Required filters come before the `select`, so they may use columns that are not
exposed (`tenant_id` above).

The cost: an attempt to use a hidden column is reported by `prqlc`, without a JSON path.

### Limits of the policy

- With `allow_raw_prql`, no guarantee holds: raw PRQL can name any table.
- A required filter protects the tables named in the policy, spelled as in the policy.
- The policy bounds what a document can express. It is not a replacement for database permissions.

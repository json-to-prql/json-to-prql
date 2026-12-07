# The document

A document is a JSON object that describes one query: where the rows come from (`source`) and what
happens to them (`transforms`), in order.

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

## Conventions

1. Keys and enumerated values are **snake_case**.
2. **A transform is an object identified by its principal key**: the name of the transform
   (`filter`, `select`, ...). The other keys of the object modify that transform. Unknown keys are
   errors, everywhere.
3. **Where a column is expected, a string is a column name**: `"select": ["id", "name"]`.
4. **Where a value is expected, a JSON primitive is a literal**: `"value": "active"` is the string
   `active`. To refer to a column in a value position, write `{ "field": "other_column" }`.
5. **A dot separates a relation from its column**: `"d.name"` is column `name` of relation `d`.
   A column name that contains a dot cannot be written; a _table_ name can (see Sources).
6. **Aliases** are always in the key `alias`.
7. **Nested pipelines** are always in the key `transforms`.
8. **Order is always carried by arrays**, never by object keys.

## Root

| Key                   | Required | Description                                                 |
| --------------------- | -------- | ----------------------------------------------------------- |
| `version`             | no       | Major version of the spec. Only `"1"` is valid              |
| `name`, `description` | no       | Free text. Ignored, unless the `comments` option is on      |
| `let`                 | no       | Named relations, usable as sources through `{ "ref": ... }` |
| `source`              | **yes**  | Where the rows come from                                    |
| `transforms`          | no       | The pipeline. Defaults to `[]`                              |

### `let`

Each item is `{ "name", "source", "transforms"? }`. It becomes a PRQL `let` (a CTE in SQL).

```json
{
  "let": [
    {
      "name": "high_earners",
      "source": "employees",
      "transforms": [{ "filter": { "field": "salary", "operator": ">", "value": 10000 } }]
    }
  ],
  "source": { "ref": "high_earners" }
}
```
```prql
let high_earners = (
  from employees
  filter this.salary > 10000
)

from high_earners
```

- Names are unique (`duplicate_name`).
- A name of the PRQL standard library cannot be used (`table_name_conflict`, see
  [generation](generation.md#tables)).
- A `let` may `ref` only the ones **before** it in the list. The main query may `ref` any.

### Query

Wherever a transform receives another relation (`join`, `append`, ...), it can be a source or a
**query**: `{ "source": <Source>, "transforms": [ ... ] }`, the same shape as the root.

## Sources

| JSON                                                         | PRQL                            |
| ------------------------------------------------------------ | ------------------------------- |
| `"employees"`                                                | `from employees`                |
| `"public.employees"`                                         | `from public.employees`         |
| `"dw.sales.orders"`                                          | `from dw.sales.orders`          |
| `{ "table": "employees", "schema": "public", "alias": "e" }` | `from e = public.employees`     |
| `{ "table": "orders", "schema": "sales", "database": "dw" }` | `from dw.sales.orders`          |
| `{ "ref": "high_earners", "alias": "h" }`                    | `from h = high_earners`         |
| `{ "records": [{ "id": 1, "name": "Ana" }] }`                | `from [{id = 1, name = "Ana"}]` |
| `{ "columns": ["id", "name"], "data": [[1, "Ana"]] }`        | `from [{id = 1, name = "Ana"}]` |

- A string is split on dots into one to three segments: `[database.][schema.]table`.
- In the object form each key is one segment, so `{ "table": "v1.events", "schema": "raw" }` is the
  table `` raw.`v1.events` ``. `database` needs `schema`.
- A string or `table` **never** refers to a `let`. A table without schema that has the name of a
  `let` of the document is an error (`duplicate_name`): use `{ "ref": ... }`.
- `ref` must name a visible `let` (`unknown_ref`).
- `alias` is accepted on `table` and `ref` when they are the source of a pipeline. A relation given
  to `join` takes its alias from the `join` transform instead; set operations take none.

### Inline data

`records` and `columns`/`data` are rejected unless the back end enables `allow_inline_data`
(`inline_data_disabled`).

- `records`: at least one record; every record has the same, non-empty set of keys. **The columns
  are emitted sorted by Unicode code point of their names**, because object keys have no portable
  order. Use `columns`/`data` to choose the order.
- `columns`/`data`: column names are distinct; every row has exactly one value per column.
- Values are literals: string, number, boolean, `null`, or `{ "date" }`, `{ "time" }`,
  `{ "timestamp" }` (see [expressions](expressions.md#literals)).

## Transforms

| Principal key | Allowed in          | PRQL                             |
| ------------- | ------------------- | -------------------------------- |
| `select`      | root, group         | `select`                         |
| `derive`      | root, group, window | `derive`                         |
| `filter`      | root                | `filter`                         |
| `sort`        | root, group, window | `sort`                           |
| `take`        | root, group         | `take`                           |
| `group`       | root                | `group`                          |
| `aggregate`   | root, group         | `aggregate`                      |
| `join`        | root                | `join`                           |
| `window`      | root, group         | `window`                         |
| `append`      | root                | `append`                         |
| `union`       | root                | `append` + `group this (take 1)` |
| `intersect`   | root                | `intersect`                      |
| `remove`      | root                | `remove`                         |
| `distinct`    | root                | `group ... (take 1)`             |

"Root" is any full pipeline: the main one, a `let` and a subquery. A transform used elsewhere is an
error (`transform_not_allowed_here`). An object with no principal key is `unknown_transform`; with
more than one, `ambiguous_transform`. `group` may carry `aggregate` as a modifier (see below), which
is not ambiguous.

### `select`

A non-empty list. Each item is a column name, `{ "field", "alias"? }` or `{ "expr", "alias" }`.

```json
{
  "source": "employees",
  "transforms": [
    {
      "select": [
        "id",
        { "field": "salary", "alias": "wage" },
        { "expr": { "op": "*", "args": [{ "field": "salary" }, 12] }, "alias": "yearly" }
      ]
    }
  ]
}
```
```prql
from employees
select {this.id, wage = this.salary, yearly = this.salary * 12}
```

Two items that produce the same column name (the alias, or the last segment of the column) are an
error (`duplicate_column_name`): PRQL would silently rename one of them. The same rule applies to
the lists of `derive`, `aggregate` and `group`.

There is no "all columns except" form: `prqlc` 0.13.14 ignores `select !{...}` silently when it
does not know the columns of the table.

### `derive`

A non-empty list of `{ "alias", "field" }`, `{ "alias", "expr" }` or an aggregation
`{ "alias", "type", "field" | "expr" }` (see `aggregate`). `alias` is required. An aggregation in
`derive` is a window function: over the group inside `group`, over the frame inside `window`, over
all rows at the root.

```json
{
  "source": "employees",
  "transforms": [
    {
      "derive": [
        {
          "alias": "gross",
          "expr": { "op": "+", "args": [{ "field": "salary" }, { "field": "bonus" }] }
        },
        { "alias": "company_total", "type": "sum", "field": "salary" }
      ]
    }
  ]
}
```
```prql
from employees
derive {gross = this.salary + this.bonus, company_total = sum this.salary}
```

### `filter`

One [condition](expressions.md#conditions), or a non-empty list of conditions joined by `and`.

```json
{
  "source": "employees",
  "transforms": [
    {
      "filter": [
        { "field": "age", "operator": ">=", "value": 18 },
        {
          "or": [
            { "field": "country", "operator": "==", "value": "BR" },
            { "field": "country", "operator": "==", "value": "PT" }
          ]
        }
      ]
    }
  ]
}
```
```prql
from employees
filter this.age >= 18 && (this.country == "BR" || this.country == "PT")
```

`filter` is not allowed inside `group`: `prqlc` compiles it as a plain `WHERE` that ignores the
group. A `filter` _after_ a `group` with `aggregate` becomes `HAVING`.

### `sort`

A non-empty list. Each item is a string (`"col"` or `"+col"` ascending, `"-col"` descending),
`{ "field", "direction"? }` or `{ "expr", "direction"? }`. `direction` is `asc` (default) or `desc`.

```json
{
  "source": "employees",
  "transforms": [{ "sort": ["-created_at", { "field": "name", "direction": "asc" }] }]
}
```
```prql
from employees
sort {-this.created_at, this.name}
```

### `take`

`take` is an integer of at least 1 (PRQL rejects `take 0`). `offset` is an integer of at least 0
and defaults to 0. With an offset, the PRQL range is 1-based and inclusive:
`offset + 1 .. offset + take`.

```json
{ "source": "employees", "transforms": [{ "take": 10, "offset": 20 }] }
```
```prql
from employees
take 21..30
```

### `group`

`group` is a non-empty list of columns (same items as `select`). The pipeline applied to each group
is given by **exactly one** of:

- `transforms`: a non-empty pipeline of `aggregate`, `derive`, `select`, `sort`, `take`, `window`;
- `aggregate`: a shorthand for `transforms` with a single `aggregate`.

```json
{
  "source": "employees",
  "transforms": [
    {
      "group": ["department"],
      "transforms": [
        { "sort": ["-salary"] },
        { "derive": [{ "alias": "position", "expr": { "fn": "rank" } }] }
      ]
    }
  ]
}
```
```prql
from employees
group {this.department} (
  sort {-this.salary}
  derive {position = rank 1}
)
```

`sort` followed by `take 1` inside a group is "the first row of each group".

### `aggregate`

A non-empty list of `{ "alias", "type", "field"? }`, `{ "alias", "type", "expr" }` or
`{ "alias", "expr" }` (an expression that already contains aggregation functions).

| `type`           | PRQL               | Operand  |
| ---------------- | ------------------ | -------- |
| `count`          | `count this`       | **none** |
| `count_distinct` | `count_distinct x` | required |
| `sum`            | `sum x`            | required |
| `average`        | `average x`        | required |
| `min`, `max`     | `min x`, `max x`   | required |
| `stddev`         | `stddev x`         | required |
| `any`, `all`     | `any x`, `all x`   | required |
| `concat_array`   | `concat_array x`   | required |

`count` takes no `field`: in PRQL `count column` counts rows, nulls included, which would mislead.
To count non-null values, sum a `case`. A wrong operand is `invalid_arguments`.

```json
{
  "source": "orders",
  "transforms": [
    {
      "aggregate": [
        { "alias": "total", "type": "count" },
        {
          "alias": "revenue",
          "type": "sum",
          "expr": { "op": "*", "args": [{ "field": "price" }, { "field": "qty" }] }
        }
      ]
    }
  ]
}
```
```prql
from orders
aggregate {total = count this, revenue = sum (this.price * this.qty)}
```

### `join`

| Key     | Description                                                                                    |
| ------- | ---------------------------------------------------------------------------------------------- |
| `join`  | The relation: table name, `{ "table" }`, `{ "ref" }`, inline data or a query                   |
| `alias` | Name of the joined relation in the rest of the pipeline. Optional                              |
| `side`  | `inner` (default), `left`, `right`, `full`                                                     |
| `using` | Non-empty list of column names present on both sides                                           |
| `on`    | Non-empty list of `{ "left", "right" }` pairs (equalities joined by `and`), **or** a condition |

Exactly one of `using` and `on` is required. In a pair, a column without relation belongs to the
left side (`left`) or to the joined relation (`right`).

```json
{
  "source": { "table": "employees", "alias": "e" },
  "transforms": [
    {
      "join": "departments",
      "alias": "d",
      "side": "left",
      "on": [{ "left": "department_id", "right": "id" }]
    },
    { "select": ["e.name", { "field": "d.name", "alias": "department" }] }
  ]
}
```
```prql
from e = employees
join side:left d = departments (this.department_id == that.id)
select {e.name, department = d.name}
```

**After a join, qualify the columns** (`"e.salary"`, `"d.name"`). PRQL cannot tell which table an
unqualified column belongs to and reports `Ambiguous name`. Without an alias, the prefix is the
table name (`"employees.salary"`). The library cannot detect this: it does not know the columns.

Relation aliases are unique within a pipeline (`duplicate_name`).

### `window`

| Key          | Description                               |
| ------------ | ----------------------------------------- |
| `window`     | The frame (table below)                   |
| `transforms` | Non-empty pipeline of `sort` and `derive` |

| Frame                                               | PRQL                |
| --------------------------------------------------- | ------------------- |
| `{}`                                                | (no frame argument) |
| `{ "rows": { "preceding": 3, "following": 0 } }`    | `rows:-3..0`        |
| `{ "rows": { "preceding": null, "following": 0 } }` | `rows:..0`          |
| `{ "range": { "preceding": 7, "following": 7 } }`   | `range:-7..7`       |
| `{ "expanding": true }`                             | `expanding:true`    |
| `{ "rolling": 7 }`                                  | `rolling:7`         |

`preceding` and `following` are both required: an integer of at least 0, or `null` for unbounded.
`rolling` is an integer of at least 1.

```json
{
  "source": "prices",
  "transforms": [
    {
      "window": { "rolling": 7 },
      "transforms": [
        { "sort": ["day"] },
        { "derive": [{ "alias": "avg_7d", "type": "average", "field": "price" }] }
      ]
    }
  ]
}
```
```prql
from prices
window rolling:7 (
  sort {this.day}
  derive {avg_7d = average this.price}
)
```

### `append`, `union`, `intersect`, `remove`

Each receives a relation (table, `{ "ref" }`, inline data or a query).

| JSON                                  | PRQL                                  | SQL (Postgres)                       |
| ------------------------------------- | ------------------------------------- | ------------------------------------ |
| `{ "append": "b" }`                   | `append b`                            | `UNION ALL`                          |
| `{ "append": <query>, "by": "name" }` | `append by:name (...)`                | `UNION ALL`, columns matched by name |
| `{ "union": "b" }`                    | `append b` then `group this (take 1)` | `UNION DISTINCT`                     |
| `{ "intersect": "b" }`                | `intersect b`                         | `INTERSECT ALL`                      |
| `{ "remove": "b" }`                   | `remove b`                            | `EXCEPT ALL`                         |

- `by` is `position` (default) or `name`. `by: "name"` needs both relations to have known columns
  (a `select` earlier in each).
- PRQL has no `union`; the two-line form above compiles to `UNION DISTINCT`.
- `intersect` and `remove` are experimental in PRQL and keep duplicates.

### `distinct`

`true` for whole rows, or a non-empty list of columns.

| JSON                        | PRQL                          | SQL (Postgres)        |
| --------------------------- | ----------------------------- | --------------------- |
| `{ "distinct": true }`      | `group this (take 1)`         | `SELECT DISTINCT`     |
| `{ "distinct": ["email"] }` | `group {this.email} (take 1)` | `DISTINCT ON (email)` |

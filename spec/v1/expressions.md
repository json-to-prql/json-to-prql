# Conditions, expressions and functions

## Conditions

Used by `filter`, by `join.on` and by `case.when`.

```
Condition =
  | { "field": string, "operator": Operator, "value"?: ... }   comparison on a column
  | { "expr": Expr,    "operator": Operator, "value"?: ... }   comparison on an expression
  | { "and": Condition[] }
  | { "or":  Condition[] }
  | { "not": Condition }
  | { "expr": Expr }                                           a boolean expression
```

A comparison has exactly one of `field` and `expr`. `and` and `or` take a non-empty list; with a
single item they are that item.

| `operator`                  | `value`                                        | PRQL                                                       |
| --------------------------- | ---------------------------------------------- | ---------------------------------------------------------- |
| `==` `!=` `>` `>=` `<` `<=` | Expr                                           | `a == v` ...                                               |
| `in`                        | non-empty list of Expr                         | `(a \| in [v1, v2])`                                       |
| `not_in`                    | non-empty list of Expr                         | `!(a \| in [v1, v2])`                                      |
| `between`                   | `[min, max]`; one of them may be `null` (open) | `(a \| in min..max)`, `(a \| in min..)`, `(a \| in ..max)` |
| `is_null`                   | none (a `value` is an error)                   | `a == null`                                                |
| `is_not_null`               | none (a `value` is an error)                   | `a != null`                                                |
| `contains`                  | string                                         | `(a \| text.contains "x")`                                 |
| `starts_with`               | string                                         | `(a \| text.starts_with "x")`                              |
| `ends_with`                 | string                                         | `(a \| text.ends_with "x")`                                |
| `icontains`                 | string                                         | `(a \| text.lower \| text.contains (text.lower "x"))`      |
| `istarts_with`              | string                                         | `(a \| text.lower \| text.starts_with (text.lower "x"))`   |
| `iends_with`                | string                                         | `(a \| text.lower \| text.ends_with (text.lower "x"))`     |
| `regex`                     | string                                         | `a ~= "x"`                                                 |

An unknown operator is `unknown_operator`. A `value` of the wrong kind, a missing `value`, or a
`between` with both bounds `null` is `invalid_operator_value`.

```json
{
  "source": "employees",
  "transforms": [
    {
      "filter": {
        "or": [
          {
            "and": [
              { "field": "age", "operator": "between", "value": [18, 30] },
              { "field": "name", "operator": "icontains", "value": "ana" }
            ]
          },
          { "not": { "field": "id", "operator": "in", "value": [1, 2, 3] } },
          { "field": "deleted_at", "operator": "is_null" }
        ]
      }
    }
  ]
}
```
```prql
from employees
filter ((this.age | in 18..30) && (this.name | text.lower | text.contains (text.lower "ana"))) || !(this.id | in [1, 2, 3]) || this.deleted_at == null
```

## Expressions

```
Expr =
  | string | number | boolean | null                      literal
  | { "field": string }                                   column
  | { "date": "YYYY-MM-DD" }
  | { "time": "HH:MM[:SS[.ffffff]]" }
  | { "timestamp": "YYYY-MM-DDTHH:MM:SS[.ffffff][Z|±HH:MM]" }
  | { "interval": { "value": integer, "unit": Unit } }
  | { "op": Operator, "args": Expr[] }
  | { "fn": Name, "args"?: Expr[] }
  | { "case": [{ "when": Condition, "then": Expr }, ...], "else"?: Expr }
  | { "cast": Expr, "to": Type }
  | { "concat": (string | { "field": string })[] }
  | { "prql": string }                                    raw PRQL, off by default
```

An object must have exactly one of these principal keys.

### Literals

- **Strings** are any JSON string without lone surrogates.
- **Numbers** are IEEE 754 doubles. They must be finite, and a number with an integer value must be
  within ±(2^53 − 1); otherwise `invalid_literal`. Send larger identifiers (snowflake ids, `bigint`
  keys) as strings. See [generation](generation.md#numbers) for why.
- **Dates and times** are checked: real calendar dates (leap years included), hours below 24,
  minutes and seconds below 60, at most 6 fractional digits, offsets below `24:00`. A timestamp
  always has seconds. Anything else is `invalid_literal`.

| JSON                                              | PRQL                    |
| ------------------------------------------------- | ----------------------- |
| `{ "date": "2024-01-01" }`                        | `@2024-01-01`           |
| `{ "time": "14:30" }`                             | `@14:30`                |
| `{ "timestamp": "2024-01-01T14:30:00Z" }`         | `@2024-01-01T14:30:00Z` |
| `{ "interval": { "value": 30, "unit": "days" } }` | `30days`                |

Interval units: `years`, `months`, `weeks`, `days`, `hours`, `minutes`, `seconds`, `milliseconds`,
`microseconds`.

### Operators

| `op`                        | Arguments | PRQL                        |
| --------------------------- | --------- | --------------------------- |
| `+` `-` `*` `/`             | 2         | `a + b` ...                 |
| `//`                        | 2         | `a // b` (integer division) |
| `%`                         | 2         | `a % b`                     |
| `**`                        | 2         | `a ** b`                    |
| `neg`                       | 1         | `-a`                        |
| `==` `!=` `>` `>=` `<` `<=` | 2         | `a == b` ...                |
| `and`                       | 2 or more | `a && b && c`               |
| `or`                        | 2 or more | `a \|\| b`                  |
| `not`                       | 1         | `!a`                        |
| `coalesce`                  | 2 or more | `a ?? b ?? c`               |
| `regex`                     | 2         | `a ~= b`                    |

An unknown `op` is `unknown_operator`; a wrong number of arguments is `invalid_arguments`.

### `case`

The first branch whose condition holds gives the value. `else` becomes a final `true =>` branch;
without it the result is `null` when nothing matches.

```json
{
  "source": "employees",
  "transforms": [
    {
      "derive": [
        {
          "alias": "level",
          "expr": {
            "case": [
              { "when": { "field": "salary", "operator": ">=", "value": 10000 }, "then": "high" },
              { "when": { "field": "salary", "operator": ">=", "value": 5000 }, "then": "medium" }
            ],
            "else": "low"
          }
        }
      ]
    }
  ]
}
```
```prql
from employees
derive {level = case [this.salary >= 10000 => "high", this.salary >= 5000 => "medium", true => "low"]}
```

### `cast`

`{ "cast": Expr, "to": Type }` is `(expr | as type)`. Types: `int`, `float`, `bool`, `text`,
`date`, `time`, `timestamp`, `decimal`.

`prqlc` copies the type name into the SQL without translating it (`CAST(x AS text)`), which is why
the list is closed. It also means **`cast` depends on the SQL dialect**: `text` is valid in
Postgres and not in MySQL or BigQuery.

### `concat`

A non-empty list of strings and `{ "field" }`. It becomes an f-string.

```json
{
  "source": "employees",
  "transforms": [
    {
      "derive": [
        {
          "alias": "full_name",
          "expr": { "concat": [{ "field": "first_name" }, " ", { "field": "last_name" }] }
        }
      ]
    }
  ]
}
```
```prql
from employees
derive {full_name = f"{this.first_name} {this.last_name}"}
```

### `prql`

`{ "prql": "..." }` puts the text in the query between parentheses, unchecked. It is rejected with
`raw_prql_disabled` unless the back end sets `allow_raw_prql`. Enabling it removes every guarantee
the [policy](validation.md#policy) gives: raw PRQL can read any table, with s-strings any SQL.

## Functions

`{ "fn": name, "args": [...] }`. Names are flat and independent of the PRQL modules, so a change in
the PRQL standard library only touches the generator. Arguments follow the SQL habit: **the main
value first, parameters after** (`round(x, 2)`). The authoritative list, with the arguments of each
function, is [`data/functions.json`](data/functions.json).

An unknown name is `unknown_function`. A wrong number of arguments, or an argument of the wrong
kind where a literal is required, is `invalid_arguments`.

### Text

| `fn`                                                 | Arguments                 | PRQL                                        |
| ---------------------------------------------------- | ------------------------- | ------------------------------------------- |
| `lower`, `upper`, `trim`, `ltrim`, `rtrim`, `length` | (v)                       | `(v \| text.lower)` ...                     |
| `substring`                                          | (v, start, length)        | `(v \| text.extract start length)`, 1-based |
| `replace`                                            | (v, pattern, replacement) | `(v \| text.replace pattern replacement)`   |
| `contains`, `starts_with`, `ends_with`               | (v, s)                    | `(v \| text.contains s)` ...                |

### Math

| `fn`                                                              | Arguments       | PRQL                                                       |
| ----------------------------------------------------------------- | --------------- | ---------------------------------------------------------- |
| `abs`, `floor`, `ceil`, `sqrt`, `exp`, `ln`, `log10`              | (v)             | `(v \| math.abs)` ...                                      |
| `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `degrees`, `radians` | (v)             | `(v \| math.sin)` ...                                      |
| `round`                                                           | (v, digits = 0) | `(v \| math.round digits)`; `digits` is an integer literal |
| `pow`                                                             | (v, exponent)   | `(v \| math.pow exponent)`                                 |
| `log`                                                             | (v, base)       | `(v \| math.log base)`                                     |
| `pi`                                                              | ()              | `math.pi`                                                  |

### Dates

| `fn`          | Arguments          | PRQL                         | Dialects                                                                       |
| ------------- | ------------------ | ---------------------------- | ------------------------------------------------------------------------------ |
| `now`         | ()                 | `date.now`                   | all                                                                            |
| `format_date` | (v, format)        | `(v \| date.to_text format)` | not SQLite; `format` is a string literal with `chrono` specifiers (`%Y-%m-%d`) |
| `date_trunc`  | (v, unit)          | `(v \| date.trunc "unit")`   | not SQLite                                                                     |
| `date_diff`   | (unit, start, end) | `date.diff unit start end`   | not Postgres, not SQLite                                                       |

`unit` is one of `year`, `quarter`, `month`, `week`, `day`, `hour`, `minute`, `second`, given as a
string literal. The library always generates the PRQL; `prqlc` reports the error when the chosen
dialect does not support the function.

### Aggregation

`count` (no arguments, `count this`), `count_distinct`, `sum`, `average`, `min`, `max`, `stddev`,
`any`, `all`, `concat_array` (one argument each). They are the same functions as the `type` of
`aggregate`; the `fn` form lets them be combined:

```json
{
  "source": "games",
  "transforms": [
    {
      "aggregate": [
        {
          "alias": "win_rate",
          "expr": {
            "op": "/",
            "args": [{ "fn": "sum", "args": [{ "field": "won" }] }, { "fn": "count" }]
          }
        }
      ]
    }
  ]
}
```
```prql
from games
aggregate {win_rate = (sum this.won) / (count this)}
```

`count_distinct` is deprecated in the PRQL standard library but works; when PRQL replaces it only
the generator changes.

### Window

| `fn`            | Arguments       | PRQL                                                         |
| --------------- | --------------- | ------------------------------------------------------------ |
| `row_number`    | ()              | `row_number this`                                            |
| `rank`          | ()              | `rank 1`                                                     |
| `rank_dense`    | ()              | `rank_dense 1`                                               |
| `lag`, `lead`   | (v, offset = 1) | `lag offset v`; `offset` is an integer literal of at least 0 |
| `first`, `last` | (v)             | `first v`, `last v`                                          |

`rank` and `rank_dense` need one argument in PRQL, which is ignored (the order comes from the
`sort` before); `rank this` is an error in `prqlc` 0.13.14, so `1` is emitted.

Functions that do not exist in the PRQL standard library (for example `median`) are not part of v1.

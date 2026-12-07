# json-to-prql

Turn a JSON query document into [PRQL](https://prql-lang.org).

Your front end builds a query as plain JSON. Your back end validates it, applies your rules and
gets PRQL text, which the official [`prqlc`](https://pypi.org/project/prqlc/) package compiles to
the SQL dialect of your database.

- A small, documented JSON format ([spec](https://github.com/json-to-prql/json-to-prql/tree/main/spec)).
- Every error at once, with a stable `code` and a JSON Pointer `path` for the front end.
- A back-end **policy**: allowed tables and columns, mandatory filters, limits.
- Zero runtime dependencies, fully typed. This package never produces SQL.

> This is version 0.x: the format may still change.

## Install

```sh
pip install json-to-prql prqlc
```

or, with [uv](https://docs.astral.sh/uv/):

```sh
uv add json-to-prql prqlc
```

Python 3.10 or later.

## Use

```python
import prqlc
from json_to_prql import to_prql

prql = to_prql(
    {
        "source": "employees",
        "transforms": [
            {"filter": {"field": "country", "operator": "==", "value": "BR"}},
            {
                "group": ["department"],
                "aggregate": [{"alias": "avg_salary", "type": "average", "field": "salary"}],
            },
            {"sort": ["-avg_salary"]},
            {"take": 10},
        ],
    }
)

sql = prqlc.compile(prql, options=prqlc.CompileOptions(target="sql.postgres"))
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

### `to_prql(input, options=None) -> str`

Returns the PRQL text. `input` is the JSON text (`str`, or `bytes` in UTF-8) or the decoded value
(`dict`, `list`, `str`, `int`, `float`, `bool`, `None`). Raises `JsonToPrqlError` when the document
is invalid.

Pass the request body as it arrived: a `str` is always read as JSON text.

### `validate(input, options=None) -> list[ValidationError]`

Returns every problem, sorted by path and then by code. An empty list means the document is valid.

```python
from json_to_prql import validate

validate(
    {
        "source": "employees",
        "transforms": [{"take": 0}, {"filter": {"field": "a", "operator": "like", "value": "x"}}],
    }
)
# [
#   ValidationError(code='invalid_document', path='/transforms/0/take', message='Expected an integer of at least 1'),
#   ValidationError(code='unknown_operator', path='/transforms/1/filter/operator', message='Unknown operator "like"'),
# ]
```

A `ValidationError` is a frozen dataclass with `code`, `path` and `message`. `code` is stable and
identical in every json-to-prql library; `message` is English text for developers. Map `code` to
your own messages in the front end.

### Errors

```python
from dataclasses import asdict

from json_to_prql import JsonToPrqlError, to_prql

try:
    prql = to_prql(request.body)
except JsonToPrqlError as error:
    return JSONResponse([asdict(problem) for problem in error.errors], status_code=400)
```

`JsonToPrqlOptionsError` is raised when the `options` you wrote are malformed. It is a bug in the
calling code, not in the document.

## Options and policy

Options come from your code, never from the document.

```python
prql = to_prql(
    body,
    {
        "target": "sql.postgres",  # adds the header `prql target:sql.postgres`
        "comments": True,  # writes the document's name and description as comments
        "policy": {
            "allowed_sources": [
                {"table": "employees", "columns": ["id", "name", "department_id"]},
                {"table": "departments", "columns": ["id", "title"]},
            ],
            "required_filters": [
                {
                    "table": "employees",
                    "filter": {"field": "tenant_id", "operator": "==", "value": tenant_id},
                },
            ],
            "max_take": 1000,
            "default_take": 100,
            "max_joins": 3,
        },
    },
)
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
| `max_take`, `clamp_take` | Largest `take`. By default a larger one is an error; `clamp_take: True` lowers it instead                                                         |
| `default_take`           | `take` added to the main pipeline when its result is not already limited by one                                                                   |
| `max_depth`              | Deepest JSON nesting accepted (default 64)                                                                                                        |
| `max_joins`              | Largest number of joins in the whole document                                                                                                     |
| `allow_raw_prql`         | Accepts `{ "prql": "..." }` expressions. Off by default                                                                                           |
| `allow_inline_data`      | Accepts `records` and `columns`/`data` sources. Off by default                                                                                    |
| `allow_backslashes`      | Accepts strings with a backslash. Off by default: enable it only if your SQL dialect does not treat a backslash as an escape character in strings |

Things to know:

- **Columns are enforced by `prqlc`, not by this package.** The library adds a `select` with the
  allowed columns after the table; from then on `prqlc` rejects any other column and `SELECT *`
  returns only the allowed ones. A document that uses a hidden column produces PRQL that fails to
  compile.
- **Tables are matched exactly.** A policy for `public.employees` does not cover `employees`.
  List the spelling you want in `allowed_sources` and the other one is rejected.
- **`allow_raw_prql` removes every guarantee.** Raw PRQL can name any table.
- **`None` is JSON `null`.** Leave a key out of the options instead of setting it to `None`.
- The policy limits what a document can express. Keep your database permissions.

The full rules are in the [spec](https://github.com/json-to-prql/json-to-prql/blob/main/spec/v1/validation.md).

## Types

The package ships its type hints (`py.typed`). `Options`, `Policy`, `AllowedSource` and
`RequiredFilter` describe the options; `ErrorCode` is the literal type of `ValidationError.code`.

## License

MIT

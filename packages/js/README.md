# @json-to-prql/core

Turn a JSON query document into [PRQL](https://prql-lang.org).

Your front end builds a query as plain JSON. Your back end validates it, applies your rules and
gets PRQL text, which the official [`prqlc`](https://www.npmjs.com/package/prqlc) compiles to the
SQL dialect of your database.

- A small, documented JSON format ([spec](https://github.com/json-to-prql/json-to-prql/tree/main/spec)).
- Every error at once, with a stable `code` and a JSON Pointer `path` for the front end.
- A back-end **policy**: allowed tables and columns, mandatory filters, limits.
- Zero runtime dependencies. This package never produces SQL.

> This is version 0.x: the format may still change.

## Install

```sh
npm install @json-to-prql/core prqlc
```

## Use

```ts
import { toPrql } from "@json-to-prql/core";
import prqlc from "prqlc";

const prql = toPrql({
  source: "employees",
  transforms: [
    { filter: { field: "country", operator: "==", value: "BR" } },
    {
      group: ["department"],
      aggregate: [{ alias: "avg_salary", type: "average", field: "salary" }],
    },
    { sort: ["-avg_salary"] },
    { take: 10 },
  ],
});

const options = new prqlc.CompileOptions();
options.target = "sql.postgres";
const sql = prqlc.compile(prql, options);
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

### `toPrql(input, options?): string`

Returns the PRQL text. `input` is a JSON string or the decoded value. Throws `JsonToPrqlError`
when the document is invalid.

### `validate(input, options?): ValidationError[]`

Returns every problem, sorted by path and then by code. An empty array means the document is valid.

```ts
import { validate } from "@json-to-prql/core";

validate({
  source: "employees",
  transforms: [{ take: 0 }, { filter: { field: "a", operator: "like", value: "x" } }],
});
// [
//   { code: "invalid_document", path: "/transforms/0/take", message: "Expected an integer of at least 1" },
//   { code: "unknown_operator", path: "/transforms/1/filter/operator", message: 'Unknown operator "like"' }
// ]
```

`code` is stable and identical in every json-to-prql library; `message` is English text for
developers. Map `code` to your own messages in the front end.

### Errors

```ts
import { JsonToPrqlError, toPrql } from "@json-to-prql/core";

try {
  toPrql(body);
} catch (error) {
  if (error instanceof JsonToPrqlError) return response.status(400).json(error.errors);
  throw error;
}
```

`JsonToPrqlOptionsError` is thrown when the `options` you wrote are malformed. It is a bug in the
calling code, not in the document.

## Options and policy

Options come from your code, never from the document.

```ts
const prql = toPrql(body, {
  target: "sql.postgres", // adds the header `prql target:sql.postgres`
  comments: true, // writes the document's name and description as comments
  policy: {
    allowed_sources: [
      { table: "employees", columns: ["id", "name", "department_id"] },
      { table: "departments", columns: ["id", "title"] },
    ],
    required_filters: [
      { table: "employees", filter: { field: "tenant_id", operator: "==", value: tenantId } },
    ],
    max_take: 1000,
    default_take: 100,
    max_joins: 3,
  },
});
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

- **Columns are enforced by `prqlc`, not by this package.** The library adds a `select` with the
  allowed columns after the table; from then on `prqlc` rejects any other column and `SELECT *`
  returns only the allowed ones. A document that uses a hidden column produces PRQL that fails to
  compile.
- **Tables are matched exactly.** A policy for `public.employees` does not cover `employees`.
  List the spelling you want in `allowed_sources` and the other one is rejected.
- **`allow_raw_prql` removes every guarantee.** Raw PRQL can name any table.
- The policy limits what a document can express. Keep your database permissions.

The full rules are in the [spec](https://github.com/json-to-prql/json-to-prql/blob/main/spec/v1/validation.md).

## Types

The package exports the types of the format (`Document`, `Transform`..., `Options`, `Policy`).
For a front end that only needs the types and the lists of operators and functions, use
[`@json-to-prql/types`](https://www.npmjs.com/package/@json-to-prql/types).

## License

MIT

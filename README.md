# json-to-prql

Turn a JSON document into [PRQL](https://prql-lang.org).

```
JSON (front end) ─► validation ─► policy ─► PRQL text ─► (you) prqlc ─► SQL
```

`json-to-prql` defines a stable, front-end-friendly JSON format for queries, and libraries that
validate it and generate PRQL. Compiling PRQL to SQL is **not** part of this project: use the
official [`prqlc`](https://prql-lang.org/book/project/bindings/index.html) of your language and
pick the SQL dialect there.

[![npm](https://img.shields.io/npm/v/@json-to-prql/core?label=npm)](https://www.npmjs.com/package/@json-to-prql/core)
[![PyPI](https://img.shields.io/pypi/v/json-to-prql?label=pypi)](https://pypi.org/project/json-to-prql/)
[![crates.io](https://img.shields.io/crates/v/json-to-prql?label=crates.io)](https://crates.io/crates/json-to-prql)
[![CI](https://github.com/json-to-prql/json-to-prql/actions/workflows/ci.yml/badge.svg)](https://github.com/json-to-prql/json-to-prql/actions/workflows/ci.yml)

> Status: published for JavaScript/TypeScript, Python and Rust. The version is `0.x`: the format
> may still change before `1.0`.

https://github.com/user-attachments/assets/92d68498-89f5-4b1d-b73f-01d19eb01aa6

## Quick start

Install the library of your back end and call it with the document the front end sent. Each
library has the same two functions: one validates, one validates and returns the PRQL.

**JavaScript / TypeScript**

```sh
npm install @json-to-prql/core
```

```ts
import { toPrql } from "@json-to-prql/core";

const prql = toPrql({ source: "employees", transforms: [{ take: 10 }] });
```

**Python**

```sh
pip install json-to-prql
```

```python
from json_to_prql import to_prql

prql = to_prql({"source": "employees", "transforms": [{"take": 10}]})
```

**Rust**

```sh
cargo add json-to-prql serde_json
```

```rust
use serde_json::json;

let document = json!({ "source": "employees", "transforms": [{ "take": 10 }] });
let prql = json_to_prql::to_prql(&document, None)?;
```

All three return the same text, `from employees` followed by `take 10`. Give it to `prqlc` to get
the SQL of your database. The README of each package shows validation, errors and the policy.

## Example

A front end sends this:

```json
{
  "source": "employees",
  "transforms": [
    { "filter": { "field": "country", "operator": "in", "value": ["BR", "PT"] } },
    {
      "join": "departments",
      "alias": "d",
      "side": "left",
      "on": [{ "left": "department_id", "right": "id" }]
    },
    {
      "group": ["d.name"],
      "aggregate": [
        { "alias": "people", "type": "count" },
        { "alias": "avg_salary", "type": "average", "field": "employees.salary" }
      ]
    },
    { "sort": ["-avg_salary"] },
    { "take": 10 }
  ]
}
```

The library returns this PRQL:

```prql
from employees
filter (this.country | in ["BR", "PT"])
join side:left d = departments (this.department_id == that.id)
group {d.name} (aggregate {people = count this, avg_salary = average employees.salary})
sort {-this.avg_salary}
take 10
```

And `prqlc` turns it into SQL for your database.

## The policy

A document comes from the browser, so the back end decides what it may do. This document only asks
for a sort; the policy allows two columns, isolates a tenant and limits the rows:

<!-- options: {"policy":{"allowed_sources":[{"table":"employees","columns":["id","name"]}],"required_filters":[{"table":"employees","filter":{"field":"tenant_id","operator":"==","value":42}}],"default_take":100,"max_take":1000}} -->
```json
{ "source": "employees", "transforms": [{ "sort": ["name"] }] }
```
```prql
from employees
filter this.tenant_id == 42
select {this.id, this.name}
sort {this.name}
take 100
```

The filter and the list of columns are added by the library, whatever the document says. A document
that names another table is rejected, and `prqlc` refuses any column outside the list.

## Why not send PRQL or SQL from the front end?

- **A contract you control.** The JSON format is small, versioned and documented. The internal AST
  of PRQL is neither stable nor meant for this.
- **Validation for user interfaces.** Every error comes at once, with a stable `code` and a JSON
  Pointer `path`, so a query builder can highlight the exact field.
- **A back-end policy.** Allowed tables and columns, mandatory filters (for example a tenant id),
  limits on rows and joins. Documents cannot contain raw PRQL or SQL unless you allow it.

## Packages

| Language                | Package               | Install                           | Folder                                |
| ----------------------- | --------------------- | --------------------------------- | ------------------------------------- |
| JavaScript / TypeScript | `@json-to-prql/core`  | `npm install @json-to-prql/core`  | [`packages/js`](packages/js/)         |
| TypeScript types only   | `@json-to-prql/types` | `npm install @json-to-prql/types` | [`packages/types`](packages/types/)   |
| Python                  | `json-to-prql`        | `pip install json-to-prql`        | [`packages/python`](packages/python/) |
| Rust                    | `json-to-prql`        | `cargo add json-to-prql`          | [`packages/rust`](packages/rust/)     |

Every implementation produces byte-identical PRQL, checked by a shared conformance suite. Other
languages are added when there is demand: open an issue to ask for one.

## Agent skills

If you use a coding agent (Claude Code, Codex, Cursor and others), install the
[json-to-prql skills](https://github.com/json-to-prql/skills) and it will know the document format,
how to build documents in a front end and how to receive them safely in a back end:

```sh
npx skills add json-to-prql/skills
```

## Repository layout

| Path                     | Content                                                      |
| ------------------------ | ------------------------------------------------------------ |
| [`spec/`](spec/)         | The v1 format: JSON Schema, normative rules and data tables  |
| [`fixtures/`](fixtures/) | Conformance suite shared by every language                   |
| [`tools/`](tools/)       | Checks for the spec and the fixtures, and the code generator |
| [`packages/`](packages/) | One folder per library                                       |

## Development

```sh
pnpm install
pnpm generate    # regenerate schemas and generated code from spec/v1
pnpm check       # spec and fixture checks (schemas, prqlc compilation, coverage)
pnpm lint
pnpm typecheck
pnpm test
pnpm build
```

The Python library uses [uv](https://docs.astral.sh/uv/):

```sh
cd packages/python
uv sync
uv run ruff check . && uv run ruff format --check .
uv run mypy
uv run pytest -q
```

The Rust library uses Cargo:

```sh
cd packages/rust
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

See [`AGENTS.md`](AGENTS.md) for the rules of the repository and [`RELEASING.md`](RELEASING.md) for
releases.

## License

[MIT](LICENSE)

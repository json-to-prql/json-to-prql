# json-to-prql

Turn a JSON document into [PRQL](https://prql-lang.org).

```
JSON (front end) ─► validation ─► policy ─► PRQL text ─► (you) prqlc ─► SQL
```

`json-to-prql` defines a stable, front-end-friendly JSON format for queries, and libraries that
validate it and generate PRQL. Compiling PRQL to SQL is **not** part of this project: use the
official [`prqlc`](https://prql-lang.org/book/project/bindings/index.html) of your language and
pick the SQL dialect there.

> Status: version 0.x. The format may still change and nothing is published yet.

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

Other languages will follow. Every implementation produces byte-identical PRQL, checked by a
shared conformance suite.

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

# json-to-prql specification

This folder defines the JSON format and the exact PRQL every library must produce from it.
A library in any language can be written from this folder and [`fixtures/`](../fixtures/) alone.

| File                                             | Content                                                               |
| ------------------------------------------------ | --------------------------------------------------------------------- |
| [`v1/schema.json`](v1/schema.json)               | JSON Schema (draft 2020-12) of a document                             |
| [`v1/policy.schema.json`](v1/policy.schema.json) | JSON Schema of the back-end options                                   |
| [`v1/format.md`](v1/format.md)                   | The document: conventions, sources, transforms                        |
| [`v1/expressions.md`](v1/expressions.md)         | Conditions, expressions and functions                                 |
| [`v1/generation.md`](v1/generation.md)           | How the PRQL text is written, character by character                  |
| [`v1/validation.md`](v1/validation.md)           | Validation, errors and policy                                         |
| [`v1/api.md`](v1/api.md)                         | What every library exposes                                            |
| [`v1/data/`](v1/data/)                           | The lists (functions, operators, error codes, reserved names) as data |

Both schemas are generated from `tools/build-schema.mjs` and the lists in `v1/data/`; run
`pnpm generate` after changing either.

## Scope

A document describes one query. A library turns it into **PRQL text**. Turning PRQL into SQL is
out of scope: use [`prqlc`](https://prql-lang.org) and choose the SQL dialect there. Nothing in a
document names a dialect.

## Target PRQL version

PRQL **0.13.x**. Every `expected.prql` in the fixtures compiles with `prqlc` **0.13.14**, pinned
in the root `package.json`. PRQL is pre-1.0: a scheduled job compiles the fixtures with the latest
release to catch incompatible changes early.

## Versioning

- The spec has a `MAJOR.MINOR` version. A document may declare the major version in `version`
  (`"1"`); when absent, the library assumes the newest one it supports.
- A minor version only adds things: a document valid in 1.2 is valid in 1.3 and produces the same
  PRQL.
- Libraries follow the spec version: spec 1.3 is implemented by `1.3.x` of every library. The
  patch number belongs to each library.
- Before 1.0, anything may change between `0.x` versions.

## Changing the spec

1. Change `v1/` (docs, data, schema builder) and run `pnpm generate`.
2. Add or update fixtures and run `pnpm check`.
3. Update every library until it passes all fixtures.

When the documentation and the compiler disagree about PRQL, the compiler wins.

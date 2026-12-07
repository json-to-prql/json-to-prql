# json-to-prql — rules for AI maintainers

This repository is maintained by AI agents working from the repository root. Read this file before
changing anything.

## What this project is

A family of libraries, one per language, that turn a JSON document sent by a front end into
[PRQL](https://prql-lang.org). Nothing else.

- **Scope is JSON → PRQL only.** Never generate SQL and never depend on a PRQL compiler at runtime.
  Users compile the PRQL themselves with `prqlc`.

## The order of every change

1. **Spec first.** `spec/` is the source of truth. A behaviour change starts in `spec/v1/`
   (schema, docs, data tables).
2. **Then fixtures.** Add or update cases in `fixtures/`. Fixtures are the contract between
   languages.
3. **Then the libraries**, all of them, in the same pull request. A library is correct when it
   passes every fixture.

If the code needs a behaviour that the spec does not define, define it in the spec first. When the
choice is open, pick the stricter behaviour (reject with an existing error code).

## Hard rules

- **Zero runtime dependencies** in every published package. The one exception is the Rust crate,
  which depends on `serde_json` and on nothing else: the standard library of Rust has no JSON,
  and `serde_json::Value` is the decoded value its users already have.
- **Deterministic output.** The PRQL text must be byte-identical in every language: no locale- or
  platform-dependent formatting, no dependence on map iteration order.
- **Every PRQL example compiles.** Each `expected.prql` is compiled in CI with the pinned `prqlc`.
  When in doubt about PRQL syntax, compile and check instead of assuming; the compiler wins over
  the documentation.
- **Lists that appear in more than one place** (functions, operators, error codes, reserved names)
  live in `spec/v1/data/` and are generated from there. Never copy them by hand.
- **Generated files** (`packages/*/src/generated/`, `packages/python/src/json_to_prql/_generated/`)
  are committed and never edited by hand. Run `pnpm generate` after changing the spec.
- **Never publish a package or create a release tag** without an explicit request from the owner.
- Commits, pull requests, issues and documentation are written in **English**.

## Layout

```
spec/        JSON Schema v1, normative docs and data tables
fixtures/    conformance cases shared by every language
tools/       spec and fixture checks, and the code generator (Node, no build step)
  generate/  one generator module per language
packages/
  types/     @json-to-prql/types (generated from the schema)
  js/        @json-to-prql/core for npm (TypeScript reference implementation)
  python/    json-to-prql for PyPI (import json_to_prql)
  rust/      json-to-prql for crates.io (use json_to_prql)
```

## Commands

```sh
pnpm install
pnpm generate         # regenerate code from spec/v1
pnpm check            # spec and fixture checks (schema validation, prqlc compilation, coverage)
pnpm lint             # Biome
pnpm typecheck
pnpm test
pnpm build
```

Python (`packages/python`, with [uv](https://docs.astral.sh/uv/)):

```sh
cd packages/python
uv sync
uv run ruff format --check .   # `uv run ruff format .` rewrites
uv run ruff check .
uv run mypy
uv run pytest -q
uv build && uv run python scripts/check_dist.py
```

Rust (`packages/rust`, with Cargo and a toolchain from [rustup](https://rustup.rs)):

```sh
cd packages/rust
cargo fmt --check              # `cargo fmt` rewrites
cargo clippy --all-targets -- -D warnings
cargo test
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
scripts/check-package.sh       # `--allow-dirty` with uncommitted changes
```

All of them must pass before a change is considered done.

## TypeScript conventions

- File names in kebab-case. Tests next to the file (`<name>.test.ts`).
- One explicit public entry per package (`src/index.ts`) that exports only the public API.
  No barrel files for internal modules.
- Internal helpers are one namespace object per domain in `src/utils/<domain>/<domain>.ts`
  (`identifier.quote(...)`, `number.format(...)`), and only when they hold real logic.
- No global state and no side effects on import.
- Tests go through the public API whenever possible.

## Python conventions

- Python 3.10 or later, standard library only. Fully typed: `mypy --strict` passes.
- The public API is what `json_to_prql/__init__.py` exports. Every other module starts with an
  underscore and mirrors the layers of `packages/js/src/` (`_parse`, `_policy`, `_emit`, `_utils`).
- Internal helpers are one module per domain in `_utils/` (`identifier.quote(...)`,
  `number.format(...)`).
- Tests live in `tests/` and go through the public API whenever possible.
- The version is the `version` of `pyproject.toml`, changed by hand together with `CHANGELOG.md`
  (see `RELEASING.md`).

## Rust conventions

- Rust stable, edition 2024. The oldest supported version is the `rust-version` of `Cargo.toml`,
  and CI tests it. `#![forbid(unsafe_code)]`, and every public item is documented with an example
  that runs as a test.
- The public API is what `src/lib.rs` exports: `to_prql` and `validate` for a
  `serde_json::Value`, `to_prql_str` and `validate_str` for JSON text, and the error types. Every
  module is private and mirrors the layers of `packages/js/src/` (`parse`, `policy`, `emit`,
  `utils`).
- JSON text is read by the crate itself (`src/json.rs`), not by `serde_json`: a repeated key keeps
  its last value, an escaped lone surrogate is reported where the string is used, and what is
  nested deeper than `max_depth` is never built. Both inputs become the same internal value, so
  the parsers are written once.
- Internal helpers are one module per domain in `src/utils/` (`identifier::quote(...)`,
  `number::format(...)`), with their unit tests next to them. The other tests live in `tests/` and
  go through the public API.
- `Cargo.lock` is committed, so that CI and releases build what was tested; it has no effect on
  the users of the crate.
- The version is the `version` of `Cargo.toml`, changed by hand together with `CHANGELOG.md` (see
  `RELEASING.md`).

## Adding a language

A library for a new language is a folder in `packages/` plus four pieces, each modelled on the
ones that exist:

1. **A generator module**, `tools/generate/<language>.mjs`, that exports `files()` and returns
   `{ path: content }` for the constants of `spec/v1/data/`. Register it in `tools/generate.mjs`.
   The files are committed, start with a "generated, do not edit" header, and are left alone by
   the formatter and linter of the language. `pnpm generate --check` keeps them up to date.
2. **A conformance runner** in the tests of the package: every case of `fixtures/`, once with the
   text of `input.json` and once with the decoded value, comparing the PRQL byte for byte and the
   errors by `code` and `path`. Add unit tests for the helpers with rules of their own (numbers,
   strings, identifiers, dates) and a test that reproduces the examples of the READMEs.
3. **A CI workflow**, `.github/workflows/<language>.yml`, filtered by path (the package, `spec/**`,
   `fixtures/**`), that runs the format check, the linter, the static analysis and the tests on
   the oldest supported version of the language and on the latest stable one.
4. **A release workflow**, `.github/workflows/release-<language>.yml`: on a push to `main` that
   changes the version of the package, and by hand as a dry run. It builds, checks what would be
   published, and publishes only a version the registry does not have, through trusted publishing
   (OIDC) when the registry supports it. Tags are `<language>/v<version>`. Document the flow and
   the one-time setup in `RELEASING.md`.

The library follows `packages/js/src/` layer by layer (parse, policy, emit, helpers). Where the
spec leaves a doubt, the reference implementation shows the intent; the doubt is then settled in
`spec/v1/` with a fixture, and every library is brought in line in the same pull request. Add the
package to the table of the root `README.md`.

## Commit messages

```
<emoji> <type>: <short description in imperative, lowercase>
```

`<type>` is a Conventional Commits type (`feat`, `fix`, `refactor`, `test`, `docs`, `chore`).

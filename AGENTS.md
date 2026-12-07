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

- **Zero runtime dependencies** in every published package.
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

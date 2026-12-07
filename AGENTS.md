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
- **Generated files** (`packages/*/src/generated/`) are committed and never edited by hand. Run
  `pnpm generate` after changing the spec.
- **Never publish a package or create a release tag** without an explicit request from the owner.
- Commits, pull requests, issues and documentation are written in **English**.

## Layout

```
spec/        JSON Schema v1, normative docs and data tables
fixtures/    conformance cases shared by every language
tools/       spec and fixture checks (Node, no build step)
packages/
  types/     @json-to-prql/types (generated from the schema)
  js/        json-to-prql for npm (TypeScript reference implementation)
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

All of them must pass before a change is considered done.

## TypeScript conventions

- File names in kebab-case. Tests next to the file (`<name>.test.ts`).
- One explicit public entry per package (`src/index.ts`) that exports only the public API.
  No barrel files for internal modules.
- Internal helpers are one namespace object per domain in `src/utils/<domain>/<domain>.ts`
  (`identifier.quote(...)`, `number.format(...)`), and only when they hold real logic.
- No global state and no side effects on import.
- Tests go through the public API whenever possible.

## Commit messages

```
<emoji> <type>: <short description in imperative, lowercase>
```

`<type>` is a Conventional Commits type (`feat`, `fix`, `refactor`, `test`, `docs`, `chore`).

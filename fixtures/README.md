# Conformance fixtures

The contract between languages. A library is correct when it passes every case here.

```
fixtures/<area>/<case>/
  input.json             the document
  options.json           optional: the options (policy, target, comments)
  expected.prql          the exact PRQL text to produce          } exactly
  expected-errors.json   the errors to report, as [{ code, path }] } one of the two
  fixture.json           optional: settings for the checks of this suite
```

## What a library must do

For each case, call the library with `input.json` and, when present, `options.json`.

- With `expected.prql`: validation returns no errors, and the generated text is **byte-identical**
  to the file.
- With `expected-errors.json`: validation returns exactly these errors, in this order. Only `code`
  and `path` are compared; messages are free.

Run every case twice when the language allows: with the JSON text (the content of `input.json` as
it is on disk) and with the decoded value. `options.json` is always given decoded.

## `fixture.json`

| Key | Default | Meaning |
|---|---|---|
| `dialects` | `["sql.postgres"]` | SQL dialects the expected PRQL must compile to (some functions depend on the dialect) |
| `prqlc` | `"ok"` | `"error"`: the library must produce this PRQL, and `prqlc` must **reject** it. Used to prove that the policy hides columns |

Libraries ignore this file. It is read by `tools/check-fixtures.mjs`.

## Checks on the suite itself

`pnpm check:fixtures` verifies, without any library:

1. each case is well-formed;
2. inputs of success cases match `spec/v1/schema.json`, and options match `policy.schema.json`;
3. every `expected.prql` compiles with the pinned `prqlc`;
4. error lists are sorted and use known codes, and a document whose errors are all structural is
   rejected by the schema;
5. every transform, operator, function, unit, type, policy key and error code of the spec is used
   by at least one case.

## Adding a case

1. Create the folder with `input.json` (and `options.json` if needed).
2. Write `expected.prql` or `expected-errors.json` by hand, following `spec/v1/`.
3. Run `pnpm check:fixtures`, then the tests of every library.

`pnpm fixtures:bless` rewrites the expected files with what the reference implementation produces.
It records behaviour; it does not know what is right. Always read the diff.

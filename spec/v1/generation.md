# Generating the PRQL text

The output is **deterministic and byte-identical in every language**: the fixtures compare text.
This page defines every character of it.

## Layout

- The text is made of blocks separated by exactly one blank line, in this order:
  1. the header `prql target:<target>`, only when the `target` option is set;
  2. the comment lines, only when the `comments` option is on (see below);
  3. one block per `let`, in the order of the list;
  4. the main pipeline.
- Lines end with `\n`. The text ends with exactly one `\n`.
- A pipeline has one line per transform, starting with `from <source>`.
- A `let` is always a block:

  ```
  let <name> = (
    from ...
    ...
  )
  ```
- Indentation is two spaces per level.
- Tuples are always written with braces, even with one item: `select {this.id}`.
  Items are separated by `, `; an alias is written `alias = value`.

### Nested pipelines

The pipeline of `group` and `window` is written:

- on the same line, `group {this.a} (take 1)`, when it has exactly one transform **and** that
  transform takes a single line;
- otherwise as a block: `(` at the end of the line, one indented line per transform, `)` alone on a
  line at the indentation of the parent.

### Relations of `join` and set operations

- A table or a `ref` is written inline: `join d = departments (...)`, `append archived`.
- A query or inline data is always a block:

  ```
  join side:left d = (
    from departments
    filter this.active == true
  ) (this.department_id == that.id)
  ```
- `join`: `join`, then ` side:<side>` unless the side is `inner`, then the relation (prefixed by
  `<alias> = ` when there is an alias), then the condition between parentheses.
  `using` is written `(==a && ==b)`.
- `append`: `append <relation>`, or `append by:name <relation>`. `by: "position"` is the default
  and is not written.
- `union` is two lines: `append <relation>` and `group this (take 1)`.

### Comments

With `comments` on, `name` and then `description` are written as `# <text>`, one line each.
Before writing, every character in U+0000–U+001F, U+007F, U+0085, U+2028 and U+2029 is replaced by
a space, then spaces (U+0020) are removed from both ends. A text that ends up empty is skipped.
Without this rule a `name` containing a line break would inject PRQL after the comment.

## Identifiers

A column whose name is also a name of the PRQL standard library (`time`, `count`, `take`, `from`...)
does not compile, **even between backticks**: PRQL resolves the name to the function or type.
Qualifying it works: `this.time`. So:

- **A column without relation** (`"salary"`) is always written `this.salary`. This avoids keeping a
  list of standard-library names for columns and protects against functions added by future PRQL
  versions.
- **A column with relation** (`"e.salary"`) is written as given: `e.salary`.
- **In the pairs of `join.on`**, `left` without relation is `this.<column>` and `right` without
  relation is `that.<column>`.
- **New names** (aliases, `let` names, table aliases, keys of `records`) are written without
  prefix.

Each segment is written bare when it matches `^[A-Za-z_][A-Za-z0-9_]*$` and is not a PRQL keyword;
otherwise between backticks: `` this.`first name` ``, `` this.`case` ``.

- Keywords: `prql`, `let`, `into`, `case`, `type`, `enum`, `func`, `module`, `import`, `internal`,
  `true`, `false`, `null` ([`data/keywords.json`](data/keywords.json)).
- A segment is **invalid** (`invalid_identifier`) when it is empty, contains a backtick or a
  backslash, contains a character in U+0000–U+001F, U+007F, U+0085, U+2028, U+2029, contains a lone
  surrogate, or is `this`, `that` or `*`. There is no safe way to escape these.
- A column of `concat` is written inside an f-string, so its segments additionally cannot contain
  `"`, `{` or `}`.
- A column reference is split on dots; every segment must be valid. A table name given as a string
  has at most three segments.

### Tables

- `schema.table` and `database.schema.table` work with any name (`public.select` compiles).
- **A table without schema whose name belongs to the standard library does not compile**
  (`from select`, and `from text` crashes `prqlc`). The library reports `table_name_conflict` and
  the caller must give the schema. The same applies to the name of a `let`.
- The names are in [`data/reserved-names.json`](data/reserved-names.json): functions, transforms,
  modules and types. They were found by compiling `from <name>` and `let <name> = (...)` with the
  pinned `prqlc`; `pnpm check:spec` repeats that test.
- Table aliases and column aliases have no such restriction (`from count = events`,
  `derive {count = ...}` compile).

## Literals

### Strings

Between double quotes. Inside:

| Character                              | Written as                                             |
| -------------------------------------- | ------------------------------------------------------ |
| `\`                                    | `\\`                                                   |
| `"`                                    | `\"`                                                   |
| line feed, carriage return, tab        | `\n`, `\r`, `\t`                                       |
| any other of U+0000–U+001F, and U+007F | `\u{h}`: lowercase hex, no padding (`\u{1}`, `\u{7f}`) |
| anything else                          | as it is (UTF-8)                                       |

In the literal parts of an f-string (`concat`), additionally `{` is `{{` and `}` is `}}`.

#### Backslashes and single quotes

`prqlc` copies a backslash into the SQL string as it is, and leaves a single quote alone when it
looks already escaped. Three consequences decide what a document may contain:

- A string with **both a backslash and a single quote** is always `invalid_literal`: `prqlc` does
  not escape a quote that follows a backslash, so the string would end early in SQL.
- A string with **two single quotes in a row** is always `invalid_literal`: `prqlc` writes the pair
  unchanged, which SQL reads as one quote, so the value would change.
- A string with a backslash is `invalid_literal` unless the back end sets `allow_backslashes`. In
  SQL dialects where a backslash escapes the next character of a string (MySQL, BigQuery,
  ClickHouse, Snowflake, and others depending on their configuration), a backslash changes the
  value and, at the end of a string, swallows the closing quote. Enable the option only for
  dialects that treat a backslash as an ordinary character (PostgreSQL with
  `standard_conforming_strings`, SQLite, DuckDB, SQL Server).

These rules cover every string of a document: values, items of lists, text operators, regular
expressions, literal parts of `concat` and cells of inline data.

### Numbers

- Formatted exactly like the number serialization of RFC 8785 (JCS), that is, like ECMAScript's
  `Number.prototype.toString`: `1`, `1.5`, `0.1`, `1e-7`, `1.5e+300`. Negative zero
  is `0`.
- Every number is an IEEE 754 double. A number with an integer value outside ±(2^53 − 1) is
  rejected (`invalid_literal`): JavaScript has already lost its precision before the library sees
  it, and `prqlc` silently turns integers above 64 bits into floats. Libraries in languages with
  exact integers apply the same limit, so that every language behaves the same.

### Others

`true`, `false`, `null`. Dates, times and timestamps are `@` followed by the text given.
An interval is the value followed by the unit: `30days`.

## Expressions and parentheses

An expression is either **atomic** or not.

- Atomic: a string, boolean or `null`; a non-negative number; a column; a date, time or timestamp;
  an interval with a non-negative value; an f-string; `math.pi`, `date.now`; and everything that
  writes its own parentheses (below).
- Not atomic: a negative number or interval, an operator expression, a `case`, a function written
  as a call (`sum this.x`, `lag 1 this.x`).

**An expression that is part of a larger one is written between parentheses unless it is atomic.**
An expression that is a whole value is written as it is. Whole values are: the value of an item
(`alias = <value>`), an item of an `in` list, a cell of inline data, the result of a `case` branch.

| Form                  | Written as                                                       |
| --------------------- | ---------------------------------------------------------------- |
| Binary operator       | `<a> <op> <b>`; `and`, `or`, `coalesce` join all their arguments |
| `neg`, `not`          | `-<a>`, `!<a>`                                                   |
| Function in pipe form | `(<v> \| module.name <args>)`: always its own parentheses        |
| Function in call form | `name <args>`                                                    |
| `cast`                | `(<v> \| as type)`                                               |
| `case`                | `case [<condition> => <value>, ..., true => <else>]`             |
| `prql`                | `(<text>)`                                                       |

Examples: `(this.a + this.b) * this.c`, `sum (this.price * this.qty)`, `this.a * (-2)`,
`((this.a / this.b) | math.round 2)`, `-(this.a + 1)`.

Which functions use the pipe form and how their arguments are ordered is in
[`data/functions.json`](data/functions.json) (`form`, `prql`, `emit`).

### Conditions

- A comparison is `<left> <op> <right>`; both sides follow the rule above.
- `in`, `between` and the text operators write their own parentheses (see
  [expressions](expressions.md#conditions)). The bounds of `between` follow the rule above, so a
  negative bound is `(x | in (-5)..30)`.
- `and` and `or` join their items with `&&` and `||`. An item that is itself an `and` or `or`
  is written between parentheses. An item that is a boolean expression follows the rule above.
- `not` is `!` followed by the condition, between parentheses unless it already writes its own:
  `!(this.a == 1)`, `!(this.a | in [1, 2])`, `!this.active`.
- The condition of a `filter`, of a `join` and of a `case` branch is written without outer
  parentheses of its own.

### Sort

Each item is written like a part of a larger expression, prefixed by `-` when descending:
`sort {-this.created_at, (this.name | text.lower), -(this.a + this.b)}`.

### Take and window frames

- `take <n>`, or `take <offset + 1>..<offset + n>` when `offset` is not 0.
- Frames: `rows:<start>..<end>` and `range:<start>..<end>`, where `<start>` is empty for `null`,
  `0` for 0 and `-<n>` otherwise, and `<end>` is empty for `null` and `<n>` otherwise.

# Library API

Every library exposes the same two functions, named in the style of its language
(`toPrql` / `to_prql` / `ToPrql`).

| Function                    | Result                                                                    |
| --------------------------- | ------------------------------------------------------------------------- |
| `to_prql(input, options?)`  | The PRQL text. Fails with the list of errors when the document is invalid |
| `validate(input, options?)` | The list of errors; empty when the document is valid                      |

- `input` is the JSON text, or the value already decoded into the native structures of the
  language (dict, map, hash...).
- In a decoded value, only the null of the language stands for JSON `null`, and a number is the
  number it holds whatever its native type (`1` and `1.0` are the same number). A value that JSON
  cannot hold (a non-finite number, a value of another type) is reported as an error of the
  document at its path, like any other invalid node.
- `options` are described in [validation](validation.md#options). They change validation too:
  `validate` reports policy errors.
- `to_prql` succeeds exactly when `validate` returns an empty list for the same arguments.
- Malformed `options` fail in a way that cannot be confused with an invalid document.
- The functions do not modify their arguments, keep no state and perform no I/O.

The internal steps (parsing into an AST, emitting) are not public in v1.

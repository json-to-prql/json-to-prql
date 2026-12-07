---

"@json-to-prql/core": patch
"@json-to-prql/types": patch
---

A key set to `null` where `null` is not accepted (`side`, `by`, `direction`, `offset`, `args`, and
the `policy` option) is rejected instead of being read as absent.

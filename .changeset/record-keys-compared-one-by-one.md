---

"@json-to-prql/core": patch
"@json-to-prql/types": patch
---

The keys of inline `records` are compared one by one. A record whose keys, joined, read like the
key of another record (`{ "a\u0000b": 1 }` next to `{ "a": 1, "b": 2 }`) is now reported as
having different keys.

# @json-to-prql/types

## 0.1.2

### Patch Changes

- [#35](https://github.com/json-to-prql/json-to-prql/pull/35) [`87a0fdd`](https://github.com/json-to-prql/json-to-prql/commit/87a0fdd983fb24cfda0cc54e436802f9c6e8b926) Thanks [@maurodesouza](https://github.com/maurodesouza)! - A key set to `null` where `null` is not accepted (`side`, `by`, `direction`, `offset`, `args`, and
  the `policy` option) is rejected instead of being read as absent.

- [#37](https://github.com/json-to-prql/json-to-prql/pull/37) [`11c0d04`](https://github.com/json-to-prql/json-to-prql/commit/11c0d0412daf51faaeab43d229b7ec3437c2f059) Thanks [@maurodesouza](https://github.com/maurodesouza)! - The keys of inline `records` are compared one by one. A record whose keys, joined, read like the
  key of another record (`{ "a\u0000b": 1 }` next to `{ "a": 1, "b": 2 }`) is now reported as
  having different keys.

## 0.1.1

### Patch Changes

- [#12](https://github.com/json-to-prql/json-to-prql/pull/12) [`5546dac`](https://github.com/json-to-prql/json-to-prql/commit/5546dac035d81f26783eb7d33a2eb4f924b55e06) Thanks [@maurodesouza](https://github.com/maurodesouza)! - The library is published as `@json-to-prql/core`, next to `@json-to-prql/types`.

## 0.1.0

- First version, implementing version 1 of the json-to-prql format.

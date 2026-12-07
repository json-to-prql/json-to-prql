# @json-to-prql/types

TypeScript types and constants for the [json-to-prql](https://github.com/json-to-prql/json-to-prql)
document format. Generated from the JSON Schema of the spec; no runtime dependencies.

Use it in the front end that builds the queries. The back end turns them into PRQL with
[`@json-to-prql/core`](https://www.npmjs.com/package/@json-to-prql/core).

```sh
npm install @json-to-prql/types
```

## Types

```ts
import type { Condition, Document, Transform } from "@json-to-prql/types";

const document: Document = {
  source: "employees",
  transforms: [{ filter: { field: "country", operator: "==", value: "BR" } }, { take: 10 }],
};
```

A transform is identified by its principal key, so `in` narrows the union:

```ts
function label(transform: Transform): string {
  if ("group" in transform) return `group by ${transform.group.length} column(s)`;
  if ("take" in transform) return `first ${transform.take} rows`;
  return "other";
}
```

Main types: `Document`, `Source`, `Query`, `Transform` (and one per transform: `FilterTransform`,
`GroupTransform`...), `Condition`, `Expr`, `Options`, `Policy`, `ValidationError`, `ErrorCode`.

## Constants

Lists to build dropdowns and to map error codes, straight from the spec:

```ts
import { aggregationTypes, comparisonOperators, errorCodes, functions } from "@json-to-prql/types";

comparisonOperators; // [{ operator: "==", value: "expr" }, { operator: "in", value: "list" }, ...]
aggregationTypes; //    ["count", "count_distinct", "sum", ...]
functions; //           [{ name: "lower", category: "text", args: [...] }, ...]
errorCodes; //          ["invalid_document", "unknown_transform", ...]
```

Also exported: `expressionOperators`, `intervalUnits`, `dateUnits`, `castTypes`, `joinSides`,
`transforms`.

## License

MIT

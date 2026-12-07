// Builds spec/v1/schema.json and spec/v1/policy.schema.json from the structure below and the
// lists in spec/v1/data/. Run with `pnpm generate`; `pnpm check:spec` fails when the committed
// files are stale.
import { writeFileSync } from "node:fs";
import { root, specData } from "./lib/data.mjs";

const ref = (name) => ({ $ref: `#/$defs/${name}` });
const name = { type: "string", minLength: 1 };
const object = (properties, required = [], extra = {}) => ({
  type: "object",
  properties,
  required,
  additionalProperties: false,
  ...extra,
});
const list = (items, extra = {}) => ({ type: "array", items, minItems: 1, ...extra });

const comparison = specData("comparison-operators");
const operatorsOf = (kind) => comparison.filter((o) => o.value === kind).map((o) => o.operator);
const transformKeys = (context) =>
  specData("transforms")
    .filter((t) => t.contexts.includes(context))
    .map((t) => t.key);

// Each comparison comes in two shapes: left side as a column (`field`) or as an expression (`expr`).
const comparisonOf = (operators, value) =>
  [
    ["field", name],
    ["expr", ref("expr")],
  ].map(([left, leftSchema]) =>
    object(
      { [left]: leftSchema, operator: { enum: operators }, ...(value ? { value } : {}) },
      value ? [left, "operator", "value"] : [left, "operator"],
    ),
  );

const frameBounds = object(
  {
    preceding: { type: ["integer", "null"], minimum: 0 },
    following: { type: ["integer", "null"], minimum: 0 },
  },
  ["preceding", "following"],
);

const setOperation = (key, extra = {}) => object({ [key]: ref("relation"), ...extra }, [key]);

const joinBase = { join: ref("relation"), alias: name, side: { enum: specData("join-sides") } };
const aggregationType = { enum: specData("aggregations") };

const transforms = {
  select: object({ select: list(ref("selectItem")) }, ["select"]),
  derive: object({ derive: list(ref("deriveItem")) }, ["derive"]),
  filter: object({ filter: { oneOf: [ref("condition"), list(ref("condition"))] } }, ["filter"]),
  sort: object({ sort: list(ref("sortItem")) }, ["sort"]),
  take: object({ take: { type: "integer", minimum: 1 }, offset: { type: "integer", minimum: 0 } }, [
    "take",
  ]),
  group: {
    oneOf: [
      object({ group: list(ref("selectItem")), aggregate: list(ref("aggregateItem")) }, [
        "group",
        "aggregate",
      ]),
      object({ group: list(ref("selectItem")), transforms: list(ref("transformInGroup")) }, [
        "group",
        "transforms",
      ]),
    ],
  },
  aggregate: object({ aggregate: list(ref("aggregateItem")) }, ["aggregate"]),
  join: {
    oneOf: [
      object({ ...joinBase, using: list(name) }, ["join", "using"]),
      object(
        {
          ...joinBase,
          on: {
            oneOf: [list(object({ left: name, right: name }, ["left", "right"])), ref("condition")],
          },
        },
        ["join", "on"],
      ),
    ],
  },
  window: object({ window: ref("frame"), transforms: list(ref("transformInWindow")) }, [
    "window",
    "transforms",
  ]),
  append: setOperation("append", { by: { enum: ["position", "name"] } }),
  union: setOperation("union"),
  intersect: setOperation("intersect"),
  remove: setOperation("remove"),
  distinct: object({ distinct: { oneOf: [{ const: true }, list(name)] } }, ["distinct"]),
};

const transformDefs = Object.fromEntries(
  Object.entries(transforms).map(([key, schema]) => [`${key}Transform`, schema]),
);
const transformUnion = (context) => ({
  oneOf: transformKeys(context).map((key) => ref(`${key}Transform`)),
});

const literalObjects = {
  dateLiteral: object({ date: { type: "string" } }, ["date"]),
  timeLiteral: object({ time: { type: "string" } }, ["time"]),
  timestampLiteral: object({ timestamp: { type: "string" } }, ["timestamp"]),
};

const schema = {
  $schema: "https://json-schema.org/draft/2020-12/schema",
  $id: "https://json-to-prql.dev/spec/v1/schema.json",
  title: "json-to-prql document, version 1",
  ...ref("document"),
  $defs: {
    document: object(
      {
        version: { const: "1" },
        name: { type: "string" },
        description: { type: "string" },
        let: { type: "array", items: ref("letDefinition") },
        source: ref("source"),
        transforms: ref("pipeline"),
      },
      ["source"],
    ),
    letDefinition: object({ name, source: ref("source"), transforms: ref("pipeline") }, [
      "name",
      "source",
    ]),
    query: object({ source: ref("source"), transforms: ref("pipeline") }, ["source"]),
    pipeline: { type: "array", items: ref("transformInRoot") },

    source: {
      oneOf: [
        name,
        ref("tableSource"),
        ref("refSource"),
        ref("recordsSource"),
        ref("columnsSource"),
      ],
    },
    tableSource: object({ table: name, schema: name, database: name, alias: name }, ["table"], {
      dependentRequired: { database: ["schema"] },
    }),
    refSource: object({ ref: name, alias: name }, ["ref"]),
    recordsSource: object(
      {
        records: list({
          type: "object",
          minProperties: 1,
          additionalProperties: ref("literalValue"),
        }),
      },
      ["records"],
    ),
    columnsSource: object(
      {
        columns: list(name, { uniqueItems: true }),
        data: list({ type: "array", items: ref("literalValue") }),
      },
      ["columns", "data"],
    ),
    literalValue: {
      oneOf: [
        { type: ["string", "number", "boolean", "null"] },
        ref("dateLiteral"),
        ref("timeLiteral"),
        ref("timestampLiteral"),
      ],
    },
    relation: {
      oneOf: [
        name,
        object({ table: name, schema: name, database: name }, ["table"], {
          dependentRequired: { database: ["schema"] },
        }),
        object({ ref: name }, ["ref"]),
        ref("recordsSource"),
        ref("columnsSource"),
        ref("query"),
      ],
    },

    transformInRoot: transformUnion("root"),
    transformInGroup: transformUnion("group"),
    transformInWindow: transformUnion("window"),
    ...transformDefs,

    selectItem: {
      oneOf: [
        name,
        object({ field: name, alias: name }, ["field"]),
        object({ expr: ref("expr"), alias: name }, ["expr", "alias"]),
      ],
    },
    valueItem: {
      oneOf: [
        object({ alias: name, field: name }, ["alias", "field"]),
        object({ alias: name, expr: ref("expr") }, ["alias", "expr"]),
      ],
    },
    aggregationItem: {
      oneOf: [
        object({ alias: name, type: aggregationType }, ["alias", "type"]),
        object({ alias: name, type: aggregationType, field: name }, ["alias", "type", "field"]),
        object({ alias: name, type: aggregationType, expr: ref("expr") }, [
          "alias",
          "type",
          "expr",
        ]),
      ],
    },
    deriveItem: { oneOf: [ref("valueItem"), ref("aggregationItem")] },
    aggregateItem: {
      oneOf: [
        ref("aggregationItem"),
        object({ alias: name, expr: ref("expr") }, ["alias", "expr"]),
      ],
    },
    sortItem: {
      oneOf: [
        name,
        object({ field: name, direction: { enum: ["asc", "desc"] } }, ["field"]),
        object({ expr: ref("expr"), direction: { enum: ["asc", "desc"] } }, ["expr"]),
      ],
    },
    frame: {
      oneOf: [
        object({}),
        object({ rows: frameBounds }, ["rows"]),
        object({ range: frameBounds }, ["range"]),
        object({ expanding: { const: true } }, ["expanding"]),
        object({ rolling: { type: "integer", minimum: 1 } }, ["rolling"]),
      ],
    },

    condition: {
      oneOf: [
        ...comparisonOf(operatorsOf("expr"), ref("expr")),
        ...comparisonOf(operatorsOf("list"), list(ref("expr"))),
        ...comparisonOf(operatorsOf("range"), {
          type: "array",
          items: ref("expr"),
          minItems: 2,
          maxItems: 2,
        }),
        ...comparisonOf(operatorsOf("none")),
        ...comparisonOf(operatorsOf("string"), { type: "string" }),
        object({ and: list(ref("condition")) }, ["and"]),
        object({ or: list(ref("condition")) }, ["or"]),
        object({ not: ref("condition") }, ["not"]),
        object({ expr: ref("expr") }, ["expr"]),
      ],
    },

    expr: {
      oneOf: [
        { type: ["string", "number", "boolean", "null"] },
        object({ field: name }, ["field"]),
        ref("dateLiteral"),
        ref("timeLiteral"),
        ref("timestampLiteral"),
        object(
          {
            interval: object(
              { value: { type: "integer" }, unit: { enum: specData("interval-units") } },
              ["value", "unit"],
            ),
          },
          ["interval"],
        ),
        object(
          {
            op: { enum: specData("expression-operators").map((o) => o.op) },
            args: list(ref("expr")),
          },
          ["op", "args"],
        ),
        object(
          {
            fn: { enum: specData("functions").map((f) => f.name) },
            args: { type: "array", items: ref("expr") },
          },
          ["fn"],
        ),
        object(
          {
            case: list(object({ when: ref("condition"), then: ref("expr") }, ["when", "then"])),
            else: ref("expr"),
          },
          ["case"],
        ),
        object({ cast: ref("expr"), to: { enum: specData("cast-types") } }, ["cast", "to"]),
        object(
          { concat: list({ oneOf: [{ type: "string" }, object({ field: name }, ["field"])] }) },
          ["concat"],
        ),
        object({ prql: name }, ["prql"]),
      ],
    },
    ...literalObjects,
  },
};

const positive = { type: "integer", minimum: 1 };
const policySchema = {
  $schema: "https://json-schema.org/draft/2020-12/schema",
  $id: "https://json-to-prql.dev/spec/v1/policy.schema.json",
  title: "json-to-prql options, version 1",
  ...object({
    target: { type: "string", pattern: "^sql\\.[a-z]+$" },
    comments: { type: "boolean" },
    policy: object({
      allowed_sources: {
        type: "array",
        items: {
          oneOf: [
            name,
            object(
              {
                table: name,
                schema: name,
                database: name,
                columns: list(name, { uniqueItems: true }),
              },
              ["table"],
              { dependentRequired: { database: ["schema"] } },
            ),
          ],
        },
      },
      required_filters: {
        type: "array",
        items: object(
          {
            table: name,
            schema: name,
            database: name,
            filter: { $ref: "schema.json#/$defs/condition" },
          },
          ["table", "filter"],
          { dependentRequired: { database: ["schema"] } },
        ),
      },
      allowed_functions: {
        type: "array",
        items: { enum: specData("functions").map((f) => f.name) },
      },
      max_take: positive,
      clamp_take: { type: "boolean" },
      default_take: positive,
      max_depth: positive,
      max_joins: { type: "integer", minimum: 0 },
      allow_raw_prql: { type: "boolean" },
      allow_inline_data: { type: "boolean" },
      allow_backslashes: { type: "boolean" },
    }),
  }),
};

export { policySchema, schema };

export function build() {
  return {
    "spec/v1/schema.json": `${JSON.stringify(schema, null, 2)}\n`,
    "spec/v1/policy.schema.json": `${JSON.stringify(policySchema, null, 2)}\n`,
  };
}

if (process.argv[1] === new URL(import.meta.url).pathname) {
  for (const [path, content] of Object.entries(build())) {
    writeFileSync(new URL(path, `file://${root}`), content);
    console.log(`wrote ${path}`);
  }
}

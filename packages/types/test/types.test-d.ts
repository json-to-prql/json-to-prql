import { describe, expectTypeOf, it } from "vitest";
import {
  aggregationTypes,
  type Condition,
  type Document,
  type Expr,
  type FunctionName,
  functions,
  type GroupTransform,
  type Options,
  type Transform,
} from "../src/index.js";

describe("documents from the spec type-check", () => {
  it("accepts a full document", () => {
    const document: Document = {
      version: "1",
      name: "Average salary by department",
      let: [
        {
          name: "high_earners",
          source: "employees",
          transforms: [{ filter: { field: "salary", operator: ">", value: 10000 } }],
        },
      ],
      source: { ref: "high_earners", alias: "h" },
      transforms: [
        {
          select: [
            "id",
            { field: "salary", alias: "wage" },
            { expr: { op: "*", args: [{ field: "salary" }, 12] }, alias: "yearly" },
          ],
        },
        {
          filter: [
            { field: "age", operator: "between", value: [18, null] },
            { or: [{ field: "country", operator: "in", value: ["BR", "PT"] }] },
          ],
        },
        {
          join: "departments",
          alias: "d",
          side: "left",
          on: [{ left: "department_id", right: "id" }],
        },
        { join: { source: "regions", transforms: [{ take: 1 }] }, using: ["region_id"] },
        {
          group: ["department"],
          aggregate: [
            { alias: "total", type: "count" },
            { alias: "avg", type: "average", field: "salary" },
          ],
        },
        {
          group: ["department"],
          transforms: [
            { sort: ["-salary"] },
            { derive: [{ alias: "position", expr: { fn: "rank" } }] },
          ],
        },
        {
          window: { rolling: 7 },
          transforms: [
            { sort: ["day"] },
            { derive: [{ alias: "avg_7d", type: "average", field: "price" }] },
          ],
        },
        { sort: ["-created_at", { field: "name", direction: "asc" }] },
        { take: 10, offset: 20 },
        { union: "archived" },
        { distinct: true },
      ],
    };
    expectTypeOf(document).toExtend<Document>();
  });

  it("accepts every kind of expression", () => {
    const expressions: Expr[] = [
      "text",
      1,
      true,
      null,
      { field: "e.name" },
      { date: "2024-01-01" },
      { interval: { value: 30, unit: "days" } },
      { case: [{ when: { field: "a", operator: "is_null" }, then: 0 }], else: { field: "a" } },
      { cast: { field: "age" }, to: "int" },
      { concat: [{ field: "first" }, " ", { field: "last" }] },
      { fn: "round", args: [{ field: "price" }, 2] },
    ];
    expectTypeOf(expressions).toExtend<Expr[]>();
  });

  it("accepts options with a policy", () => {
    const options: Options = {
      target: "sql.postgres",
      comments: true,
      policy: {
        allowed_sources: ["orders", { table: "employees", columns: ["id", "name"] }],
        required_filters: [
          { table: "employees", filter: { field: "tenant_id", operator: "==", value: 42 } },
        ],
        max_take: 100,
      },
    };
    expectTypeOf(options).toExtend<Options>();
  });
});

describe("invalid documents do not type-check", () => {
  it("rejects wrong shapes", () => {
    // @ts-expect-error source is required
    const missingSource: Document = { transforms: [] };
    // @ts-expect-error unknown operator
    const badOperator: Condition = { field: "a", operator: "like", value: "x" };
    // @ts-expect-error is_null takes no value
    const nullWithValue: Condition = { field: "a", operator: "is_null", value: 1 };
    // @ts-expect-error unknown function
    const badFunction: Expr = { fn: "median", args: [] };
    // @ts-expect-error unknown join side
    const badSide: Transform = { join: "d", side: "outer", using: ["id"] };
    // @ts-expect-error take is a number
    const badTake: Transform = { take: "10" };
    // @ts-expect-error unknown aggregation type
    const badAggregation: Transform = { aggregate: [{ alias: "m", type: "median", field: "a" }] };
    void [missingSource, badOperator, nullWithValue, badFunction, badSide, badTake, badAggregation];
  });
});

describe("narrowing by the principal key", () => {
  it("narrows a transform", () => {
    const describeTransform = (transform: Transform): string => {
      if ("group" in transform) {
        expectTypeOf(transform).toEqualTypeOf<GroupTransform>();
        return "group";
      }
      if ("take" in transform) {
        expectTypeOf(transform.take).toBeNumber();
        expectTypeOf(transform.offset).toEqualTypeOf<number | undefined>();
        return "take";
      }
      if ("filter" in transform) {
        expectTypeOf(transform.filter).toEqualTypeOf<Condition | Condition[]>();
        return "filter";
      }
      return "other";
    };
    expectTypeOf(describeTransform).returns.toBeString();
  });
});

describe("constants", () => {
  it("are literal lists usable for dropdowns", () => {
    expectTypeOf(aggregationTypes[0]).toEqualTypeOf<"count">();
    expectTypeOf<FunctionName>().toExtend<string>();
    expectTypeOf<"lower">().toExtend<FunctionName>();
    expectTypeOf(functions[0].category).toEqualTypeOf<"text">();
  });
});

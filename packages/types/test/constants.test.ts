import { describe, expect, it } from "vitest";
import * as types from "../src/index.js";

describe("constants", () => {
  it("exports the lists a query builder needs", () => {
    expect(types.comparisonOperators.map((entry) => entry.operator)).toContain("between");
    expect(types.expressionOperators.map((entry) => entry.op)).toContain("coalesce");
    expect(types.aggregationTypes).toContain("count_distinct");
    expect(types.functions.find((fn) => fn.name === "round")?.args).toHaveLength(2);
    expect(types.intervalUnits).toContain("days");
    expect(types.castTypes).toContain("decimal");
    expect(types.joinSides).toEqual(["inner", "left", "right", "full"]);
    expect(types.transforms.map((entry) => entry.key)).toContain("distinct");
    expect(types.errorCodes).toContain("joins_exceeded");
    expect(types.dateUnits).toContain("quarter");
  });

  it("has no duplicates in any list", () => {
    for (const list of [
      types.aggregationTypes,
      types.intervalUnits,
      types.castTypes,
      types.errorCodes,
    ]) {
      expect(new Set(list).size).toBe(list.length);
    }
    const names = types.functions.map((fn) => fn.name);
    expect(new Set(names).size).toBe(names.length);
  });
});

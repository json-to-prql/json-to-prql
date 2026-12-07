import { describe, expect, it } from "vitest";
import { JsonToPrqlError, JsonToPrqlOptionsError, toPrql, validate } from "../src/index.js";

describe("input", () => {
  it("accepts a JSON string or a decoded value", () => {
    const document = { source: "employees", transforms: [{ take: 1 }] };
    expect(toPrql(JSON.stringify(document))).toBe(toPrql(document));
  });

  it("reports text that is not JSON as an invalid document", () => {
    expect(validate("{ source: ")).toEqual([
      { code: "invalid_document", path: "", message: "The input is not valid JSON" },
    ]);
  });

  it("treats a key set to undefined as absent", () => {
    const document = { source: "employees", transforms: undefined, let: undefined };
    expect(toPrql(document)).toBe("from employees\n");
  });

  it("does not modify the input", () => {
    const document = { source: "employees", transforms: [{ sort: ["-id"] }, { take: 5000 }] };
    const copy = structuredClone(document);
    toPrql(document, { policy: { max_take: 10, clamp_take: true, default_take: 5 } });
    expect(document).toEqual(copy);
  });

  it.each([
    ["undefined", undefined],
    ["null", null],
    ["a number", 42],
    ["NaN", Number.NaN],
    ["a bigint", 10n],
    ["a function", () => 1],
    ["a symbol", Symbol("x")],
    ["a Date", new Date(0)],
    ["a Map", new Map()],
    [
      "a nested non-JSON value",
      { source: "t", transforms: [{ filter: { field: "a", operator: "==", value: 10n } }] },
    ],
    ["a non-finite number", { source: "t", transforms: [{ take: Number.POSITIVE_INFINITY }] }],
  ])("validate never throws on %s", (_name, value) => {
    const errors = validate(value);
    expect(errors.length).toBeGreaterThan(0);
    expect(() => toPrql(value)).toThrow(JsonToPrqlError);
  });

  it("rejects non-finite numbers as literals", () => {
    const document = (value: number) => ({
      source: "t",
      transforms: [{ filter: { field: "a", operator: "==", value } }],
    });
    for (const value of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      expect(validate(document(value)).map((error) => error.code)).toEqual(["invalid_literal"]);
    }
  });

  it("rejects a string with a lone surrogate", () => {
    const document = {
      source: "t",
      transforms: [{ filter: { field: "a", operator: "==", value: "\ud800" } }],
    };
    expect(validate(document).map((error) => error.code)).toEqual(["invalid_literal"]);
  });

  it("survives a document nested far beyond the depth limit", () => {
    let condition: unknown = { field: "a", operator: "==", value: 1 };
    for (let level = 0; level < 5000; level += 1) condition = { not: condition };
    const errors = validate({ source: "t", transforms: [{ filter: condition }] });
    expect(errors.map((error) => error.code)).toEqual(["depth_exceeded"]);
  });
});

describe("errors", () => {
  it("throws one error that carries the whole list", () => {
    const document = { source: "employees", transforms: [{ take: 0 }, { nope: 1 }] };
    try {
      toPrql(document);
      expect.unreachable();
    } catch (error) {
      expect(error).toBeInstanceOf(JsonToPrqlError);
      const { errors, message } = error as JsonToPrqlError;
      expect(errors).toEqual(validate(document));
      expect(errors).toHaveLength(2);
      expect(message).toContain("/transforms/0/take");
      expect(message).toContain("1 more");
    }
  });

  it("escapes JSON Pointer special characters in paths", () => {
    const document = { source: { records: [{ "a/b~c": { nope: 1 } }] } };
    const [error] = validate(document, { policy: { allow_inline_data: true } });
    expect(error?.path).toBe("/source/records/0/a~1b~0c");
  });
});

describe("options", () => {
  const document = { source: "employees" };

  it.each([
    ["an unknown option", { limit: 1 }],
    ["an unknown policy key", { policy: { max_rows: 1 } }],
    ["a null policy", { policy: null }],
    ["a bad target", { target: "postgres; drop" }],
    ["a non-boolean flag", { comments: "yes" }],
    ["a zero max_take", { policy: { max_take: 0 } }],
    ["default_take above max_take", { policy: { max_take: 5, default_take: 10 } }],
    ["an unknown function", { policy: { allowed_functions: ["median"] } }],
    ["a bad table name", { policy: { allowed_sources: ["a`b"] } }],
    ["empty columns", { policy: { allowed_sources: [{ table: "t", columns: [] }] } }],
    ["a required filter without table", { policy: { required_filters: [{ filter: {} }] } }],
    [
      "a required filter that is not a condition",
      { policy: { required_filters: [{ table: "t", filter: { field: "a" } }] } },
    ],
  ])("rejects %s with JsonToPrqlOptionsError", (_name, options) => {
    expect(() => validate(document, options as never)).toThrow(JsonToPrqlOptionsError);
    expect(() => toPrql(document, options as never)).toThrow(JsonToPrqlOptionsError);
  });

  it("lets a required filter use raw PRQL even when documents cannot", () => {
    const options = {
      policy: {
        required_filters: [{ table: "employees", filter: { expr: { prql: "tenant_id == 42" } } }],
      },
    };
    expect(toPrql(document, options)).toBe("from employees\nfilter (tenant_id == 42)\n");
    const raw = { source: "employees", transforms: [{ filter: { expr: { prql: "true" } } }] };
    expect(validate(raw, options).map((error) => error.code)).toEqual(["raw_prql_disabled"]);
  });
});

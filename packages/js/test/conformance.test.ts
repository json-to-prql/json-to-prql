import { describe, expect, it } from "vitest";
import { JsonToPrqlError, toPrql, validate } from "../src/index.js";
import { loadFixtures } from "./fixtures.js";

const fixtures = loadFixtures();
const successes = fixtures.filter((fixture) => fixture.expectedPrql !== undefined);
const failures = fixtures.filter((fixture) => fixture.expectedErrors !== undefined);

describe("conformance: documents that generate PRQL", () => {
  it("finds the shared suite", () => {
    expect(successes.length).toBeGreaterThan(200);
    expect(failures.length).toBeGreaterThan(80);
  });

  it.each(successes.map((fixture) => [fixture.name, fixture] as const))("%s", (_name, fixture) => {
    expect(validate(fixture.input, fixture.options)).toEqual([]);
    expect(toPrql(fixture.input, fixture.options)).toBe(fixture.expectedPrql);
  });

  it.each(successes.map((fixture) => [fixture.name, fixture] as const))(
    "%s (as a JSON string)",
    (_name, fixture) => {
      expect(toPrql(JSON.stringify(fixture.input), fixture.options)).toBe(fixture.expectedPrql);
    },
  );
});

describe("conformance: documents that are rejected", () => {
  it.each(failures.map((fixture) => [fixture.name, fixture] as const))("%s", (_name, fixture) => {
    const errors = validate(fixture.input, fixture.options);
    expect(errors.map(({ code, path }) => ({ code, path }))).toEqual(fixture.expectedErrors);
    for (const error of errors) expect(error.message).not.toBe("");

    let thrown: unknown;
    try {
      toPrql(fixture.input, fixture.options);
    } catch (error) {
      thrown = error;
    }
    expect(thrown).toBeInstanceOf(JsonToPrqlError);
    expect((thrown as JsonToPrqlError).errors).toEqual(errors);
  });
});

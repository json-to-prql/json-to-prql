import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
import { describe, expect, it } from "vitest";
import { validate } from "../src/index.js";
import { loadFixtures, repositoryRoot } from "./fixtures.js";

const read = (path: string) => JSON.parse(readFileSync(join(repositoryRoot, path), "utf8"));

const ajv = new Ajv2020({
  strict: true,
  strictRequired: false,
  strictTypes: false,
  allowUnionTypes: true,
});
const schema = read("spec/v1/schema.json");
ajv.addSchema(schema);
const matchesSchema = ajv.getSchema(schema.$id) as (value: unknown) => boolean;

const structural = new Set<string>(
  (read("spec/v1/data/error-codes.json") as { code: string; structural: boolean }[])
    .filter((entry) => entry.structural)
    .map((entry) => entry.code),
);

// The library validates by hand (zero dependencies). These tests keep it in step with the schema.
describe("the hand-written validator agrees with the JSON Schema", () => {
  const fixtures = loadFixtures();

  it.each(fixtures.map((fixture) => [fixture.name, fixture] as const))("%s", (_name, fixture) => {
    const errors = validate(fixture.input, fixture.options);
    const valid = matchesSchema(fixture.input);

    // What the schema rejects, the library rejects.
    if (!valid) expect(errors).not.toEqual([]);
    // What the library accepts, the schema accepts.
    if (errors.length === 0) expect(valid).toBe(true);
    // A document whose only problems are structural is rejected by the schema too.
    if (errors.length > 0 && errors.every((error) => structural.has(error.code))) {
      expect(valid).toBe(false);
    }
  });
});

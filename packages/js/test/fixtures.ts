import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { Options } from "../src/index.js";

export interface Fixture {
  name: string;
  input: unknown;
  options?: Options;
  expectedPrql?: string;
  expectedErrors?: { code: string; path: string }[];
}

export const repositoryRoot = fileURLToPath(new URL("../../../", import.meta.url));

/** Reads the shared conformance suite in `fixtures/` at the repository root. */
export function loadFixtures(): Fixture[] {
  const base = join(repositoryRoot, "fixtures");
  const fixtures: Fixture[] = [];
  for (const area of readdirSync(base).sort()) {
    if (!statSync(join(base, area)).isDirectory()) continue;
    for (const name of readdirSync(join(base, area)).sort()) {
      const read = (file: string): string | undefined => {
        const path = join(base, area, name, file);
        return existsSync(path) ? readFileSync(path, "utf8") : undefined;
      };
      const json = (file: string): unknown => {
        const content = read(file);
        return content === undefined ? undefined : JSON.parse(content);
      };
      const fixture: Fixture = { name: `${area}/${name}`, input: json("input.json") };
      const options = json("options.json") as Options | undefined;
      const expectedPrql = read("expected.prql");
      const expectedErrors = json("expected-errors.json") as Fixture["expectedErrors"];
      if (options !== undefined) fixture.options = options;
      if (expectedPrql !== undefined) fixture.expectedPrql = expectedPrql;
      if (expectedErrors !== undefined) fixture.expectedErrors = expectedErrors;
      fixtures.push(fixture);
    }
  }
  return fixtures;
}

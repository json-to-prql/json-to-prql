import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { root } from "./data.mjs";

const FILES = [
  "input.json",
  "options.json",
  "fixture.json",
  "expected.prql",
  "expected-errors.json",
];
const DEFAULT_DIALECTS = ["sql.postgres"];

function readCase(directory, name) {
  const read = (file) => {
    const path = join(directory, file);
    return existsSync(path) ? readFileSync(path, "utf8") : undefined;
  };
  const json = (file) => {
    const content = read(file);
    return content === undefined ? undefined : JSON.parse(content);
  };
  const settings = json("fixture.json") ?? {};
  return {
    name,
    directory,
    files: readdirSync(directory),
    input: json("input.json"),
    options: json("options.json"),
    expectedPrql: read("expected.prql"),
    expectedErrors: json("expected-errors.json"),
    dialects: settings.dialects ?? DEFAULT_DIALECTS,
    // "error": the PRQL is what the library must produce, and prqlc must reject it.
    prqlc: settings.prqlc ?? "ok",
  };
}

/** Every fixture case, sorted by name: fixtures/<area>/<case>/. */
export function loadFixtures() {
  const base = join(root, "fixtures");
  const cases = [];
  for (const area of readdirSync(base).sort()) {
    if (!statSync(join(base, area)).isDirectory()) continue;
    for (const name of readdirSync(join(base, area)).sort()) {
      cases.push(readCase(join(base, area, name), `${area}/${name}`));
    }
  }
  return cases;
}

export const fixtureFiles = FILES;

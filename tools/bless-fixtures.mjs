// Rewrites expected.prql / expected-errors.json of every fixture with the output of the
// reference implementation (packages/js, built). Use it after changing the spec, then REVIEW the
// diff: this tool records what the library does, it does not know what is right.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { toPrql, validate } from "../packages/js/dist/index.js";
import { loadFixtures } from "./lib/fixtures.mjs";

let changed = 0;
for (const fixture of loadFixtures()) {
  const isError = fixture.expectedErrors !== undefined;
  const file = join(fixture.directory, isError ? "expected-errors.json" : "expected.prql");
  let content;
  if (isError) {
    const errors = validate(fixture.input, fixture.options).map(({ code, path }) => ({
      code,
      path,
    }));
    content = `${JSON.stringify(errors, null, 2)}\n`;
  } else {
    try {
      content = toPrql(fixture.input, fixture.options);
    } catch (error) {
      console.error(`${fixture.name}: ${error.message}`);
      process.exitCode = 1;
      continue;
    }
  }
  const current = isError
    ? `${JSON.stringify(fixture.expectedErrors, null, 2)}\n`
    : fixture.expectedPrql;
  if (content !== current) {
    writeFileSync(file, content);
    changed += 1;
    console.log(`updated ${fixture.name}`);
  }
}
console.log(`${changed} fixture(s) updated`);

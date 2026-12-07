// Checks the spec itself:
//   1. the generated files (schemas, TypeScript) are up to date with spec/v1/data;
//   2. both schemas compile;
//   3. the data lists have no repeats;
//   4. the reserved names really are rejected by the pinned prqlc, and ordinary names are not.
import { execFileSync } from "node:child_process";
import prqlc from "prqlc";
import { root, specData } from "./lib/data.mjs";
import { createValidators } from "./lib/schema.mjs";

const problems = [];

try {
  execFileSync(process.execPath, ["tools/generate.mjs", "--check"], { cwd: root, stdio: "pipe" });
} catch (error) {
  problems.push(`generated files are stale:\n${error.stderr}`);
}

try {
  createValidators();
} catch (error) {
  problems.push(`a schema does not compile: ${error.message}`);
}

const lists = {
  "error-codes": specData("error-codes").map((entry) => entry.code),
  functions: specData("functions").map((entry) => entry.name),
  "comparison-operators": specData("comparison-operators").map((entry) => entry.operator),
  "expression-operators": specData("expression-operators").map((entry) => entry.op),
  transforms: specData("transforms").map((entry) => entry.key),
  "reserved-names": specData("reserved-names").names,
};
for (const [name, values] of Object.entries(lists)) {
  if (new Set(values).size !== values.length) problems.push(`${name} has repeated entries`);
}
for (const type of specData("aggregations")) {
  const fn = specData("functions").find((entry) => entry.name === type);
  if (fn?.category !== "aggregate")
    problems.push(`aggregation ${type} is not an aggregate function`);
}

const compiles = (prql) => {
  try {
    prqlc.compile(prql);
    return true;
  } catch {
    return false;
  }
};
const asTable = (name) => `from ${name}\nselect {this.a}`;
const asLet = (name) => `let ${name} = (\n  from some_table\n)\n\nfrom ${name}\nselect {this.a}`;

for (const name of lists["reserved-names"]) {
  if (compiles(asTable(name)) && compiles(asLet(name))) {
    problems.push(
      `reserved name "${name}" compiles as a table and as a let: remove it from the list`,
    );
  }
}
// Names of the standard library that live inside modules are free at the top level.
for (const name of ["employees", "lower", "round", "now", "types", "version", "abs"]) {
  if (!compiles(asTable(name)) || !compiles(asLet(name))) {
    problems.push(
      `"${name}" does not compile as a table or let: it belongs in reserved-names.json`,
    );
  }
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log("spec ok");

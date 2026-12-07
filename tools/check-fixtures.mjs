// Checks the conformance suite itself, without any library:
//   1. every case is well-formed;
//   2. inputs and options agree with the JSON Schemas;
//   3. every expected.prql compiles with prqlc for its dialects;
//   4. every row of the spec tables is covered by at least one case.
// `--latest` only reports compilation (used by the scheduled job against the newest prqlc).
import prqlc from "prqlc";
import { specData } from "./lib/data.mjs";
import { fixtureFiles, loadFixtures } from "./lib/fixtures.mjs";
import { createValidators } from "./lib/schema.mjs";

const problems = [];
const fail = (fixture, message) => problems.push(`${fixture.name}: ${message}`);
const validators = createValidators();
const errorCodes = specData("error-codes");
const structural = new Set(
  errorCodes.filter((entry) => entry.structural).map((entry) => entry.code),
);
const knownCodes = new Set(errorCodes.map((entry) => entry.code));

function compile(prql, target) {
  const options = new prqlc.CompileOptions();
  options.target = target;
  options.format = false;
  options.signature_comment = false;
  try {
    prqlc.compile(prql, options);
    return undefined;
  } catch (error) {
    const message = typeof error === "string" ? error : (error?.message ?? String(error));
    return (
      message.split("\n").find((line) => line.includes("Error") || line.includes("──")) ?? message
    );
  }
}

function compare(a, b) {
  const [left, right] = [Array.from(a), Array.from(b)];
  for (let index = 0; index < Math.min(left.length, right.length); index += 1) {
    const difference = left[index].codePointAt(0) - right[index].codePointAt(0);
    if (difference !== 0) return difference;
  }
  return left.length - right.length;
}

function checkShape(fixture) {
  for (const file of fixture.files) {
    if (!fixtureFiles.includes(file)) fail(fixture, `unexpected file ${file}`);
  }
  if (fixture.input === undefined) fail(fixture, "missing input.json");
  if ((fixture.expectedPrql === undefined) === (fixture.expectedErrors === undefined)) {
    fail(fixture, "needs exactly one of expected.prql and expected-errors.json");
  }
  if (fixture.options !== undefined && !validators.options(fixture.options)) {
    fail(fixture, `options.json: ${validators.errorsText(validators.options.errors)}`);
  }
}

function checkSuccess(fixture) {
  if (!validators.document(fixture.input)) {
    fail(
      fixture,
      `input.json does not match the schema: ${validators.errorsText(validators.document.errors)}`,
    );
  }
  if (!fixture.expectedPrql.endsWith("\n") || fixture.expectedPrql.endsWith("\n\n")) {
    fail(fixture, "expected.prql must end with exactly one line break");
  }
  for (const dialect of fixture.dialects) {
    const error = compile(fixture.expectedPrql, dialect);
    if (fixture.prqlc === "error" ? error === undefined : error !== undefined) {
      fail(
        fixture,
        fixture.prqlc === "error"
          ? `prqlc accepted it (${dialect})`
          : `prqlc (${dialect}): ${error}`,
      );
    }
  }
}

function checkErrors(fixture) {
  const errors = fixture.expectedErrors;
  if (!Array.isArray(errors) || errors.length === 0) {
    fail(fixture, "expected-errors.json must list at least one error");
    return;
  }
  errors.forEach((error, index) => {
    if (!knownCodes.has(error.code)) fail(fixture, `unknown error code ${error.code}`);
    if (Object.keys(error).sort().join() !== "code,path")
      fail(fixture, "an error has only code and path");
    const previous = errors[index - 1];
    if (previous) {
      const order = compare(previous.path, error.path) || compare(previous.code, error.code);
      if (order >= 0) fail(fixture, "errors must be sorted by path, then code, without repeats");
    }
  });
  // A document with only structural problems must also be rejected by the schema.
  const valid = validators.document(fixture.input);
  if (valid && errors.every((error) => structural.has(error.code))) {
    fail(fixture, "the schema accepts a document that only has structural errors");
  }
}

function collect(value, visit) {
  if (Array.isArray(value)) {
    for (const item of value) collect(item, visit);
  } else if (typeof value === "object" && value !== null) {
    visit(value);
    for (const child of Object.values(value)) collect(child, visit);
  }
}

function coverage(fixtures) {
  const used = new Set();
  for (const fixture of fixtures.filter((entry) => entry.expectedPrql !== undefined)) {
    collect(fixture.input, (node) => {
      for (const key of Object.keys(node)) used.add(`key:${key}`);
      for (const key of ["operator", "op", "fn", "type", "unit", "to", "side", "by"]) {
        if (typeof node[key] === "string") used.add(`${key}:${node[key]}`);
      }
      if (node.interval) used.add(`interval:${node.interval.unit}`);
    });
    for (const key of Object.keys(fixture.options?.policy ?? {})) used.add(`policy:${key}`);
  }
  for (const fixture of fixtures.filter((entry) => Array.isArray(entry.expectedErrors))) {
    for (const error of fixture.expectedErrors) used.add(`code:${error.code}`);
  }
  const expected = [
    ...specData("transforms").map((entry) => `key:${entry.key}`),
    ...[
      "rows",
      "range",
      "expanding",
      "rolling",
      "records",
      "columns",
      "ref",
      "table",
      "let",
      "case",
      "cast",
      "concat",
      "prql",
    ].map((key) => `key:${key}`),
    ...specData("comparison-operators").map((entry) => `operator:${entry.operator}`),
    ...specData("expression-operators").map((entry) => `op:${entry.op}`),
    ...specData("functions").map((entry) => `fn:${entry.name}`),
    ...specData("aggregations").map((name) => `type:${name}`),
    ...specData("interval-units").map((name) => `interval:${name}`),
    ...specData("cast-types").map((name) => `to:${name}`),
    ...specData("join-sides").map((name) => `side:${name}`),
    ...errorCodes.map((entry) => `code:${entry.code}`),
    ...[
      "allowed_sources",
      "required_filters",
      "allowed_functions",
      "max_take",
      "clamp_take",
      "default_take",
      "max_depth",
      "max_joins",
      "allow_raw_prql",
      "allow_inline_data",
    ].map((key) => `policy:${key}`),
  ];
  return expected.filter((entry) => !used.has(entry));
}

const latest = process.argv.includes("--latest");
const fixtures = loadFixtures();
for (const fixture of fixtures) {
  checkShape(fixture);
  if (fixture.expectedPrql !== undefined && fixture.input !== undefined) checkSuccess(fixture);
  if (fixture.expectedErrors !== undefined && fixture.input !== undefined) checkErrors(fixture);
}
if (!latest) {
  for (const missing of coverage(fixtures)) problems.push(`not covered by any fixture: ${missing}`);
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  console.error(`\n${problems.length} problem(s) in ${fixtures.length} fixtures`);
  process.exit(1);
}
console.log(`${fixtures.length} fixtures ok`);

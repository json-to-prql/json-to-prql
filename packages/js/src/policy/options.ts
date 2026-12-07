import type { Condition } from "../ast.js";
import { JsonToPrqlOptionsError, Report } from "../errors.js";
import { functions } from "../generated/constants.js";
import type { Options } from "../generated/document.js";
import { conditionAt } from "../parse/expression.js";
import { isRecord, keysOf } from "../parse/reader.js";
import { identifier } from "../utils/identifier/identifier.js";
import { number } from "../utils/number/number.js";
import { DEFAULT_MAX_DEPTH, type Settings, settings } from "./settings.js";

const OPTION_KEYS = ["target", "comments", "policy"];
const POLICY_KEYS = [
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
  "allow_backslashes",
];
const FUNCTION_NAMES: ReadonlySet<string> = new Set(functions.map((fn) => fn.name));

function fail(message: string): never {
  throw new JsonToPrqlOptionsError(`Invalid options: ${message}`);
}

function known(value: Record<string, unknown>, allowed: readonly string[], where: string): void {
  for (const key of keysOf(value)) {
    if (!allowed.includes(key)) fail(`unknown key "${key}" in ${where}`);
  }
}

function flag(value: unknown, name: string): boolean {
  if (value === undefined) return false;
  if (typeof value !== "boolean") fail(`"${name}" must be a boolean`);
  return value;
}

function integer(value: unknown, name: string, minimum: number): number | undefined {
  if (value === undefined) return undefined;
  if (!number.is.integer(value) || value < minimum) {
    fail(`"${name}" must be an integer of at least ${minimum}`);
  }
  return value;
}

function array(value: unknown, name: string): unknown[] {
  if (!Array.isArray(value)) fail(`"${name}" must be an array`);
  return value;
}

function segments(parts: unknown[], where: string): string[] {
  if (!parts.every((part) => typeof part === "string" && identifier.is.valid(part))) {
    fail(`${where} has an invalid table name`);
  }
  return parts as string[];
}

function table(entry: unknown, where: string): string[] {
  if (typeof entry === "string") {
    const parts = entry.split(".");
    if (parts.length > 3) fail(`${where} has an invalid table name`);
    return segments(parts, where);
  }
  if (!isRecord(entry) || entry.table === undefined) fail(`${where} must name a table`);
  if (entry.database !== undefined && entry.schema === undefined) {
    fail(`${where}: "database" needs "schema"`);
  }
  const parts = [entry.database, entry.schema, entry.table].filter((part) => part !== undefined);
  return segments(parts, where);
}

function allowedSources(value: unknown): Settings["allowedSources"] {
  const seen: string[][] = [];
  return array(value, "allowed_sources").map((entry, index) => {
    const where = `allowed_sources[${index}]`;
    const path = table(entry, where);
    if (seen.some((other) => settings.is.sameTable(other, path))) {
      fail(`${where} repeats a table`);
    }
    seen.push(path);
    if (!isRecord(entry)) return { path };
    known(entry, ["table", "schema", "database", "columns"], where);
    if (entry.columns === undefined) return { path };
    const columns = array(entry.columns, `${where}.columns`);
    const valid = columns.every(
      (column) => typeof column === "string" && identifier.is.valid(column),
    );
    if (columns.length === 0 || !valid || new Set(columns).size !== columns.length) {
      fail(`${where}.columns must be a non-empty list of distinct column names`);
    }
    return { path, columns: columns as string[] };
  });
}

function requiredFilters(value: unknown): Settings["requiredFilters"] {
  return array(value, "required_filters").map((entry, index) => {
    const where = `required_filters[${index}]`;
    const path = table(entry, where);
    if (!isRecord(entry)) fail(`${where} must be an object with "table" and "filter"`);
    known(entry, ["table", "schema", "database", "filter"], where);
    const report = new Report();
    const condition = conditionAt(
      {
        report,
        settings: settings.trusted(),
        letNames: new Set(),
        visibleLets: new Set(),
        joins: { count: 0 },
      },
      entry.filter,
      [],
    );
    const [problem] = report.list();
    if (problem || !condition) {
      fail(`${where}.filter is not a valid condition: ${problem?.message} at "${problem?.path}"`);
    }
    return { path, condition: condition as Condition };
  });
}

/** Validates the options given by the back end. Throws `JsonToPrqlOptionsError` on a mistake. */
export function readOptions(options: Options | undefined): Settings {
  if (options === undefined)
    return {
      ...settings.trusted(),
      allowRawPrql: false,
      allowInlineData: false,
      allowBackslashes: false,
    };
  if (!isRecord(options)) fail("expected an object");
  known(options, OPTION_KEYS, "options");
  const policy = options.policy === undefined ? {} : options.policy;
  if (!isRecord(policy)) fail('"policy" must be an object');
  known(policy, POLICY_KEYS, "policy");

  const { target } = options;
  if (target !== undefined && (typeof target !== "string" || !/^sql\.[a-z]+$/.test(target))) {
    fail('"target" must look like "sql.postgres"');
  }
  let allowedFunctions: Set<string> | undefined;
  if (policy.allowed_functions !== undefined) {
    const names = array(policy.allowed_functions, "allowed_functions");
    for (const name of names) {
      if (typeof name !== "string" || !FUNCTION_NAMES.has(name)) {
        fail(`"allowed_functions" has an unknown function ${JSON.stringify(name)}`);
      }
    }
    allowedFunctions = new Set(names as string[]);
  }
  const sources =
    policy.allowed_sources === undefined ? undefined : allowedSources(policy.allowed_sources);
  const maxTake = integer(policy.max_take, "max_take", 1);
  const defaultTake = integer(policy.default_take, "default_take", 1);
  const maxJoins = integer(policy.max_joins, "max_joins", 0);
  if (maxTake !== undefined && defaultTake !== undefined && defaultTake > maxTake) {
    fail('"default_take" cannot be larger than "max_take"');
  }
  return {
    comments: flag(options.comments, "comments"),
    requiredFilters:
      policy.required_filters === undefined ? [] : requiredFilters(policy.required_filters),
    clampTake: flag(policy.clamp_take, "clamp_take"),
    maxDepth: integer(policy.max_depth, "max_depth", 1) ?? DEFAULT_MAX_DEPTH,
    allowRawPrql: flag(policy.allow_raw_prql, "allow_raw_prql"),
    allowInlineData: flag(policy.allow_inline_data, "allow_inline_data"),
    allowBackslashes: flag(policy.allow_backslashes, "allow_backslashes"),
    ...(target === undefined ? {} : { target }),
    ...(sources ? { allowedSources: sources } : {}),
    ...(allowedFunctions ? { allowedFunctions } : {}),
    ...(maxTake === undefined ? {} : { maxTake }),
    ...(defaultTake === undefined ? {} : { defaultTake }),
    ...(maxJoins === undefined ? {} : { maxJoins }),
  };
}

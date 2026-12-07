import type { Path, Report } from "../errors.js";
import type { Settings } from "../policy/settings.js";
import { identifier } from "../utils/identifier/identifier.js";

export interface Context {
  report: Report;
  settings: Settings;
  /** Every `let` name of the document, to catch a table that would silently resolve to one. */
  letNames: ReadonlySet<string>;
  /** The `let` names a `ref` may point to at the current position. */
  visibleLets: ReadonlySet<string>;
  joins: { count: number };
}

export type Record_ = Record<string, unknown>;

export function isRecord(value: unknown): value is Record_ {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Keys that are present. A key set to `undefined` in a decoded object counts as absent. */
export function keysOf(value: Record_): string[] {
  return Object.keys(value).filter((key) => value[key] !== undefined);
}

export function describe(value: unknown): string {
  if (value === null) return "null";
  if (Array.isArray(value)) return "an array";
  return typeof value === "object" ? "an object" : `a ${typeof value}`;
}

/**
 * Checks the keys of an object: reports unknown keys (at the key) and missing required keys
 * (at the object). Returns false when a required key is missing.
 */
export function shape(
  context: Context,
  value: Record_,
  path: Path,
  allowed: readonly string[],
  required: readonly string[] = [],
): boolean {
  for (const key of keysOf(value)) {
    if (!allowed.includes(key)) {
      context.report.add("invalid_document", [...path, key], `Unknown key "${key}"`);
    }
  }
  let complete = true;
  for (const key of required) {
    if (value[key] === undefined) {
      context.report.add("invalid_document", path, `Missing required key "${key}"`);
      complete = false;
    }
  }
  return complete;
}

/** A non-empty array, or undefined after reporting. */
export function listAt(context: Context, value: unknown, path: Path): unknown[] | undefined {
  if (!Array.isArray(value)) {
    context.report.add("invalid_document", path, `Expected an array, found ${describe(value)}`);
    return undefined;
  }
  if (value.length === 0) {
    context.report.add("invalid_document", path, "Expected at least one item");
    return undefined;
  }
  // A decoded array may have holes; `Array.from` turns them into `undefined` items.
  return Array.from(value);
}

/** A single identifier segment (alias, `let` name, column of `using`), or undefined. */
export function nameAt(context: Context, value: unknown, path: Path): string | undefined {
  if (typeof value !== "string") {
    context.report.add("invalid_document", path, `Expected a string, found ${describe(value)}`);
    return undefined;
  }
  if (!identifier.is.valid(value)) {
    context.report.add("invalid_identifier", path, `"${value}" cannot be used as a name`);
    return undefined;
  }
  return value;
}

/**
 * A column reference such as "salary" or "e.salary", split on dots. A column without a relation
 * is prefixed with `root` (`this`, or `that` for the right side of a join).
 */
export function columnAt(
  context: Context,
  value: unknown,
  path: Path,
  root = "this",
): string[] | undefined {
  if (typeof value !== "string") {
    context.report.add("invalid_document", path, `Expected a string, found ${describe(value)}`);
    return undefined;
  }
  const segments = value.split(".");
  if (!segments.every(identifier.is.valid)) {
    context.report.add("invalid_identifier", path, `"${value}" is not a valid column reference`);
    return undefined;
  }
  return segments.length === 1 ? [root, ...segments] : segments;
}

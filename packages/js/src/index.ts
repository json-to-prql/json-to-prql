import { emitDocument } from "./emit/document.js";
import { JsonToPrqlError, Report, type ValidationError } from "./errors.js";
import type { Options } from "./generated/document.js";
import { documentAt } from "./parse/document.js";
import { applyPolicy } from "./policy/apply.js";
import { readOptions } from "./policy/options.js";

export { JsonToPrqlError, JsonToPrqlOptionsError, type ValidationError } from "./errors.js";
export type { ErrorCode } from "./generated/constants.js";
export type * from "./generated/document.js";

function run(
  input: unknown,
  options: Options | undefined,
): { prql?: string; errors: ValidationError[] } {
  const settings = readOptions(options);
  const report = new Report();
  let value = input;
  if (typeof input === "string") {
    try {
      value = JSON.parse(input);
    } catch {
      report.add("invalid_document", [], "The input is not valid JSON");
      return { errors: report.list() };
    }
  }
  const document = documentAt(value, settings, report);
  if (!document) return { errors: report.list() };
  return { prql: emitDocument(applyPolicy(document, settings), settings), errors: [] };
}

/**
 * Checks a document without generating anything.
 *
 * @param input A JSON string, or the already decoded value.
 * @param options Back-end options. The policy can add errors (for example a table that is not allowed).
 * @returns Every error found, ordered by path and then by code. Empty when the document is valid.
 * @throws {JsonToPrqlOptionsError} When `options` is malformed.
 */
export function validate(input: unknown, options?: Options): ValidationError[] {
  return run(input, options).errors;
}

/**
 * Turns a document into PRQL text. Compile the result with `prqlc` to get SQL.
 *
 * @param input A JSON string, or the already decoded value.
 * @param options Back-end options: `policy`, `target` and `comments`.
 * @throws {JsonToPrqlError} When the document is invalid; `error.errors` lists every problem.
 * @throws {JsonToPrqlOptionsError} When `options` is malformed.
 */
export function toPrql(input: unknown, options?: Options): string {
  const result = run(input, options);
  if (result.prql === undefined) throw new JsonToPrqlError(result.errors);
  return result.prql;
}

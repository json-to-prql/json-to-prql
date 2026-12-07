import type { Condition, Expr } from "../ast.js";
import type { Path } from "../errors.js";
import {
  castTypes,
  comparisonOperators,
  dateUnits,
  expressionOperators,
  functions,
  intervalUnits,
} from "../generated/constants.js";
import { identifier } from "../utils/identifier/identifier.js";
import { number } from "../utils/number/number.js";
import { temporal } from "../utils/temporal/temporal.js";
import { text } from "../utils/text/text.js";
import {
  type Context,
  columnAt,
  describe,
  isRecord,
  keysOf,
  listAt,
  type Record_,
  shape,
} from "./reader.js";

type FunctionDefinition = (typeof functions)[number];
type ArgumentDefinition = {
  name: string;
  kind: string;
  optional?: boolean;
  default?: number;
  min?: number;
  values?: string;
  emit?: string;
};

const FUNCTIONS = new Map<string, FunctionDefinition>(functions.map((fn) => [fn.name, fn]));
const OPERATORS = new Map(expressionOperators.map((entry) => [entry.op as string, entry]));
const COMPARISONS = new Map(comparisonOperators.map((entry) => [entry.operator as string, entry]));
const ENUMS: Record<string, readonly string[]> = { "date-units": dateUnits };

const EXPRESSION_KEYS = [
  "field",
  "date",
  "time",
  "timestamp",
  "interval",
  "op",
  "fn",
  "case",
  "cast",
  "concat",
  "prql",
] as const;

const TEMPORAL = {
  date: temporal.is.date,
  time: temporal.is.time,
  timestamp: temporal.is.timestamp,
};
const TEXT_OPERATORS: Record<string, { prql: string; insensitive: boolean }> = {
  contains: { prql: "text.contains", insensitive: false },
  starts_with: { prql: "text.starts_with", insensitive: false },
  ends_with: { prql: "text.ends_with", insensitive: false },
  icontains: { prql: "text.contains", insensitive: true },
  istarts_with: { prql: "text.starts_with", insensitive: true },
  iends_with: { prql: "text.ends_with", insensitive: true },
};

const NULL: Expr = { kind: "literal", value: null };

function stringAt(context: Context, value: string, path: Path): Expr | undefined {
  if (text.has.loneSurrogate(value)) {
    context.report.add("invalid_literal", path, "The string contains a lone surrogate");
    return undefined;
  }
  if (text.has.unsafeQuote(value)) {
    context.report.add(
      "invalid_literal",
      path,
      "A string cannot contain two single quotes in a row, or a backslash and a single quote",
    );
    return undefined;
  }
  if (text.has.backslash(value) && !context.settings.allowBackslashes) {
    context.report.add("invalid_literal", path, "Backslashes in strings are not enabled");
    return undefined;
  }
  return { kind: "literal", value };
}

function numberAt(context: Context, value: number, path: Path): Expr | undefined {
  if (!number.is.representable(value)) {
    context.report.add(
      "invalid_literal",
      path,
      "The number must be finite, and an integer must be within ±(2^53 − 1)",
    );
    return undefined;
  }
  return { kind: "literal", value };
}

function temporalAt(
  context: Context,
  value: Record_,
  key: keyof typeof TEMPORAL,
  path: Path,
): Expr | undefined {
  shape(context, value, path, [key]);
  const raw = value[key];
  if (typeof raw !== "string") {
    context.report.add(
      "invalid_document",
      [...path, key],
      `Expected a string, found ${describe(raw)}`,
    );
    return undefined;
  }
  if (!TEMPORAL[key](raw)) {
    context.report.add("invalid_literal", [...path, key], `"${raw}" is not a valid ${key}`);
    return undefined;
  }
  return { kind: "temporal", value: raw };
}

/** A value of inline data or of a literal position: a primitive or a date/time/timestamp. */
export function literalAt(context: Context, value: unknown, path: Path): Expr | undefined {
  if (value === null || typeof value === "boolean") return { kind: "literal", value };
  if (typeof value === "string") return stringAt(context, value, path);
  if (typeof value === "number") return numberAt(context, value, path);
  if (isRecord(value)) {
    const [key, ...rest] = keysOf(value);
    if (rest.length === 0 && (key === "date" || key === "time" || key === "timestamp")) {
      return temporalAt(context, value, key, path);
    }
  }
  context.report.add("invalid_document", path, "Expected a literal value");
  return undefined;
}

function argumentAt(
  context: Context,
  definition: ArgumentDefinition,
  value: unknown,
  path: Path,
): Expr | undefined {
  if (definition.kind === "expr") return expressionAt(context, value, path);
  if (definition.kind === "integer") {
    if (number.is.integer(value) && value >= (definition.min ?? Number.MIN_SAFE_INTEGER)) {
      return { kind: "literal", value };
    }
    context.report.add(
      "invalid_arguments",
      path,
      `"${definition.name}" must be an integer literal`,
    );
    return undefined;
  }
  if (definition.kind === "string") {
    if (typeof value === "string") return stringAt(context, value, path);
    context.report.add("invalid_arguments", path, `"${definition.name}" must be a string literal`);
    return undefined;
  }
  const values = ENUMS[definition.values ?? ""] ?? [];
  if (typeof value === "string" && values.includes(value)) {
    return definition.emit === "bare" ? { kind: "bare", text: value } : { kind: "literal", value };
  }
  context.report.add(
    "invalid_arguments",
    path,
    `"${definition.name}" must be one of: ${values.join(", ")}`,
  );
  return undefined;
}

function assemble(definition: FunctionDefinition, args: Expr[]): Expr {
  const tokens: Expr[] = definition.emit.map((token: string) =>
    token.startsWith("$") ? (args[Number(token.slice(1))] as Expr) : { kind: "bare", text: token },
  );
  if (definition.form === "const") return { kind: "constant", prql: definition.prql };
  if (definition.form === "call") return { kind: "call", prql: definition.prql, args: tokens };
  return { kind: "pipe", prql: definition.prql, subject: args[0] as Expr, args: tokens };
}

function permitted(context: Context, name: string, path: Path): boolean {
  const allowed = context.settings.allowedFunctions;
  if (!allowed || allowed.has(name)) return true;
  context.report.add("function_not_allowed", path, `Function "${name}" is not allowed`);
  return false;
}

function functionAt(context: Context, value: Record_, path: Path): Expr | undefined {
  shape(context, value, path, ["fn", "args"]);
  const definition = typeof value.fn === "string" ? FUNCTIONS.get(value.fn) : undefined;
  if (!definition) {
    context.report.add(
      "unknown_function",
      [...path, "fn"],
      `Unknown function ${JSON.stringify(value.fn)}`,
    );
    return undefined;
  }
  if (!permitted(context, definition.name, [...path, "fn"])) return undefined;
  const raw = value.args === undefined ? [] : value.args;
  if (!Array.isArray(raw)) {
    context.report.add("invalid_document", [...path, "args"], "Expected an array");
    return undefined;
  }
  const expected: readonly ArgumentDefinition[] = definition.args;
  const required = expected.filter((argument) => !argument.optional).length;
  if (raw.length < required || raw.length > expected.length) {
    const count =
      required === expected.length ? `${required}` : `${required} to ${expected.length}`;
    context.report.add(
      "invalid_arguments",
      path,
      `"${definition.name}" takes ${count} argument(s), found ${raw.length}`,
    );
    return undefined;
  }
  const args = expected.map((argument, index) =>
    index < raw.length
      ? argumentAt(context, argument, raw[index], [...path, "args", index])
      : ({ kind: "literal", value: argument.default ?? null } as Expr),
  );
  return args.includes(undefined) ? undefined : assemble(definition, args as Expr[]);
}

/** `{ "type": "sum", "field": ... }`: the aggregation shorthand of `aggregate` and `derive`. */
export function aggregationAt(
  context: Context,
  type: unknown,
  operand: Expr | undefined,
  hasOperand: boolean,
  path: Path,
): Expr | undefined {
  const definition = typeof type === "string" ? FUNCTIONS.get(type) : undefined;
  if (definition?.category !== "aggregate") {
    context.report.add(
      "unknown_function",
      [...path, "type"],
      `Unknown aggregation ${JSON.stringify(type)}`,
    );
    return undefined;
  }
  if (!permitted(context, definition.name, [...path, "type"])) return undefined;
  if (hasOperand !== definition.args.length > 0) {
    const rule = hasOperand ? "does not take" : "needs";
    context.report.add("invalid_arguments", path, `"${definition.name}" ${rule} "field" or "expr"`);
    return undefined;
  }
  if (hasOperand && !operand) return undefined;
  return assemble(definition, operand ? [operand] : []);
}

function operatorAt(context: Context, value: Record_, path: Path): Expr | undefined {
  if (!shape(context, value, path, ["op", "args"], ["op", "args"])) return undefined;
  const definition = typeof value.op === "string" ? OPERATORS.get(value.op) : undefined;
  if (!definition) {
    context.report.add(
      "unknown_operator",
      [...path, "op"],
      `Unknown operator ${JSON.stringify(value.op)}`,
    );
    return undefined;
  }
  const raw = listAt(context, value.args, [...path, "args"]);
  if (!raw) return undefined;
  if (raw.length < definition.min || raw.length > (definition.max ?? raw.length)) {
    context.report.add(
      "invalid_arguments",
      path,
      `Operator "${definition.op}" does not take ${raw.length} argument(s)`,
    );
    return undefined;
  }
  const args = raw.map((item, index) => expressionAt(context, item, [...path, "args", index]));
  if (args.includes(undefined)) return undefined;
  return {
    kind: "operator",
    symbol: definition.prql,
    unary: definition.max === 1,
    args: args as Expr[],
  };
}

function caseAt(context: Context, value: Record_, path: Path): Expr | undefined {
  shape(context, value, path, ["case", "else"]);
  const raw = listAt(context, value.case, [...path, "case"]);
  if (!raw) return undefined;
  const branches = raw.map((item, index) => {
    const at = [...path, "case", index];
    if (!isRecord(item)) {
      context.report.add("invalid_document", at, `Expected an object, found ${describe(item)}`);
      return undefined;
    }
    if (!shape(context, item, at, ["when", "then"], ["when", "then"])) return undefined;
    const when = conditionAt(context, item.when, [...at, "when"]);
    const then = expressionAt(context, item.then, [...at, "then"]);
    return when && then ? { when, then } : undefined;
  });
  const otherwise =
    value.else === undefined ? undefined : expressionAt(context, value.else, [...path, "else"]);
  if (branches.includes(undefined) || (value.else !== undefined && !otherwise)) return undefined;
  const result = { kind: "case" as const, branches: branches as { when: Condition; then: Expr }[] };
  return otherwise ? { ...result, otherwise } : result;
}

function castAt(context: Context, value: Record_, path: Path): Expr | undefined {
  if (!shape(context, value, path, ["cast", "to"], ["cast", "to"])) return undefined;
  const expr = expressionAt(context, value.cast, [...path, "cast"]);
  if (typeof value.to !== "string" || !(castTypes as readonly string[]).includes(value.to)) {
    context.report.add(
      "invalid_document",
      [...path, "to"],
      `Unknown type ${JSON.stringify(value.to)}`,
    );
    return undefined;
  }
  return expr ? { kind: "cast", expr, to: value.to } : undefined;
}

function concatAt(context: Context, value: Record_, path: Path): Expr | undefined {
  shape(context, value, path, ["concat"]);
  const raw = listAt(context, value.concat, [...path, "concat"]);
  if (!raw) return undefined;
  const parts = raw.map((item, index) => {
    const at = [...path, "concat", index];
    if (typeof item === "string") {
      return stringAt(context, item, at) ? item : undefined;
    }
    if (isRecord(item) && shape(context, item, at, ["field"], ["field"])) {
      const column = columnAt(context, item.field, [...at, "field"]);
      if (column && !column.every(identifier.is.interpolable)) {
        context.report.add(
          "invalid_identifier",
          [...at, "field"],
          'A column inside "concat" cannot contain ", { or }',
        );
        return undefined;
      }
      return column;
    }
    if (!isRecord(item)) {
      context.report.add("invalid_document", at, 'Expected a string or { "field" }');
    }
    return undefined;
  });
  if (parts.includes(undefined)) return undefined;
  return { kind: "concat", parts: parts as (string | string[])[] };
}

function intervalAt(context: Context, value: Record_, path: Path): Expr | undefined {
  shape(context, value, path, ["interval"]);
  const at = [...path, "interval"];
  const interval = value.interval;
  if (!isRecord(interval)) {
    context.report.add("invalid_document", at, `Expected an object, found ${describe(interval)}`);
    return undefined;
  }
  if (!shape(context, interval, at, ["value", "unit"], ["value", "unit"])) return undefined;
  const unit = interval.unit;
  let valid = true;
  if (!number.is.integer(interval.value)) {
    context.report.add("invalid_document", [...at, "value"], "Expected an integer");
    valid = false;
  }
  if (typeof unit !== "string" || !(intervalUnits as readonly string[]).includes(unit)) {
    context.report.add("invalid_document", [...at, "unit"], `Unknown unit ${JSON.stringify(unit)}`);
    valid = false;
  }
  return valid
    ? { kind: "interval", value: interval.value as number, unit: unit as string }
    : undefined;
}

function rawAt(context: Context, value: Record_, path: Path): Expr | undefined {
  shape(context, value, path, ["prql"]);
  if (!context.settings.allowRawPrql) {
    context.report.add("raw_prql_disabled", path, "Raw PRQL is not enabled");
    return undefined;
  }
  if (typeof value.prql !== "string" || value.prql.length === 0) {
    context.report.add("invalid_document", [...path, "prql"], "Expected a non-empty string");
    return undefined;
  }
  return { kind: "raw", prql: value.prql };
}

export function expressionAt(context: Context, value: unknown, path: Path): Expr | undefined {
  if (value === null || typeof value === "boolean") return { kind: "literal", value };
  if (typeof value === "string") return stringAt(context, value, path);
  if (typeof value === "number") return numberAt(context, value, path);
  if (!isRecord(value)) {
    context.report.add(
      "invalid_document",
      path,
      `Expected an expression, found ${describe(value)}`,
    );
    return undefined;
  }
  const kinds = EXPRESSION_KEYS.filter((key) => value[key] !== undefined);
  if (kinds.length !== 1) {
    const problem = kinds.length === 0 ? "Unknown expression" : "Ambiguous expression";
    context.report.add(
      "invalid_document",
      path,
      `${problem}: expected exactly one of ${EXPRESSION_KEYS.join(", ")}`,
    );
    return undefined;
  }
  switch (kinds[0]) {
    case "field": {
      shape(context, value, path, ["field"]);
      const column = columnAt(context, value.field, [...path, "field"]);
      return column ? { kind: "column", path: column } : undefined;
    }
    case "date":
    case "time":
    case "timestamp":
      return temporalAt(context, value, kinds[0], path);
    case "interval":
      return intervalAt(context, value, path);
    case "op":
      return operatorAt(context, value, path);
    case "fn":
      return functionAt(context, value, path);
    case "case":
      return caseAt(context, value, path);
    case "cast":
      return castAt(context, value, path);
    case "concat":
      return concatAt(context, value, path);
    default:
      return rawAt(context, value, path);
  }
}

function logicalAt(
  context: Context,
  value: Record_,
  key: "and" | "or",
  path: Path,
): Condition | undefined {
  shape(context, value, path, [key]);
  const raw = listAt(context, value[key], [...path, key]);
  if (!raw) return undefined;
  const items = raw.map((item, index) => conditionAt(context, item, [...path, key, index]));
  if (items.includes(undefined)) return undefined;
  return all(key, items as Condition[]);
}

/** Joins conditions with `and` / `or`; a single condition stays as it is. */
export function all(kind: "and" | "or", items: Condition[]): Condition {
  return items.length === 1 ? (items[0] as Condition) : { kind, items };
}

function comparisonAt(context: Context, value: Record_, path: Path): Condition | undefined {
  shape(context, value, path, ["field", "expr", "operator", "value"]);
  const hasField = value.field !== undefined;
  if (hasField === (value.expr !== undefined)) {
    context.report.add("invalid_document", path, 'Expected exactly one of "field" and "expr"');
    return undefined;
  }
  const column = hasField ? columnAt(context, value.field, [...path, "field"]) : undefined;
  const left: Expr | undefined = hasField
    ? column && { kind: "column", path: column }
    : expressionAt(context, value.expr, [...path, "expr"]);
  const definition =
    typeof value.operator === "string" ? COMPARISONS.get(value.operator) : undefined;
  if (!definition) {
    context.report.add(
      "unknown_operator",
      [...path, "operator"],
      `Unknown operator ${JSON.stringify(value.operator)}`,
    );
    return undefined;
  }
  const operator = definition.operator as string;
  const at = [...path, "value"];
  const mismatch = (message: string, where: Path = at): undefined => {
    context.report.add("invalid_operator_value", where, `Operator "${operator}" ${message}`);
    return undefined;
  };

  if (definition.value === "none") {
    if (value.value !== undefined) return mismatch("does not take a value");
    return (
      left && { kind: "compare", left, symbol: operator === "is_null" ? "==" : "!=", right: NULL }
    );
  }
  if (value.value === undefined) return mismatch("needs a value", path);

  if (definition.value === "expr") {
    const right = expressionAt(context, value.value, at);
    return left && right ? { kind: "compare", left, symbol: operator, right } : undefined;
  }
  if (definition.value === "list") {
    if (!Array.isArray(value.value) || value.value.length === 0) {
      return mismatch("expects a non-empty list");
    }
    const items = Array.from(value.value, (item, index) =>
      expressionAt(context, item, [...at, index]),
    );
    if (!left || items.includes(undefined)) return undefined;
    return { kind: "in", left, items: items as Expr[], negated: operator === "not_in" };
  }
  if (definition.value === "range") {
    const range = value.value;
    if (!Array.isArray(range) || range.length !== 2 || (range[0] === null && range[1] === null)) {
      return mismatch("expects [min, max], with at most one of them null");
    }
    const [min, max] = Array.from(range, (bound, index) =>
      bound === null ? null : expressionAt(context, bound, [...at, index]),
    );
    if (!left || min === undefined || max === undefined) return undefined;
    return { kind: "between", left, ...(min ? { min } : {}), ...(max ? { max } : {}) };
  }
  if (typeof value.value !== "string") return mismatch("expects a string");
  if (!stringAt(context, value.value, at) || !left) return undefined;
  if (operator === "regex") {
    return { kind: "compare", left, symbol: "~=", right: { kind: "literal", value: value.value } };
  }
  return {
    kind: "text",
    left,
    value: value.value,
    ...(TEXT_OPERATORS[operator] as { prql: string; insensitive: boolean }),
  };
}

export function conditionAt(context: Context, value: unknown, path: Path): Condition | undefined {
  if (!isRecord(value)) {
    context.report.add("invalid_document", path, `Expected a condition, found ${describe(value)}`);
    return undefined;
  }
  if (value.and !== undefined) return logicalAt(context, value, "and", path);
  if (value.or !== undefined) return logicalAt(context, value, "or", path);
  if (value.not !== undefined) {
    shape(context, value, path, ["not"]);
    const item = conditionAt(context, value.not, [...path, "not"]);
    return item && { kind: "not", item };
  }
  if (value.operator !== undefined) return comparisonAt(context, value, path);
  if (value.expr !== undefined) {
    shape(context, value, path, ["expr"]);
    const expr = expressionAt(context, value.expr, [...path, "expr"]);
    return expr && { kind: "expr", expr };
  }
  context.report.add("invalid_document", path, "Unknown condition");
  return undefined;
}

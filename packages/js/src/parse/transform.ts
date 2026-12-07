import type { Column, Condition, Expr, Frame, Transform } from "../ast.js";
import type { Path } from "../errors.js";
import { joinSides, transforms as transformTable } from "../generated/constants.js";
import { number } from "../utils/number/number.js";
import { aggregationAt, all, conditionAt, expressionAt } from "./expression.js";
import {
  type Context,
  columnAt,
  describe,
  isRecord,
  keysOf,
  listAt,
  nameAt,
  type Record_,
  shape,
} from "./reader.js";
import { relationAt } from "./source.js";

export type PipelineContext = "root" | "group" | "window";

/** Relation aliases already taken in the current pipeline. */
export interface Scope {
  aliases: Set<string>;
}

type ItemMode = "select" | "derive" | "aggregate";
type Parser = (context: Context, value: Record_, path: Path, scope: Scope) => Transform | undefined;

const CONTEXTS = new Map<string, readonly string[]>(
  transformTable.map((entry) => [entry.key, entry.contexts]),
);
const PRINCIPAL_KEYS = transformTable.map((entry) => entry.key as string);

/** One item of `select`, `group`, `derive` or `aggregate`. */
function itemAt(context: Context, value: unknown, path: Path, mode: ItemMode): Column | undefined {
  if (typeof value === "string" && mode === "select") {
    const column = columnAt(context, value, path);
    return column && { expr: { kind: "column", path: column } };
  }
  if (!isRecord(value)) {
    context.report.add("invalid_document", path, `Expected an item, found ${describe(value)}`);
    return undefined;
  }
  const aggregation = mode !== "select" && value.type !== undefined;
  const keys = ["alias", "field", "expr", ...(mode === "select" ? [] : ["type"])];
  shape(context, value, path, keys, mode === "select" ? [] : ["alias"]);
  const hasField = value.field !== undefined;
  const hasExpr = value.expr !== undefined;

  let complete = true;
  if (hasField && hasExpr) {
    context.report.add("invalid_document", path, 'Expected at most one of "field" and "expr"');
    complete = false;
  } else if (!aggregation && !hasField && !hasExpr) {
    context.report.add("invalid_document", path, 'Expected "field" or "expr"');
    complete = false;
  } else if (mode === "aggregate" && !aggregation && hasField) {
    context.report.add("invalid_document", path, '"field" needs an aggregation "type"');
    complete = false;
  } else if (mode === "select" && hasExpr && value.alias === undefined) {
    context.report.add("invalid_document", path, 'An item with "expr" needs "alias"');
    complete = false;
  }
  const alias =
    value.alias === undefined ? undefined : nameAt(context, value.alias, [...path, "alias"]);
  if (!complete) return undefined;

  const column = hasField ? columnAt(context, value.field, [...path, "field"]) : undefined;
  const operand: Expr | undefined = hasField
    ? column && { kind: "column", path: column }
    : hasExpr
      ? expressionAt(context, value.expr, [...path, "expr"])
      : undefined;
  const expr = aggregation
    ? aggregationAt(context, value.type, operand, hasField || hasExpr, path)
    : operand;
  if (!expr || (value.alias !== undefined && alias === undefined)) return undefined;
  return alias === undefined ? { expr } : { expr, alias };
}

/** The name of the column an item produces, when it can be known. */
function columnName(column: Column): string | undefined {
  return column.alias ?? (column.expr.kind === "column" ? column.expr.path.at(-1) : undefined);
}

function itemsAt(
  context: Context,
  value: unknown,
  path: Path,
  mode: ItemMode,
): Column[] | undefined {
  const raw = listAt(context, value, path);
  if (!raw) return undefined;
  const names = new Set<string>();
  const items = raw.map((item, index) => {
    const column = itemAt(context, item, [...path, index], mode);
    const name = column && columnName(column);
    if (name !== undefined && names.has(name)) {
      context.report.add(
        "duplicate_column_name",
        [...path, index],
        `Column "${name}" is produced twice; give one of them an alias`,
      );
      return undefined;
    }
    if (name !== undefined) names.add(name);
    return column;
  });
  return items.includes(undefined) ? undefined : (items as Column[]);
}

const listTransform =
  (kind: ItemMode): Parser =>
  (context, value, path) => {
    shape(context, value, path, [kind]);
    const items = itemsAt(context, value[kind], [...path, kind], kind);
    return items && { kind, items };
  };

const filterAt: Parser = (context, value, path) => {
  shape(context, value, path, ["filter"]);
  const at = [...path, "filter"];
  if (!Array.isArray(value.filter)) {
    const condition = conditionAt(context, value.filter, at);
    return condition && { kind: "filter", condition };
  }
  const raw = listAt(context, value.filter, at);
  if (!raw) return undefined;
  const conditions = raw.map((item, index) => conditionAt(context, item, [...at, index]));
  if (conditions.includes(undefined)) return undefined;
  return { kind: "filter", condition: all("and", conditions as Condition[]) };
};

const sortAt: Parser = (context, value, path) => {
  shape(context, value, path, ["sort"]);
  const raw = listAt(context, value.sort, [...path, "sort"]);
  if (!raw) return undefined;
  const items = raw.map((item, index) => {
    const at = [...path, "sort", index];
    if (typeof item === "string") {
      const descending = item.startsWith("-");
      const name = descending || item.startsWith("+") ? item.slice(1) : item;
      const column = columnAt(context, name, at);
      return column && { expr: { kind: "column", path: column } as Expr, descending };
    }
    if (!isRecord(item)) {
      context.report.add("invalid_document", at, `Expected a sort item, found ${describe(item)}`);
      return undefined;
    }
    shape(context, item, at, ["field", "expr", "direction"]);
    if ((item.field !== undefined) === (item.expr !== undefined)) {
      context.report.add("invalid_document", at, 'Expected exactly one of "field" and "expr"');
      return undefined;
    }
    const direction = item.direction === undefined ? "asc" : item.direction;
    if (direction !== "asc" && direction !== "desc") {
      context.report.add("invalid_document", [...at, "direction"], 'Expected "asc" or "desc"');
      return undefined;
    }
    const column =
      item.field === undefined ? undefined : columnAt(context, item.field, [...at, "field"]);
    const expr: Expr | undefined =
      item.field === undefined
        ? expressionAt(context, item.expr, [...at, "expr"])
        : column && { kind: "column", path: column };
    return expr && { expr, descending: direction === "desc" };
  });
  if (items.includes(undefined)) return undefined;
  return { kind: "sort", items: items as { expr: Expr; descending: boolean }[] };
};

const takeAt: Parser = (context, value, path) => {
  shape(context, value, path, ["take", "offset"]);
  const offset = value.offset === undefined ? 0 : value.offset;
  let valid = true;
  if (!number.is.integer(value.take) || value.take < 1) {
    context.report.add("invalid_document", [...path, "take"], "Expected an integer of at least 1");
    valid = false;
  }
  if (!number.is.integer(offset) || offset < 0) {
    context.report.add(
      "invalid_document",
      [...path, "offset"],
      "Expected an integer of at least 0",
    );
    valid = false;
  }
  if (!valid) return undefined;
  let take = value.take as number;
  if (!Number.isSafeInteger(take + (offset as number))) {
    context.report.add("invalid_document", path, '"offset" plus "take" is too large');
    return undefined;
  }
  const { maxTake, clampTake } = context.settings;
  if (maxTake !== undefined && take > maxTake) {
    if (!clampTake) {
      context.report.add(
        "take_exceeds_limit",
        [...path, "take"],
        `"take" cannot exceed ${maxTake}`,
      );
      return undefined;
    }
    take = maxTake;
  }
  return { kind: "take", take, offset: offset as number };
};

const groupAt: Parser = (context, value, path, scope) => {
  shape(context, value, path, ["group", "aggregate", "transforms"]);
  const by = itemsAt(context, value.group, [...path, "group"], "select");
  if ((value.aggregate !== undefined) === (value.transforms !== undefined)) {
    context.report.add(
      "invalid_document",
      path,
      'Expected exactly one of "aggregate" and "transforms"',
    );
    return undefined;
  }
  if (value.aggregate !== undefined) {
    const items = itemsAt(context, value.aggregate, [...path, "aggregate"], "aggregate");
    const keys = new Set((by ?? []).map(columnName));
    let repeated = false;
    (items ?? []).forEach((item, index) => {
      const name = columnName(item);
      if (name === undefined || !keys.has(name)) return;
      context.report.add(
        "duplicate_column_name",
        [...path, "aggregate", index],
        `Column "${name}" is already a key of the group`,
      );
      repeated = true;
    });
    if (repeated) return undefined;
    return by && items && { kind: "group", by, pipeline: [{ kind: "aggregate", items }] };
  }
  const pipeline = pipelineAt(context, value.transforms, [...path, "transforms"], "group", scope);
  return by && pipeline && { kind: "group", by, pipeline };
};

function joinConditionAt(
  context: Context,
  value: Record_,
  path: Path,
): { using: string[] } | { condition: Condition } | undefined {
  if ((value.using !== undefined) === (value.on !== undefined)) {
    context.report.add("invalid_document", path, 'Expected exactly one of "using" and "on"');
    return undefined;
  }
  if (value.using !== undefined) {
    const raw = listAt(context, value.using, [...path, "using"]);
    const using = raw?.map((item, index) => nameAt(context, item, [...path, "using", index]));
    return !using || using.includes(undefined) ? undefined : { using: using as string[] };
  }
  if (!Array.isArray(value.on)) {
    const condition = conditionAt(context, value.on, [...path, "on"]);
    return condition && { condition };
  }
  const raw = listAt(context, value.on, [...path, "on"]);
  const pairs = raw?.map((pair, index): Condition | undefined => {
    const at = [...path, "on", index];
    if (!isRecord(pair)) {
      context.report.add(
        "invalid_document",
        at,
        `Expected { "left", "right" }, found ${describe(pair)}`,
      );
      return undefined;
    }
    if (!shape(context, pair, at, ["left", "right"], ["left", "right"])) return undefined;
    const left = columnAt(context, pair.left, [...at, "left"], "this");
    const right = columnAt(context, pair.right, [...at, "right"], "that");
    if (!left || !right) return undefined;
    return {
      kind: "compare",
      left: { kind: "column", path: left },
      symbol: "==",
      right: { kind: "column", path: right },
    };
  });
  if (!pairs || pairs.includes(undefined)) return undefined;
  return { condition: all("and", pairs as Condition[]) };
}

const joinAt: Parser = (context, value, path, scope) => {
  context.joins.count += 1;
  shape(context, value, path, ["join", "alias", "side", "using", "on"]);
  const relation = relationAt(context, value.join, [...path, "join"]);
  const side = value.side === undefined ? "inner" : value.side;
  let valid = true;
  if (typeof side !== "string" || !(joinSides as readonly string[]).includes(side)) {
    context.report.add(
      "invalid_document",
      [...path, "side"],
      `Expected one of: ${joinSides.join(", ")}`,
    );
    valid = false;
  }
  let alias: string | undefined;
  if (value.alias !== undefined) {
    alias = nameAt(context, value.alias, [...path, "alias"]);
    if (alias === undefined) {
      valid = false;
    } else if (scope.aliases.has(alias)) {
      context.report.add(
        "duplicate_name",
        [...path, "alias"],
        `Alias "${alias}" is already in use`,
      );
      valid = false;
    } else {
      scope.aliases.add(alias);
    }
  }
  const on = joinConditionAt(context, value, path);
  if (!relation || !on || !valid) return undefined;
  const join = { kind: "join" as const, relation, side: side as string, on };
  return alias === undefined ? join : { ...join, alias };
};

function frameAt(context: Context, value: unknown, path: Path): Frame | undefined {
  if (!isRecord(value)) {
    context.report.add(
      "invalid_document",
      path,
      `Expected a frame object, found ${describe(value)}`,
    );
    return undefined;
  }
  const keys = keysOf(value);
  if (keys.length === 0) return {};
  const [mode] = keys;
  if (keys.length > 1 || !["rows", "range", "expanding", "rolling"].includes(mode as string)) {
    context.report.add(
      "invalid_document",
      path,
      'Expected {} or exactly one of "rows", "range", "expanding", "rolling"',
    );
    return undefined;
  }
  const at = [...path, mode as string];
  if (mode === "expanding") {
    if (value.expanding === true) return { mode };
    context.report.add("invalid_document", at, "Expected true");
    return undefined;
  }
  if (mode === "rolling") {
    if (number.is.integer(value.rolling) && value.rolling >= 1)
      return { mode, size: value.rolling };
    context.report.add("invalid_document", at, "Expected an integer of at least 1");
    return undefined;
  }
  const bounds = value[mode as string];
  if (!isRecord(bounds)) {
    context.report.add("invalid_document", at, `Expected an object, found ${describe(bounds)}`);
    return undefined;
  }
  let valid = shape(context, bounds, at, ["preceding", "following"], ["preceding", "following"]);
  for (const key of ["preceding", "following"]) {
    const bound = bounds[key];
    if (bound !== undefined && bound !== null && !(number.is.integer(bound) && bound >= 0)) {
      context.report.add(
        "invalid_document",
        [...at, key],
        "Expected null or an integer of at least 0",
      );
      valid = false;
    }
  }
  if (!valid) return undefined;
  return {
    mode: mode as "rows" | "range",
    preceding: bounds.preceding as number | null,
    following: bounds.following as number | null,
  };
}

const windowAt: Parser = (context, value, path, scope) => {
  const complete = shape(context, value, path, ["window", "transforms"], ["window", "transforms"]);
  const frame =
    value.window === undefined ? undefined : frameAt(context, value.window, [...path, "window"]);
  const pipeline =
    value.transforms === undefined
      ? undefined
      : pipelineAt(context, value.transforms, [...path, "transforms"], "window", scope);
  return complete && frame && pipeline ? { kind: "window", frame, pipeline } : undefined;
};

const appendAt: Parser = (context, value, path) => {
  shape(context, value, path, ["append", "by"]);
  const relation = relationAt(context, value.append, [...path, "append"]);
  const by = value.by === undefined ? "position" : value.by;
  if (by !== "position" && by !== "name") {
    context.report.add("invalid_document", [...path, "by"], 'Expected "position" or "name"');
    return undefined;
  }
  return relation && { kind: "append", relation, byName: by === "name" };
};

const setOperation =
  (kind: "union" | "intersect" | "remove"): Parser =>
  (context, value, path) => {
    shape(context, value, path, [kind]);
    const relation = relationAt(context, value[kind], [...path, kind]);
    return relation && { kind, relation };
  };

const distinctAt: Parser = (context, value, path) => {
  shape(context, value, path, ["distinct"]);
  const at = [...path, "distinct"];
  if (value.distinct === true) return { kind: "distinct", columns: null };
  if (!Array.isArray(value.distinct)) {
    context.report.add("invalid_document", at, "Expected true or a list of columns");
    return undefined;
  }
  const raw = listAt(context, value.distinct, at);
  const columns = raw?.map((item, index) => columnAt(context, item, [...at, index]));
  if (!columns || columns.includes(undefined)) return undefined;
  return { kind: "distinct", columns: columns as string[][] };
};

const PARSERS: Record<string, Parser> = {
  select: listTransform("select"),
  derive: listTransform("derive"),
  aggregate: listTransform("aggregate"),
  filter: filterAt,
  sort: sortAt,
  take: takeAt,
  group: groupAt,
  join: joinAt,
  window: windowAt,
  append: appendAt,
  union: setOperation("union"),
  intersect: setOperation("intersect"),
  remove: setOperation("remove"),
  distinct: distinctAt,
};

function principalKey(context: Context, value: Record_, path: Path): string | undefined {
  const present = PRINCIPAL_KEYS.filter((key) => value[key] !== undefined);
  // `group` owns `aggregate` as its shorthand; `window` and `group` own `transforms`.
  const keys = present.includes("group") ? present.filter((key) => key !== "aggregate") : present;
  if (keys.length === 1) return keys[0];
  if (keys.length === 0) {
    context.report.add(
      "unknown_transform",
      path,
      `Unknown transform: expected one of ${PRINCIPAL_KEYS.join(", ")}`,
    );
  } else {
    context.report.add("ambiguous_transform", path, `More than one transform: ${keys.join(", ")}`);
  }
  return undefined;
}

function transformAt(
  context: Context,
  value: unknown,
  path: Path,
  pipeline: PipelineContext,
  scope: Scope,
): Transform | undefined {
  if (!isRecord(value)) {
    context.report.add("invalid_document", path, `Expected a transform, found ${describe(value)}`);
    return undefined;
  }
  const key = principalKey(context, value, path);
  if (key === undefined) return undefined;
  if (!CONTEXTS.get(key)?.includes(pipeline)) {
    context.report.add(
      "transform_not_allowed_here",
      path,
      `"${key}" cannot be used inside "${pipeline}"`,
    );
    return undefined;
  }
  return (PARSERS[key] as Parser)(context, value, path, scope);
}

export function pipelineAt(
  context: Context,
  value: unknown,
  path: Path,
  pipeline: PipelineContext,
  scope: Scope,
  required = true,
): Transform[] | undefined {
  if (!Array.isArray(value)) {
    context.report.add("invalid_document", path, `Expected an array, found ${describe(value)}`);
    return undefined;
  }
  if (required && value.length === 0) {
    context.report.add("invalid_document", path, "Expected at least one transform");
    return undefined;
  }
  const transforms = Array.from(value, (item, index) =>
    transformAt(context, item, [...path, index], pipeline, scope),
  );
  return transforms.includes(undefined) ? undefined : (transforms as Transform[]);
}

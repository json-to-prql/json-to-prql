import type { Expr, Query, Relation, Source } from "../ast.js";
import type { Path } from "../errors.js";
import { settings } from "../policy/settings.js";
import { identifier } from "../utils/identifier/identifier.js";
import { text } from "../utils/text/text.js";
import { literalAt } from "./expression.js";
import {
  type Context,
  describe,
  isRecord,
  keysOf,
  listAt,
  nameAt,
  type Record_,
  shape,
} from "./reader.js";
import { pipelineAt, type Scope } from "./transform.js";

function tableAt(context: Context, segments: string[], path: Path): string[] | undefined {
  const [name] = segments;
  if (segments.length === 1 && name !== undefined) {
    if (identifier.is.reserved(name)) {
      context.report.add(
        "table_name_conflict",
        path,
        `"${name}" is a name of the PRQL standard library; give the table a schema`,
      );
      return undefined;
    }
    if (context.letNames.has(name)) {
      context.report.add("duplicate_name", path, `"${name}" is a let; use { "ref": "${name}" }`);
      return undefined;
    }
  }
  const allowed = context.settings.allowedSources;
  if (allowed && !allowed.some((entry) => settings.is.sameTable(entry.path, segments))) {
    context.report.add("source_not_allowed", path, `Table "${segments.join(".")}" is not allowed`);
    return undefined;
  }
  return segments;
}

function tableNameAt(context: Context, value: string, path: Path): string[] | undefined {
  const segments = value.split(".");
  if (segments.length > 3 || !segments.every(identifier.is.valid)) {
    context.report.add("invalid_identifier", path, `"${value}" is not a valid table name`);
    return undefined;
  }
  return tableAt(context, segments, path);
}

function tableObjectAt(
  context: Context,
  value: Record_,
  path: Path,
  keys: readonly string[],
): string[] | undefined {
  shape(context, value, path, keys);
  if (value.database !== undefined && value.schema === undefined) {
    context.report.add("invalid_document", path, '"database" needs "schema"');
    return undefined;
  }
  const segments = ["database", "schema", "table"]
    .filter((key) => value[key] !== undefined)
    .map((key) => nameAt(context, value[key], [...path, key]));
  return segments.includes(undefined) ? undefined : tableAt(context, segments as string[], path);
}

function recordsAt(context: Context, value: Record_, path: Path): Source | undefined {
  shape(context, value, path, ["records"]);
  const records = listAt(context, value.records, [...path, "records"]);
  if (!records) return undefined;
  let columns: string[] | undefined;
  const rows = records.map((record, index) => {
    const at = [...path, "records", index];
    if (!isRecord(record) || keysOf(record).length === 0) {
      context.report.add("invalid_document", at, "Expected an object with at least one key");
      return undefined;
    }
    // Object keys have no portable order, so the columns are sorted by code point.
    const keys = keysOf(record).sort(text.compare);
    columns ??= keys;
    const expected = columns;
    if (keys.length !== expected.length || keys.some((key, at) => key !== expected[at])) {
      context.report.add("invalid_document", at, "Every record must have the same keys");
      return undefined;
    }
    const names = keys.map((key) => nameAt(context, key, [...at, key]));
    const cells = keys.map((key) => literalAt(context, record[key], [...at, key]));
    return names.includes(undefined) || cells.includes(undefined) ? undefined : (cells as Expr[]);
  });
  if (!columns || rows.includes(undefined)) return undefined;
  return { kind: "data", columns, rows: rows as Expr[][] };
}

function columnsAt(context: Context, value: Record_, path: Path): Source | undefined {
  if (!shape(context, value, path, ["columns", "data"], ["columns", "data"])) return undefined;
  const rawColumns = listAt(context, value.columns, [...path, "columns"]);
  const rawRows = listAt(context, value.data, [...path, "data"]);
  if (!rawColumns || !rawRows) return undefined;
  const seen = new Set<string>();
  const columns = rawColumns.map((column, index) => {
    const at = [...path, "columns", index];
    const name = nameAt(context, column, at);
    if (name !== undefined && seen.has(name)) {
      context.report.add("duplicate_column_name", at, `Column "${name}" is repeated`);
      return undefined;
    }
    if (name !== undefined) seen.add(name);
    return name;
  });
  const rows = rawRows.map((row, index) => {
    const at = [...path, "data", index];
    if (!Array.isArray(row) || row.length !== rawColumns.length) {
      context.report.add(
        "invalid_document",
        at,
        `Expected an array of ${rawColumns.length} value(s)`,
      );
      return undefined;
    }
    const cells = Array.from(row, (cell, cellIndex) =>
      literalAt(context, cell, [...at, cellIndex]),
    );
    return cells.includes(undefined) ? undefined : (cells as Expr[]);
  });
  if (columns.includes(undefined) || rows.includes(undefined)) return undefined;
  return { kind: "data", columns: columns as string[], rows: rows as Expr[][] };
}

function withAlias<T extends object>(
  context: Context,
  source: T | undefined,
  value: Record_,
  path: Path,
): T | undefined {
  if (value.alias === undefined) return source;
  const alias = nameAt(context, value.alias, [...path, "alias"]);
  return source && alias !== undefined ? { ...source, alias } : undefined;
}

/**
 * A source. `aliasable` is true for the source of a pipeline (`from e = employees`); a relation
 * given to `join` or to a set operation takes no alias of its own.
 */
export function sourceAt(
  context: Context,
  value: unknown,
  path: Path,
  aliasable = true,
): Source | undefined {
  if (typeof value === "string") {
    const table = tableNameAt(context, value, path);
    return table && { kind: "table", path: table };
  }
  if (!isRecord(value)) {
    context.report.add("invalid_document", path, `Expected a source, found ${describe(value)}`);
    return undefined;
  }
  const alias = aliasable ? ["alias"] : [];
  if (value.table !== undefined) {
    const table = tableObjectAt(context, value, path, ["table", "schema", "database", ...alias]);
    const source = table && ({ kind: "table", path: table } as const);
    return aliasable ? withAlias(context, source, value, path) : source;
  }
  if (value.ref !== undefined) {
    shape(context, value, path, ["ref", ...alias]);
    const name = nameAt(context, value.ref, [...path, "ref"]);
    if (name !== undefined && !context.visibleLets.has(name)) {
      context.report.add("unknown_ref", [...path, "ref"], `No earlier let is named "${name}"`);
      return undefined;
    }
    const source = name === undefined ? undefined : ({ kind: "ref", name } as const);
    return aliasable ? withAlias(context, source, value, path) : source;
  }
  if (value.records !== undefined || value.columns !== undefined || value.data !== undefined) {
    if (!context.settings.allowInlineData) {
      context.report.add("inline_data_disabled", path, "Inline data is not enabled");
      return undefined;
    }
    return value.records !== undefined
      ? recordsAt(context, value, path)
      : columnsAt(context, value, path);
  }
  context.report.add("invalid_document", path, "Unknown source");
  return undefined;
}

/** `{ "source", "transforms" }`: the main query, a `let` body or a subquery. */
export function queryAt(
  context: Context,
  value: Record_,
  path: Path,
  extraKeys: readonly string[] = [],
): Query | undefined {
  const complete = shape(context, value, path, ["source", "transforms", ...extraKeys], ["source"]);
  const scope: Scope = { aliases: new Set() };
  const source = complete ? sourceAt(context, value.source, [...path, "source"]) : undefined;
  if (source && source.kind !== "data" && source.alias !== undefined)
    scope.aliases.add(source.alias);
  const transforms =
    value.transforms === undefined
      ? []
      : pipelineAt(context, value.transforms, [...path, "transforms"], "root", scope, false);
  return source && transforms ? { source, transforms } : undefined;
}

/** What `join` and the set operations receive: a table, a `ref`, inline data or a subquery. */
export function relationAt(context: Context, value: unknown, path: Path): Relation | undefined {
  if (isRecord(value) && value.source !== undefined) {
    const query = queryAt(context, value, path);
    return query && { kind: "query", query };
  }
  return sourceAt(context, value, path, false);
}

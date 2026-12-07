import type { Document, Query } from "../ast.js";
import type { Path, Report } from "../errors.js";
import type { Settings } from "../policy/settings.js";
import { identifier } from "../utils/identifier/identifier.js";
import { type Context, describe, isRecord, nameAt } from "./reader.js";
import { queryAt } from "./source.js";

/** Reports every node nested deeper than the limit; nothing below such a node is visited. */
function tooDeep(report: Report, value: unknown, path: Path, remaining: number): void {
  if (typeof value !== "object" || value === null) return;
  if (remaining < 0) {
    report.add("depth_exceeded", path, "The document is nested too deeply");
    return;
  }
  for (const [key, child] of Array.isArray(value) ? value.entries() : Object.entries(value)) {
    tooDeep(report, child, [...path, key], remaining - 1);
  }
}

function letsAt(context: Context, value: unknown): Document["lets"] | undefined {
  if (value === undefined) return [];
  if (!Array.isArray(value)) {
    context.report.add("invalid_document", ["let"], `Expected an array, found ${describe(value)}`);
    return undefined;
  }
  const visible = new Set<string>();
  const lets = Array.from(value, (item, index) => {
    const path = ["let", index];
    if (!isRecord(item)) {
      context.report.add("invalid_document", path, `Expected an object, found ${describe(item)}`);
      return undefined;
    }
    const scoped = { ...context, visibleLets: new Set(visible) };
    const query = queryAt(scoped, item, path, ["name"]);
    if (item.name === undefined) {
      context.report.add("invalid_document", path, 'Missing required key "name"');
      return undefined;
    }
    const name = nameAt(context, item.name, [...path, "name"]);
    if (name === undefined) return undefined;
    if (identifier.is.reserved(name)) {
      context.report.add(
        "table_name_conflict",
        [...path, "name"],
        `"${name}" is a name of the PRQL standard library`,
      );
      return undefined;
    }
    if (visible.has(name)) {
      context.report.add("duplicate_name", [...path, "name"], `Let "${name}" is defined twice`);
      return undefined;
    }
    visible.add(name);
    return query && { name, query };
  });
  context.visibleLets = visible;
  return lets.includes(undefined) ? undefined : (lets as { name: string; query: Query }[]);
}

function letNames(value: unknown): Set<string> {
  const lets = isRecord(value) && Array.isArray(value.let) ? value.let : [];
  return new Set(
    lets.flatMap((item) => (isRecord(item) && typeof item.name === "string" ? [item.name] : [])),
  );
}

/** Validates a decoded document and builds the internal AST. Errors go to the report. */
export function documentAt(
  value: unknown,
  settings: Settings,
  report: Report,
): Document | undefined {
  tooDeep(report, value, [], settings.maxDepth);
  if (report.failed) return undefined;
  if (!isRecord(value)) {
    report.add("invalid_document", [], `Expected an object, found ${describe(value)}`);
    return undefined;
  }
  const context: Context = {
    report,
    settings,
    letNames: letNames(value),
    visibleLets: new Set(),
    joins: { count: 0 },
  };
  if (value.version !== undefined && value.version !== "1") {
    report.add("invalid_document", ["version"], 'Unsupported version: expected "1"');
  }
  for (const key of ["name", "description"]) {
    if (value[key] !== undefined && typeof value[key] !== "string") {
      report.add("invalid_document", [key], `Expected a string, found ${describe(value[key])}`);
    }
  }
  const lets = letsAt(context, value.let);
  const query = queryAt(context, value, [], ["version", "name", "description", "let"]);
  const { maxJoins } = settings;
  if (maxJoins !== undefined && context.joins.count > maxJoins) {
    report.add("joins_exceeded", [], `The document has more than ${maxJoins} join(s)`);
  }
  if (!lets || !query || report.failed) return undefined;
  return {
    lets,
    query,
    ...(typeof value.name === "string" ? { name: value.name } : {}),
    ...(typeof value.description === "string" ? { description: value.description } : {}),
  };
}

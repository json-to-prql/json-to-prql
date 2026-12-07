import type { Column, Document, Frame, Query, Relation, Source, Transform } from "../ast.js";
import type { Settings } from "../policy/settings.js";
import { identifier } from "../utils/identifier/identifier.js";
import { text } from "../utils/text/text.js";
import { emitCondition, emitExpression, operand } from "./expression.js";

const INDENT = "  ";
const indent = (lines: string[]): string[] => lines.map((line) => INDENT + line);

function tuple(items: Column[]): string {
  const parts = items.map((item) =>
    item.alias === undefined
      ? emitExpression(item.expr)
      : `${identifier.quote(item.alias)} = ${emitExpression(item.expr)}`,
  );
  return `{${parts.join(", ")}}`;
}

/** A nested pipeline: on the same line when it is one single-line transform, else a block. */
function nested(head: string, pipeline: Transform[]): string[] {
  const lines = pipeline.flatMap(transformLines);
  const [only] = lines;
  if (lines.length === 1 && only !== undefined) return [`${head} (${only})`];
  return [`${head} (`, ...indent(lines), ")"];
}

function frame(value: Frame): string {
  if (value.mode === undefined) return "";
  if (value.mode === "expanding") return " expanding:true";
  if (value.mode === "rolling") return ` rolling:${value.size}`;
  const { preceding, following } = value;
  const start = preceding == null ? "" : preceding === 0 ? "0" : `-${preceding}`;
  const end = following == null ? "" : `${following}`;
  return ` ${value.mode}:${start}..${end}`;
}

function data(source: Extract<Source, { kind: "data" }>): string {
  const rows = source.rows.map((row) => {
    const cells = row.map(
      (cell, index) =>
        `${identifier.quote(source.columns[index] as string)} = ${emitExpression(cell)}`,
    );
    return `{${cells.join(", ")}}`;
  });
  return `[${rows.join(", ")}]`;
}

function sourceText(source: Source): string {
  if (source.kind === "data") return data(source);
  const name =
    source.kind === "table" ? identifier.path(source.path) : identifier.quote(source.name);
  return source.alias === undefined ? name : `${identifier.quote(source.alias)} = ${name}`;
}

function queryLines(query: Query): string[] {
  return [`from ${sourceText(query.source)}`, ...query.transforms.flatMap(transformLines)];
}

/** A relation as the argument of `join` or of a set operation; a subquery spans several lines. */
function relationLines(relation: Relation, alias?: string): string[] {
  const prefix = alias === undefined ? "" : `${identifier.quote(alias)} = `;
  if (relation.kind === "table" || relation.kind === "ref") {
    return [prefix + sourceText(relation)];
  }
  const query = relation.kind === "query" ? relation.query : { source: relation, transforms: [] };
  return [`${prefix}(`, ...indent(queryLines(query)), ")"];
}

/** Puts `head` before the first line and `tail` after the last one. */
function around(head: string, lines: string[], tail = ""): string[] {
  const result = [...lines];
  result[0] = `${head} ${result[0]}`;
  result[result.length - 1] += tail;
  return result;
}

function transformLines(transform: Transform): string[] {
  switch (transform.kind) {
    case "select":
    case "derive":
    case "aggregate":
      return [`${transform.kind} ${tuple(transform.items)}`];
    case "filter":
      return [`filter ${emitCondition(transform.condition)}`];
    case "sort": {
      const items = transform.items.map(
        (item) => (item.descending ? "-" : "") + operand(item.expr),
      );
      return [`sort {${items.join(", ")}}`];
    }
    case "take":
      return [
        transform.offset === 0
          ? `take ${transform.take}`
          : `take ${transform.offset + 1}..${transform.offset + transform.take}`,
      ];
    case "group":
      return nested(`group ${tuple(transform.by)}`, transform.pipeline);
    case "window":
      return nested(`window${frame(transform.frame)}`, transform.pipeline);
    case "join": {
      const side = transform.side === "inner" ? "" : ` side:${transform.side}`;
      const condition =
        "using" in transform.on
          ? transform.on.using.map((column) => `==${identifier.quote(column)}`).join(" && ")
          : emitCondition(transform.on.condition);
      return around(
        `join${side}`,
        relationLines(transform.relation, transform.alias),
        ` (${condition})`,
      );
    }
    case "append":
      return around(
        transform.byName ? "append by:name" : "append",
        relationLines(transform.relation),
      );
    case "union":
      return [...around("append", relationLines(transform.relation)), "group this (take 1)"];
    case "intersect":
    case "remove":
      return around(transform.kind, relationLines(transform.relation));
    case "distinct": {
      const by = transform.columns
        ? `{${transform.columns.map(identifier.path).join(", ")}}`
        : "this";
      return [`group ${by} (take 1)`];
    }
  }
}

/** The whole PRQL text: blocks separated by one blank line, ending with a line break. */
export function emitDocument(document: Document, settings: Settings): string {
  const blocks: string[][] = [];
  if (settings.target !== undefined) blocks.push([`prql target:${settings.target}`]);
  if (settings.comments) {
    const comments = [document.name, document.description]
      .map((value) => (value === undefined ? "" : text.comment(value)))
      .filter((value) => value.length > 0)
      .map((value) => `# ${value}`);
    if (comments.length > 0) blocks.push(comments);
  }
  for (const definition of document.lets) {
    blocks.push([
      `let ${identifier.quote(definition.name)} = (`,
      ...indent(queryLines(definition.query)),
      ")",
    ]);
  }
  blocks.push(queryLines(document.query));
  return `${blocks.map((block) => block.join("\n")).join("\n\n")}\n`;
}

import type { Condition, Expr } from "../ast.js";
import { identifier } from "../utils/identifier/identifier.js";
import { number } from "../utils/number/number.js";
import { text } from "../utils/text/text.js";

/** PRQL text plus whether it can stand next to an operator or a function name as it is. */
interface Piece {
  text: string;
  atomic: boolean;
}

const atom = (value: string): Piece => ({ text: value, atomic: true });
const compound = (value: string): Piece => ({ text: value, atomic: false });
const wrap = (piece: Piece): string => (piece.atomic ? piece.text : `(${piece.text})`);

function piece(expr: Expr): Piece {
  switch (expr.kind) {
    case "literal": {
      if (typeof expr.value === "string") return atom(text.quote(expr.value));
      if (typeof expr.value !== "number") return atom(String(expr.value));
      const formatted = number.format(expr.value);
      return { text: formatted, atomic: !formatted.startsWith("-") };
    }
    case "column":
      return atom(identifier.path(expr.path));
    case "temporal":
      return atom(`@${expr.value}`);
    case "interval":
      return { text: `${expr.value}${expr.unit}`, atomic: expr.value >= 0 };
    case "bare":
      return atom(expr.text);
    case "constant":
      return atom(expr.prql);
    case "operator": {
      const operands = expr.args.map(operand);
      return compound(
        expr.unary ? `${expr.symbol}${operands[0]}` : operands.join(` ${expr.symbol} `),
      );
    }
    case "pipe":
      return atom(
        `(${[operand(expr.subject), "|", expr.prql, ...expr.args.map(operand)].join(" ")})`,
      );
    case "call":
      return compound([expr.prql, ...expr.args.map(operand)].join(" "));
    case "cast":
      return atom(`(${operand(expr.expr)} | as ${expr.to})`);
    case "case": {
      const branches = expr.branches.map(
        (branch) => `${emitCondition(branch.when)} => ${emitExpression(branch.then)}`,
      );
      if (expr.otherwise) branches.push(`true => ${emitExpression(expr.otherwise)}`);
      return compound(`case [${branches.join(", ")}]`);
    }
    case "concat": {
      const parts = expr.parts.map((part) =>
        typeof part === "string" ? text.interpolation(part) : `{${identifier.path(part)}}`,
      );
      return atom(`f"${parts.join("")}"`);
    }
    case "raw":
      return atom(`(${expr.prql})`);
  }
}

/** An expression as a whole value: `x = <here>`, a list item, a `case` result. */
export function emitExpression(expr: Expr): string {
  return piece(expr).text;
}

/** An expression as part of a larger one: parenthesized unless it is atomic. */
export function operand(expr: Expr): string {
  return wrap(piece(expr));
}

function conditionPiece(condition: Condition): Piece & { logical?: boolean } {
  switch (condition.kind) {
    case "compare":
      return compound(`${operand(condition.left)} ${condition.symbol} ${operand(condition.right)}`);
    case "in": {
      const list = `(${operand(condition.left)} | in [${condition.items.map(emitExpression).join(", ")}])`;
      return atom(condition.negated ? `!${list}` : list);
    }
    case "between": {
      const min = condition.min ? operand(condition.min) : "";
      const max = condition.max ? operand(condition.max) : "";
      return atom(`(${operand(condition.left)} | in ${min}..${max})`);
    }
    case "text": {
      const value = text.quote(condition.value);
      return atom(
        condition.insensitive
          ? `(${operand(condition.left)} | text.lower | ${condition.prql} (text.lower ${value}))`
          : `(${operand(condition.left)} | ${condition.prql} ${value})`,
      );
    }
    case "and":
    case "or": {
      const symbol = condition.kind === "and" ? "&&" : "||";
      const items = condition.items.map((item) => {
        const child = conditionPiece(item);
        return child.logical || (item.kind === "expr" && !child.atomic)
          ? `(${child.text})`
          : child.text;
      });
      return { text: items.join(` ${symbol} `), atomic: false, logical: true };
    }
    case "not": {
      const item = wrap(conditionPiece(condition.item));
      // `!!x` does not parse: a negation that is negated needs its own parentheses.
      return atom(item.startsWith("!") ? `!(${item})` : `!${item}`);
    }
    case "expr":
      return piece(condition.expr);
  }
}

export function emitCondition(condition: Condition): string {
  return conditionPiece(condition).text;
}

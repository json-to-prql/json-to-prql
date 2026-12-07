// The internal representation between validation and emission. Not part of the public API.

export type Expr =
  | { kind: "literal"; value: string | number | boolean | null }
  | { kind: "column"; path: string[] }
  | { kind: "temporal"; value: string }
  | { kind: "interval"; value: number; unit: string }
  | { kind: "operator"; symbol: string; unary: boolean; args: Expr[] }
  | { kind: "pipe"; prql: string; subject: Expr; args: Expr[] }
  | { kind: "call"; prql: string; args: Expr[] }
  | { kind: "constant"; prql: string }
  | { kind: "bare"; text: string }
  | { kind: "case"; branches: { when: Condition; then: Expr }[]; otherwise?: Expr }
  | { kind: "cast"; expr: Expr; to: string }
  | { kind: "concat"; parts: (string | string[])[] }
  | { kind: "raw"; prql: string };

export type Condition =
  | { kind: "compare"; left: Expr; symbol: string; right: Expr }
  | { kind: "in"; left: Expr; items: Expr[]; negated: boolean }
  | { kind: "between"; left: Expr; min?: Expr; max?: Expr }
  | { kind: "text"; left: Expr; prql: string; value: string; insensitive: boolean }
  | { kind: "and" | "or"; items: Condition[] }
  | { kind: "not"; item: Condition }
  | { kind: "expr"; expr: Expr };

export type Source =
  | { kind: "table"; path: string[]; alias?: string }
  | { kind: "ref"; name: string; alias?: string }
  | { kind: "data"; columns: string[]; rows: Expr[][] };

export interface Query {
  source: Source;
  transforms: Transform[];
}

export type Relation = Source | { kind: "query"; query: Query };

export interface Column {
  expr: Expr;
  alias?: string;
}

export interface Frame {
  mode?: "rows" | "range" | "expanding" | "rolling";
  preceding?: number | null;
  following?: number | null;
  size?: number;
}

export type Transform =
  | { kind: "select" | "derive" | "aggregate"; items: Column[] }
  | { kind: "filter"; condition: Condition }
  | { kind: "sort"; items: { expr: Expr; descending: boolean }[] }
  | { kind: "take"; take: number; offset: number }
  | { kind: "group"; by: Column[]; pipeline: Transform[] }
  | {
      kind: "join";
      relation: Relation;
      alias?: string;
      side: string;
      on: { using: string[] } | { condition: Condition };
    }
  | { kind: "window"; frame: Frame; pipeline: Transform[] }
  | { kind: "append"; relation: Relation; byName: boolean }
  | { kind: "union" | "intersect" | "remove"; relation: Relation }
  | { kind: "distinct"; columns: string[][] | null };

export interface Document {
  name?: string;
  description?: string;
  lets: { name: string; query: Query }[];
  query: Query;
}

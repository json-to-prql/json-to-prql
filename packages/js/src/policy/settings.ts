import type { Condition } from "../ast.js";

/** The back-end options after validation, in the shape the parser and the rewriter use. */
export interface Settings {
  target?: string;
  comments: boolean;
  allowedSources?: { path: string[]; columns?: string[] }[];
  requiredFilters: { path: string[]; condition: Condition }[];
  allowedFunctions?: ReadonlySet<string>;
  maxTake?: number;
  clampTake: boolean;
  defaultTake?: number;
  maxDepth: number;
  maxJoins?: number;
  allowRawPrql: boolean;
  allowInlineData: boolean;
  allowBackslashes: boolean;
}

export const DEFAULT_MAX_DEPTH = 64;

export const settings = {
  /** Used to read the conditions of the policy itself, which the back end wrote and trusts. */
  trusted: (): Settings => ({
    comments: false,
    requiredFilters: [],
    clampTake: false,
    maxDepth: DEFAULT_MAX_DEPTH,
    allowRawPrql: true,
    allowInlineData: true,
    allowBackslashes: true,
  }),

  is: {
    sameTable: (a: readonly string[], b: readonly string[]): boolean =>
      a.length === b.length && a.every((segment, index) => segment === b[index]),
  },
};

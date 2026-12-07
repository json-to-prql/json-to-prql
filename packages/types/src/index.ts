import type { functions } from "./generated/constants.js";
import type { TransformInRoot } from "./generated/document.js";

export {
  aggregationTypes,
  castTypes,
  comparisonOperators,
  dateUnits,
  type ErrorCode,
  errorCodes,
  expressionOperators,
  functions,
  intervalUnits,
  joinSides,
  transforms,
} from "./generated/constants.js";
export type * from "./generated/document.js";

/** Any transform of the main pipeline. Narrow it with its principal key: `"group" in transform`. */
export type Transform = TransformInRoot;

/** The principal key that identifies each transform. */
export type TransformKey = Transform extends infer T
  ? T extends unknown
    ? keyof T
    : never
  : never;

/** The name of a function accepted by `{ "fn": ... }`. */
export type FunctionName = (typeof functions)[number]["name"];

/** One problem reported by a json-to-prql library. `path` is a JSON Pointer into the document. */
export interface ValidationError {
  code: import("./generated/constants.js").ErrorCode;
  path: string;
  message: string;
}

import { forbiddenNames, keywords, reservedNames } from "../../generated/internals.js";
import { text } from "../text/text.js";

const SIMPLE = /^[A-Za-z_][A-Za-z0-9_]*$/;
const UNSAFE = /[`\\\u0000-\u001f\u007f\u0085\u2028\u2029]/;

const KEYWORDS: ReadonlySet<string> = new Set(keywords);
const INTERPOLATION_UNSAFE = /["{}]/;

const FORBIDDEN: ReadonlySet<string> = new Set(forbiddenNames);
const RESERVED: ReadonlySet<string> = new Set(reservedNames);

export const identifier = {
  is: {
    /** A segment the emitter can write safely (possibly between backticks). */
    valid: (segment: string): boolean =>
      segment.length > 0 &&
      !UNSAFE.test(segment) &&
      !text.has.loneSurrogate(segment) &&
      !FORBIDDEN.has(segment),

    /** A segment that can also be written inside an f-string. */
    interpolable: (segment: string): boolean => !INTERPOLATION_UNSAFE.test(segment),

    /** A name the PRQL standard library owns: unusable for a bare table or a `let`. */
    reserved: (name: string): boolean => RESERVED.has(name),
  },

  quote: (segment: string): string =>
    SIMPLE.test(segment) && !KEYWORDS.has(segment) ? segment : `\`${segment}\``,

  path: (segments: readonly string[]): string =>
    segments.map((segment) => identifier.quote(segment)).join("."),
};

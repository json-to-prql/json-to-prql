const LINE_BREAKS = /[\u0000-\u001f\u007f\u0085\u2028\u2029]/g;
const LONE_SURROGATE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/;

const ESCAPES: Record<string, string> = {
  "\\": "\\\\",
  '"': '\\"',
  "\n": "\\n",
  "\r": "\\r",
  "\t": "\\t",
};

function escapeCharacters(value: string): string {
  return value.replace(/[\\"\u0000-\u001f\u007f]/g, (character) => {
    return ESCAPES[character] ?? `\\u{${character.charCodeAt(0).toString(16)}}`;
  });
}

/** Compares by Unicode code point, so every language sorts the same way. */
function compare(a: string, b: string): number {
  const left = Array.from(a, (character) => character.codePointAt(0) ?? 0);
  const right = Array.from(b, (character) => character.codePointAt(0) ?? 0);
  const length = Math.min(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const difference = (left[index] ?? 0) - (right[index] ?? 0);
    if (difference !== 0) return difference;
  }
  return left.length - right.length;
}

export const text = {
  compare,

  has: {
    loneSurrogate: (value: string): boolean => LONE_SURROGATE.test(value),
    backslash: (value: string): boolean => value.includes("\\"),
    /**
     * Single quotes `prqlc` would not escape in SQL: it takes two in a row, or one after a
     * backslash, as already escaped.
     */
    unsafeQuote: (value: string): boolean =>
      value.includes("''") || (value.includes("\\") && value.includes("'")),
  },

  /** A PRQL string literal between double quotes. */
  quote: (value: string): string => `"${escapeCharacters(value)}"`,

  /** The literal part of an f-string: escaped like a string, with braces doubled. */
  interpolation: (value: string): string =>
    escapeCharacters(value).replaceAll("{", "{{").replaceAll("}", "}}"),

  /** Text that is safe inside a `#` comment: nothing in it can end the line. */
  comment: (value: string): string => value.replace(LINE_BREAKS, " ").replace(/^ +| +$/g, ""),
};

export const number = {
  is: {
    /** Finite, and exactly representable when it is an integer (see spec, "Numbers"). */
    representable: (value: number): boolean =>
      Number.isFinite(value) && (!Number.isInteger(value) || Number.isSafeInteger(value)),

    integer: (value: unknown): value is number =>
      typeof value === "number" && Number.isSafeInteger(value),
  },

  /** RFC 8785 number serialization, which is what ECMAScript's `String(number)` produces. */
  format: (value: number): string => (Object.is(value, -0) ? "0" : String(value)),
};

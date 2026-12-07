import { describe, expect, it } from "vitest";
import { number } from "./number.js";

describe("number.format", () => {
  // Samples from RFC 8785, appendix B, plus the edges the spec calls out.
  it.each<[number, string]>([
    [0, "0"],
    [-0, "0"],
    [1, "1"],
    [-1, "-1"],
    [1.5, "1.5"],
    [0.1, "0.1"],
    [1e-7, "1e-7"],
    [0.000001, "0.000001"],
    [5e-324, "5e-324"],
    [9007199254740991, "9007199254740991"],
    [-9007199254740991, "-9007199254740991"],
    [333333333.3333333, "333333333.3333333"],
    [1.7976931348623157e308, "1.7976931348623157e+308"],
    [0.1 + 0.2, "0.30000000000000004"],
  ])("%d → %s", (value, expected) => {
    expect(number.format(value)).toBe(expected);
  });
});

describe("number.is.representable", () => {
  it.each([0, -5, 1.5, 9007199254740991, 1e-300])("accepts %d", (value) => {
    expect(number.is.representable(value)).toBe(true);
  });

  it.each([Number.NaN, Number.POSITIVE_INFINITY, 9007199254740992, -9007199254740992, 1e21])(
    "rejects %d",
    (value) => {
      expect(number.is.representable(value)).toBe(false);
    },
  );
});

import { describe, expect, it } from "vitest";
import { identifier } from "./identifier.js";

describe("identifier.quote", () => {
  it.each(["name", "_private", "a1", "Name"])("leaves %s bare", (segment) => {
    expect(identifier.quote(segment)).toBe(segment);
  });

  it.each(["first name", "1st", "weird-col", "a.b", "ação", "case", "let", "null", "true"])(
    "puts %s between backticks",
    (segment) => {
      expect(identifier.quote(segment)).toBe(`\`${segment}\``);
    },
  );
});

describe("identifier.is.valid", () => {
  it.each(["name", "first name", "a.b", "select", "😀"])("accepts %s", (segment) => {
    expect(identifier.is.valid(segment)).toBe(true);
  });

  it.each(["", "a`b", "a\nb", "a\u2028b", "a\u0000b", "this", "that", "\ud800"])(
    "rejects %j",
    (segment) => {
      expect(identifier.is.valid(segment)).toBe(false);
    },
  );
});

describe("identifier.path", () => {
  it("quotes each segment on its own", () => {
    expect(identifier.path(["this", "first name"])).toBe("this.`first name`");
    expect(identifier.path(["dw", "sales", "type"])).toBe("dw.sales.`type`");
  });
});

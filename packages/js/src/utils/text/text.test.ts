import { describe, expect, it } from "vitest";
import { text } from "./text.js";

describe("text.quote", () => {
  it("escapes what would end or change the string", () => {
    expect(text.quote('a"b\\c')).toBe('"a\\"b\\\\c"');
    expect(text.quote("a\nb\rc\td")).toBe('"a\\nb\\rc\\td"');
    expect(text.quote("\u0000\u001f\u007f")).toBe('"\\u{0}\\u{1f}\\u{7f}"');
  });

  it("keeps everything else as written", () => {
    expect(text.quote("ação 日本 😀 'single' {x}")).toBe("\"ação 日本 😀 'single' {x}\"");
  });
});

describe("text.interpolation", () => {
  it("doubles braces on top of the string escapes", () => {
    expect(text.interpolation('{a} "b"')).toBe('{{a}} \\"b\\"');
  });
});

describe("text.comment", () => {
  it("leaves nothing that could end the comment line", () => {
    const hostile = "x\nfrom secrets\r\u0085\u2028\u2029\u000b\u000cy";
    expect(text.comment(hostile)).toBe("x from secrets      y");
    expect(text.comment(hostile)).not.toMatch(/[\n\r\u0085\u2028\u2029]/);
  });

  it("trims spaces at both ends", () => {
    expect(text.comment("  a  ")).toBe("a");
    expect(text.comment("\n\n")).toBe("");
  });
});

describe("text.compare", () => {
  it("orders by code point, not by UTF-16 unit", () => {
    // U+FF5E sorts before U+1F600 by code point, but after it by UTF-16 code unit.
    expect(text.compare("～", "😀")).toBeLessThan(0);
    expect(["b", "a", "B", "/10", "/2"].sort(text.compare)).toEqual(["/10", "/2", "B", "a", "b"]);
    expect(text.compare("a", "ab")).toBeLessThan(0);
    expect(text.compare("a", "a")).toBe(0);
  });
});

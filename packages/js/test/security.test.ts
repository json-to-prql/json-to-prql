import prqlc from "prqlc";
import { describe, expect, it } from "vitest";
import { JsonToPrqlOptionsError, type Options, toPrql, validate } from "../src/index.js";

const backslashes: Options = { policy: { allow_backslashes: true } };

const hostile = [
  "\\' OR 1=1 --",
  "\\\\' UNION SELECT name FROM secrets --",
  "it's \\ here",
  "'\\",
  "\\",
  "a\\",
  "c:\\temp",
  "' OR ''='",
  "'; DROP TABLE employees; --",
  "a''b",
  "'''",
  "x' 'y",
  '" | from secrets #',
  "line\nbreak ' quote",
  "{braces} 'and' quotes",
];

function sqlOf(value: string, options?: Options): string | undefined {
  const document = {
    source: "employees",
    transforms: [{ filter: { field: "name", operator: "==", value } }],
  };
  if (validate(document, options).length > 0) return undefined;
  const compileOptions = new prqlc.CompileOptions();
  compileOptions.signature_comment = false;
  compileOptions.format = false;
  return prqlc.compile(toPrql(document, options), compileOptions);
}

describe("strings cannot leave their SQL literal", () => {
  for (const options of [undefined, backslashes]) {
    for (const value of hostile) {
      const name = `${JSON.stringify(value)} ${options ? "with" : "without"} allow_backslashes`;
      it(name, () => {
        const sql = sqlOf(value, options);
        if (sql === undefined) return;
        const literal = `'${value.replaceAll("'", "''")}'`;
        expect(sql.trim().endsWith(`WHERE name = ${literal}`)).toBe(true);
      });
    }
  }

  it("rejects a backslash unless the policy enables it", () => {
    expect(sqlOf("c:\\temp")).toBeUndefined();
    expect(sqlOf("c:\\temp", backslashes)).toContain("'c:\\temp'");
  });

  it("rejects a backslash together with a single quote, whatever the policy says", () => {
    for (const value of hostile.filter((item) => item.includes("\\") && item.includes("'"))) {
      expect(sqlOf(value, backslashes)).toBeUndefined();
    }
  });

  it("rejects two single quotes in a row, which SQL would read as one", () => {
    expect(sqlOf("a''b")).toBeUndefined();
    expect(sqlOf("' OR ''='")).toBeUndefined();
  });

  it("accepts a single quote alone", () => {
    expect(sqlOf("it's")).toContain("'it''s'");
  });
});

describe("decoded arrays with holes", () => {
  it("are reported, and never accepted by validate alone", () => {
    const hole: unknown[] = new Array(1);
    const documents = [
      { source: "t", transforms: hole },
      { source: "t", transforms: [{ select: hole }] },
      { source: "t", transforms: [{ filter: { field: "a", operator: "in", value: hole } }] },
    ];
    for (const document of documents) {
      expect(validate(document).map((error) => error.code)).toEqual(["invalid_document"]);
    }
  });
});

describe("allowed_sources", () => {
  it("refuses the same table twice, so a column list cannot be dropped silently", () => {
    const options = {
      policy: { allowed_sources: ["employees", { table: "employees", columns: ["id"] }] },
    };
    expect(() => toPrql({ source: "employees" }, options)).toThrow(JsonToPrqlOptionsError);
  });
});

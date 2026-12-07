import prqlc from "prqlc";
import { describe, expect, it } from "vitest";
import { type Options, toPrql } from "../src/index.js";

function compiles(prql: string): boolean {
  try {
    prqlc.compile(prql);
    return true;
  } catch {
    return false;
  }
}

const tenant = { field: "tenant_id", operator: "==", value: 42 } as const;
const guard = "filter this.tenant_id == 42";
const count = (text: string, part: string) => text.split(part).length - 1;
const on = [{ left: "manager_id", right: "id" }];

describe("required filters cannot be bypassed without raw PRQL", () => {
  const options: Options = {
    policy: { required_filters: [{ table: "employees", filter: tenant }] },
  };

  // Each document mentions the guarded table `occurrences` times, in a different position.
  it.each<[string, number, unknown]>([
    ["root", 1, { source: "employees" }],
    ["root with alias", 1, { source: { table: "employees", alias: "x" } }],
    ["root as an object", 1, { source: { table: "employees" } }],
    ["join", 1, { source: "t", transforms: [{ join: "employees", using: ["id"] }] }],
    ["join with alias", 1, { source: "t", transforms: [{ join: "employees", alias: "e", on }] }],
    ["self join", 2, { source: "employees", transforms: [{ join: "employees", alias: "m", on }] }],
    [
      "subquery",
      1,
      { source: "t", transforms: [{ join: { source: "employees" }, alias: "e", on }] },
    ],
    [
      "subquery in a subquery",
      1,
      {
        source: "t",
        transforms: [
          {
            join: { source: "u", transforms: [{ join: { source: "employees" }, alias: "e", on }] },
            alias: "u",
            on,
          },
        ],
      },
    ],
    ["let", 1, { let: [{ name: "a", source: "employees" }], source: { ref: "a" } }],
    [
      "let used twice",
      1,
      {
        let: [{ name: "a", source: "employees" }],
        source: { ref: "a" },
        transforms: [{ append: { ref: "a" } }],
      },
    ],
    ["append", 1, { source: "t", transforms: [{ append: "employees" }] }],
    ["union", 1, { source: "t", transforms: [{ union: "employees" }] }],
    ["intersect", 1, { source: "t", transforms: [{ intersect: "employees" }] }],
    ["remove", 1, { source: "t", transforms: [{ remove: { table: "employees" } }] }],
    [
      "every position at once",
      4,
      {
        let: [{ name: "a", source: "employees" }],
        source: "employees",
        transforms: [
          { join: "employees", alias: "m", on },
          { append: { source: "employees", transforms: [{ take: 1 }] } },
        ],
      },
    ],
  ])("%s", (_name, occurrences, document) => {
    const prql = toPrql(document, options);
    expect(count(prql, guard)).toBe(occurrences);
    // The guard is always the line right after the table it protects.
    expect(count(prql, `employees\n${" ".repeat(0)}`)).toBeGreaterThan(0);
    for (const [index, line] of prql.split("\n").entries()) {
      if (/^\s*from (\w+ = )?employees$/.test(line)) {
        expect(prql.split("\n")[index + 1]?.trim()).toBe(guard);
      }
    }
  });

  it("a document filter is added after the guard, never instead of it", () => {
    const document = {
      source: "employees",
      transforms: [
        { filter: { or: [{ field: "tenant_id", operator: "==", value: 7 }, { expr: true }] } },
      ],
    };
    expect(toPrql(document, options)).toBe(
      `from employees\n${guard}\nfilter this.tenant_id == 7 || true\n`,
    );
  });

  it("a let cannot take the name of a guarded table", () => {
    const document = { let: [{ name: "employees", source: "other" }], source: "employees" };
    expect(() => toPrql(document, options)).toThrow(/is a let/);
  });
});

describe("allowed columns are enforced by prqlc", () => {
  const options: Options = {
    policy: {
      allowed_sources: [
        { table: "employees", columns: ["id", "name", "manager_id"] },
        { table: "departments", columns: ["id", "title"] },
      ],
    },
  };
  const join = { join: "departments", alias: "d", on: [{ left: "id", right: "id" }] };

  it.each<[string, unknown]>([
    ["an allowed column", { source: "employees", transforms: [{ select: ["name"] }] }],
    ["no select at all", { source: "employees" }],
    [
      "a join",
      { source: "employees", transforms: [join, { select: ["employees.name", "d.title"] }] },
    ],
    [
      "a let",
      {
        let: [{ name: "a", source: "employees" }],
        source: { ref: "a" },
        transforms: [{ select: ["id"] }],
      },
    ],
  ])("accepts %s", (_name, document) => {
    expect(compiles(toPrql(document, options))).toBe(true);
  });

  it.each<[string, unknown]>([
    ["select", { source: "employees", transforms: [{ select: ["salary"] }] }],
    [
      "filter",
      {
        source: "employees",
        transforms: [{ filter: { field: "salary", operator: ">", value: 1 } }],
      },
    ],
    ["sort", { source: "employees", transforms: [{ sort: ["-salary"] }] }],
    [
      "derive",
      { source: "employees", transforms: [{ derive: [{ alias: "x", field: "salary" }] }] },
    ],
    [
      "aggregate",
      {
        source: "employees",
        transforms: [{ aggregate: [{ alias: "x", type: "max", field: "salary" }] }],
      },
    ],
    [
      "an aliased source",
      { source: { table: "employees", alias: "e" }, transforms: [{ select: ["e.salary"] }] },
    ],
    ["a joined table", { source: "employees", transforms: [join, { select: ["d.budget"] }] }],
    [
      "a join condition",
      {
        source: "employees",
        transforms: [{ join: "departments", alias: "d", on: [{ left: "id", right: "budget" }] }],
      },
    ],
    [
      "a let",
      {
        let: [{ name: "a", source: "employees" }],
        source: { ref: "a" },
        transforms: [{ select: ["salary"] }],
      },
    ],
    [
      "a subquery",
      {
        source: "departments",
        transforms: [
          {
            join: {
              source: "employees",
              transforms: [{ filter: { field: "salary", operator: ">", value: 1 } }],
            },
            alias: "e",
            on: [{ left: "id", right: "id" }],
          },
        ],
      },
    ],
  ])("blocks another column in %s", (_name, document) => {
    expect(compiles(toPrql(document, options))).toBe(false);
  });

  it("only returns the allowed columns when the document has no select", () => {
    const sql = prqlc.compile(toPrql({ source: "employees" }, options));
    expect(sql).not.toMatch(/\*/);
    expect(sql).toMatch(/id,\s+name,\s+manager_id/);
  });
});

describe("defaults", () => {
  it("rejects raw PRQL and inline data unless enabled", () => {
    const raw = { source: "t", transforms: [{ derive: [{ alias: "x", expr: { prql: "1" } }] }] };
    const data = { source: { records: [{ id: 1 }] } };
    expect(() => toPrql(raw)).toThrow(/Raw PRQL/);
    expect(() => toPrql(data)).toThrow(/Inline data/);
    expect(toPrql(raw, { policy: { allow_raw_prql: true } })).toContain("x = (1)");
    expect(toPrql(data, { policy: { allow_inline_data: true } })).toBe("from [{id = 1}]\n");
  });
});

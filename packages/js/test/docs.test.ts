import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { type Options, toPrql } from "../src/index.js";
import { repositoryRoot } from "./fixtures.js";

// A ```json block that is a document, directly followed by a ```prql block, is an example the
// library must reproduce exactly. `<!-- options: {...} -->` before the pair gives the options.
const EXAMPLE =
  /(?:<!-- options: (.+?) -->\n)?```json\n((?:(?!```)[\s\S])*)```\n```prql\n((?:(?!```)[\s\S])*)```/g;

const pages = [
  "README.md",
  "packages/js/README.md",
  "packages/types/README.md",
  ...readdirSync(join(repositoryRoot, "spec/v1"))
    .filter((file) => file.endsWith(".md"))
    .map((file) => `spec/v1/${file}`),
];

describe("examples in the documentation", () => {
  const examples = pages.flatMap((page) => {
    const content = readFileSync(join(repositoryRoot, page), "utf8");
    return [...content.matchAll(EXAMPLE)].map((match, index) => ({
      name: `${page} #${index + 1}`,
      options: match[1] === undefined ? undefined : (JSON.parse(match[1]) as Options),
      document: JSON.parse(match[2] as string) as unknown,
      prql: match[3] as string,
    }));
  });

  it("finds the examples", () => {
    expect(examples.length).toBeGreaterThan(15);
  });

  it.each(examples.map((example) => [example.name, example] as const))("%s", (_name, example) => {
    expect(toPrql(example.document, example.options)).toBe(example.prql);
  });
});

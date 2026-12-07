// Regenerates everything that is derived from spec/v1: the JSON Schemas and the generated code of
// each language (one module per language in tools/generate/). Run with `pnpm generate`.
// `--check` fails when a file is stale.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { build } from "./build-schema.mjs";
import * as python from "./generate/python.mjs";
import * as rust from "./generate/rust.mjs";
import * as typescript from "./generate/typescript.mjs";
import { root } from "./lib/data.mjs";

const languages = [typescript, python, rust];

async function files() {
  const generated = await Promise.all(languages.map((language) => language.files()));
  return Object.assign({ ...build() }, ...generated);
}

const check = process.argv.includes("--check");
let stale = 0;
for (const [path, content] of Object.entries(await files())) {
  const target = new URL(path, `file://${root}`);
  if (check) {
    const current = existsSync(target) ? readFileSync(target, "utf8") : null;
    if (current !== content) {
      console.error(`stale: ${path}`);
      stale += 1;
    }
    continue;
  }
  mkdirSync(dirname(target.pathname), { recursive: true });
  writeFileSync(target, content);
  console.log(`wrote ${path}`);
}
if (stale > 0) {
  console.error("Run `pnpm generate` and commit the result.");
  process.exit(1);
}

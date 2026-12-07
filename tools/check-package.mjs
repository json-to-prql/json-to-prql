// Checks what would be published for a package: `node tools/check-package.mjs packages/js`.
// Run after the package is built.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const directory = resolve(process.argv[2] ?? "");
const manifest = JSON.parse(readFileSync(join(directory, "package.json"), "utf8"));
const problems = [];

const [packed] = JSON.parse(
  execFileSync("npm", ["pack", "--dry-run", "--json"], { cwd: directory, encoding: "utf8" }),
);
const files = packed.files.map((file) => file.path).sort();
const allowed =
  /^(dist\/index\.(js|cjs|d\.ts|d\.cts)|package\.json|README\.md|CHANGELOG\.md|LICENSE)$/;
for (const file of files) {
  if (!allowed.test(file)) problems.push(`unexpected file in the package: ${file}`);
}
for (const file of [
  "README.md",
  "CHANGELOG.md",
  "LICENSE",
  "dist/index.js",
  "dist/index.cjs",
  "dist/index.d.ts",
  "dist/index.d.cts",
]) {
  if (!files.includes(file)) problems.push(`missing from the package: ${file}`);
}

for (const key of ["dependencies", "peerDependencies", "optionalDependencies"]) {
  if (Object.keys(manifest[key] ?? {}).length > 0) problems.push(`${key} must be empty`);
}

const targets = Object.values(manifest.exports["."]).flatMap((entry) => Object.values(entry));
for (const target of [manifest.main, manifest.module, manifest.types, ...targets]) {
  if (!existsSync(join(directory, target))) problems.push(`${target} does not exist`);
}

const esm = await import(pathToFileURL(join(directory, manifest.module)).href);
const cjs = createRequire(import.meta.url)(join(directory, manifest.main));
const names = (module) =>
  Object.keys(module)
    .filter((name) => name !== "default")
    .sort()
    .join();
if (names(esm) !== names(cjs)) problems.push("the ESM and CJS builds export different names");
if (names(esm) === "") problems.push("the package exports nothing");
if (typeof esm.toPrql === "function") {
  const document = { source: "employees", transforms: [{ take: 1 }] };
  for (const build of [esm, cjs]) {
    if (build.toPrql(document) !== "from employees\ntake 1\n")
      problems.push("toPrql is broken in a build");
  }
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(
  `${manifest.name}@${manifest.version}: ${files.length} files, ${packed.size} bytes packed`,
);

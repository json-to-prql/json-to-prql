import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../", import.meta.url));

export function readJson(relativePath) {
  return JSON.parse(readFileSync(new URL(relativePath, `file://${root}`), "utf8"));
}

export function specData(name) {
  return readJson(`spec/v1/data/${name}.json`);
}

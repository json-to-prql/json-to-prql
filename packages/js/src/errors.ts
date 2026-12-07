import type { ErrorCode } from "./generated/constants.js";
import { text } from "./utils/text/text.js";

/** One problem found in a document. `path` is a JSON Pointer (RFC 6901) into the document. */
export interface ValidationError {
  code: ErrorCode;
  path: string;
  message: string;
}

/** Thrown by `toPrql` when the document is invalid. Carries every error, not only the first. */
export class JsonToPrqlError extends Error {
  readonly errors: ValidationError[];

  constructor(errors: ValidationError[]) {
    const [first] = errors;
    const more = errors.length > 1 ? ` (and ${errors.length - 1} more)` : "";
    super(first ? `${first.message} at "${first.path}"${more}` : "Invalid document");
    this.name = "JsonToPrqlError";
    this.errors = errors;
  }
}

/** Thrown when the `options` given by the back end are malformed. A programming error. */
export class JsonToPrqlOptionsError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "JsonToPrqlOptionsError";
  }
}

export type PathSegment = string | number;
export type Path = readonly PathSegment[];

function pointer(path: Path): string {
  return path
    .map((segment) => `/${String(segment).replaceAll("~", "~0").replaceAll("/", "~1")}`)
    .join("");
}

/** Collects errors and returns them in the order the spec defines: by path, then by code. */
export class Report {
  private readonly found = new Map<string, ValidationError>();

  add(code: ErrorCode, path: Path, message: string): void {
    const error = { code, path: pointer(path), message };
    const key = `${error.path}\u0000${code}`;
    if (!this.found.has(key)) this.found.set(key, error);
  }

  get failed(): boolean {
    return this.found.size > 0;
  }

  list(): ValidationError[] {
    return [...this.found.values()].sort(
      (a, b) => text.compare(a.path, b.path) || text.compare(a.code, b.code),
    );
  }
}

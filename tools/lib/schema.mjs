import Ajv from "ajv/dist/2020.js";
import { readJson } from "./data.mjs";

// The schema uses standard draft 2020-12 features that Ajv's strict mode flags as style issues
// (union types, `required` inside `oneOf` branches), so those two checks are relaxed.
export function createValidators() {
  const ajv = new Ajv({
    strict: true,
    strictRequired: false,
    strictTypes: false,
    allowUnionTypes: true,
    allErrors: true,
  });
  const documentSchema = readJson("spec/v1/schema.json");
  const optionsSchema = readJson("spec/v1/policy.schema.json");
  ajv.addSchema(documentSchema);
  return {
    document: ajv.getSchema(documentSchema.$id),
    options: ajv.compile(optionsSchema),
    errorsText: (errors) => ajv.errorsText(errors),
  };
}

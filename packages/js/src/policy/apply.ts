import type { Document, Query, Relation, Source, Transform } from "../ast.js";
import { settings as policy, type Settings } from "./settings.js";

type Table = Extract<Source, { kind: "table" }>;

/** The transforms the policy puts right after a table: required filters, then allowed columns. */
function guards(settings: Settings, table: Table): Transform[] {
  const filters: Transform[] = settings.requiredFilters
    .filter((entry) => policy.is.sameTable(entry.path, table.path))
    .map((entry) => ({ kind: "filter", condition: entry.condition }));
  const columns = settings.allowedSources?.find((entry) =>
    policy.is.sameTable(entry.path, table.path),
  )?.columns;
  if (!columns) return filters;
  return [
    ...filters,
    {
      kind: "select",
      items: columns.map((column) => ({ expr: { kind: "column", path: ["this", column] } })),
    },
  ];
}

function guardQuery(settings: Settings, query: Query): Query {
  const transforms = query.transforms.map((transform) => guardTransform(settings, transform));
  if (query.source.kind !== "table") return { source: query.source, transforms };
  return { source: query.source, transforms: [...guards(settings, query.source), ...transforms] };
}

/** A guarded table outside the start of a pipeline becomes a subquery that carries its guards. */
function guardRelation(
  settings: Settings,
  relation: Relation,
): { relation: Relation; wrapped: boolean } {
  if (relation.kind === "query") {
    return {
      relation: { kind: "query", query: guardQuery(settings, relation.query) },
      wrapped: false,
    };
  }
  if (relation.kind !== "table") return { relation, wrapped: false };
  const transforms = guards(settings, relation);
  if (transforms.length === 0) return { relation, wrapped: false };
  return { relation: { kind: "query", query: { source: relation, transforms } }, wrapped: true };
}

function guardTransform(settings: Settings, transform: Transform): Transform {
  switch (transform.kind) {
    case "join": {
      const { relation, wrapped } = guardRelation(settings, transform.relation);
      // Keeps the name the document uses for the relation: without an alias, the table name.
      const table =
        transform.relation.kind === "table" ? transform.relation.path.at(-1) : undefined;
      const alias = transform.alias ?? (wrapped ? table : undefined);
      return alias === undefined ? { ...transform, relation } : { ...transform, relation, alias };
    }
    case "append":
    case "union":
    case "intersect":
    case "remove":
      return { ...transform, relation: guardRelation(settings, transform.relation).relation };
    default:
      return transform;
  }
}

const GROWING: ReadonlySet<Transform["kind"]> = new Set(["join", "append", "union"]);

/** Applies the parts of the policy that change the query instead of rejecting it. */
export function applyPolicy(document: Document, settings: Settings): Document {
  const query = guardQuery(settings, document.query);
  // Bounded after a `take`, until a transform that can add rows again.
  let paged = false;
  for (const transform of query.transforms) {
    if (transform.kind === "take") paged = true;
    if (GROWING.has(transform.kind)) paged = false;
  }
  return {
    ...document,
    lets: document.lets.map((definition) => ({
      name: definition.name,
      query: guardQuery(settings, definition.query),
    })),
    query:
      settings.defaultTake === undefined || paged
        ? query
        : {
            source: query.source,
            transforms: [
              ...query.transforms,
              { kind: "take", take: settings.defaultTake, offset: 0 },
            ],
          },
  };
}

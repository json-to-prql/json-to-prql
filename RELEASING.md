# Releasing

To release a package, change `version` in its `package.json`, update its `CHANGELOG.md` and merge
to `main`. The `Release` workflow does the rest: it publishes every package whose version is not on
npm yet and tags the commit.

| Package                     | Folder           | Tag created        |
| --------------------------- | ---------------- | ------------------ |
| `json-to-prql` (npm)        | `packages/js`    | `js/v<version>`    |
| `@json-to-prql/types` (npm) | `packages/types` | `types/v<version>` |

A published version can never be replaced: fix forward with a new patch version.

## Versions

- While the format is not stable, packages are `0.x` and are versioned independently.
- From `1.0.0`, every package follows the version of the spec: spec `1.3` is implemented by
  `1.3.x` of each package. The patch number belongs to the package.

## Dry run

Run the workflow by hand (**Actions → Release → Run workflow**). It runs every check, builds both
packages and executes `npm publish --dry-run`. Nothing is published.

## One-time setup on npm

The workflow publishes through npm **trusted publishing** (OIDC); there is no token to store. For
each package, in its settings on npmjs.com, add a trusted publisher:

| Field                | Value          |
| -------------------- | -------------- |
| Publisher            | GitHub Actions |
| Organization or user | `json-to-prql` |
| Repository           | `json-to-prql` |
| Workflow filename    | `release.yml`  |
| Environment          | (empty)        |

Until this is done for a package, its publish step fails and nothing is released.

# Releasing

Nothing is published automatically. A release happens when someone pushes a tag.

## Versions

- While the format is not stable, packages are `0.x` and are versioned independently.
- From `1.0.0`, every package follows the version of the spec: spec `1.3` is implemented by
  `1.3.x` of each package. The patch number belongs to the package.
- Tags are prefixed by the package folder, so each release workflow reacts only to its own tags.

| Package                     | Folder           | Tag            | Workflow            |
| --------------------------- | ---------------- | -------------- | ------------------- |
| `json-to-prql` (npm)        | `packages/js`    | `js/v0.1.0`    | `release-js.yml`    |
| `@json-to-prql/types` (npm) | `packages/types` | `types/v0.1.0` | `release-types.yml` |

## One-time setup on npm

These steps need the owner of the npm organization and cannot be done from this repository:

1. Create the `@json-to-prql` scope (organization) on npm.
2. For each package, configure **trusted publishing** on npm with this repository and the name of
   its release workflow. The workflows publish through OIDC; there is no token to store.

Until this is done, the publish step fails and nothing is released.

## Dry run

Run the release workflow by hand (**Actions → Release JS → Run workflow**). It runs every check,
builds the package and executes `npm publish --dry-run`. Nothing is published.

## Releasing a package

1. Update `version` in the package's `package.json` and its `CHANGELOG.md`; merge to `main`.
2. Run the dry run and read the list of files.
3. Tag the merge commit and push the tag:

   ```sh
   git tag js/v0.1.0
   git push origin js/v0.1.0
   ```

The workflow refuses to publish when the tag and `package.json` disagree. A published version can
never be replaced: fix forward with a new patch version.

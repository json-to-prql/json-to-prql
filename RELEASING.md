# Releasing

Releasing is a merge. [Changesets](https://changesets.dev) versions the packages and writes their
changelogs; the [`Release`](.github/workflows/release.yml) workflow publishes them to npm through
**trusted publishing** (OIDC, with provenance). There is no npm token anywhere.

## Day to day

1. **A pull request that changes what a package ships adds a changeset**: run `pnpm changeset`,
   pick the bump and write the line for the changelog, and commit the `.changeset/*.md` file. CI
   fails a pull request that should have one. Tests, docs, fixtures and tooling need none.
2. After the merge, the workflow opens or updates the **Version Packages** pull request. It bumps
   the versions, writes the `CHANGELOG.md` files and deletes the changesets.
3. **Merge the Version Packages pull request to release.** The workflow builds, checks and
   publishes the packages, pushes the git tags (`json-to-prql@0.1.0`, ...) and creates the GitHub
   releases.

A pull request opened by the workflow does not start CI by itself: close and reopen the Version
Packages pull request to get the checks before merging it.

Never bump a version or edit a changelog by hand. From the merge of the Version Packages pull
request until its `Release` run has finished, merge nothing else.

## Versions

- `json-to-prql` and `@json-to-prql/types` always share a version.
- While the format is not stable, the version is `0.x`: a breaking change is a `minor`, anything
  else a `patch`.
- From `1.0.0`, the packages follow the version of the spec: spec `1.3` is implemented by `1.3.x`.

A published version can never be replaced: fix forward with a new patch version.

## One-time setup

npm can only trust a publisher for a package that already exists, so the first publish is a manual
`0.0.0` stub. Do these steps once, in order.

1. **Let the workflow open pull requests.** In the organization and then in the repository,
   _Settings → Actions → General → Workflow permissions_: enable **Allow GitHub Actions to create
   and approve pull requests**.
2. **The `npm` environment.** In the repository's _Settings → Environments_, create an environment
   named exactly `npm`, and restrict its deployment branches to `main`.
3. **The stub.** With both packages at `0.0.0`, from a clean checkout of `main`:

   ```sh
   pnpm install --frozen-lockfile
   pnpm build
   pnpm --filter "./packages/*" publish --access public
   ```

4. **The trusted publisher**, with npm 11.15 or later:

   ```sh
   npm trust github json-to-prql --file release.yml --repo json-to-prql/json-to-prql --environment npm --allow-publish
   npm trust github @json-to-prql/types --file release.yml --repo json-to-prql/json-to-prql --environment npm --allow-publish
   ```

5. **Merge the Version Packages pull request.** It publishes the first real version.
6. **Lock it down.** On npm, for each package, _Settings → Publishing access_: require two-factor
   authentication and disallow tokens.

## Adding a package

A new package under `packages/` starts at `0.0.0`, is added to the `fixed` group in
`.changeset/config.json`, and needs steps 3 and 4 above for its name before its first release.

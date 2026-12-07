# Releasing

Each language has its own release flow and its own versions:
[npm](#npm-packages), [Python](#python-package) and [Rust](#rust-crate).

## npm packages

Releasing is a merge. [Changesets](https://changesets.dev) versions the packages and writes their
changelogs; the [`Release`](.github/workflows/release.yml) workflow publishes them to npm through
**trusted publishing** (OIDC, with provenance). There is no npm token anywhere.

### Day to day

1. **A pull request that changes what a package ships adds a changeset**: run `pnpm changeset`,
   pick the bump and write the line for the changelog, and commit the `.changeset/*.md` file. CI
   fails a pull request that should have one. Tests, docs, fixtures and tooling need none.
2. After the merge, the workflow opens or updates the **Version Packages** pull request. It bumps
   the versions, writes the `CHANGELOG.md` files and deletes the changesets.
3. **Merge the Version Packages pull request to release.** The workflow builds, checks and
   publishes the packages, pushes the git tags (`@json-to-prql/core@0.1.0`, ...) and creates the GitHub
   releases.

A pull request opened by the workflow does not start CI by itself: close and reopen the Version
Packages pull request to get the checks before merging it.

Never bump a version or edit a changelog by hand. From the merge of the Version Packages pull
request until its `Release` run has finished, merge nothing else.

### Versions

- `@json-to-prql/core` and `@json-to-prql/types` always share a version.
- While the format is not stable, the version is `0.x`: a breaking change is a `minor`, anything
  else a `patch`.
- From `1.0.0`, the packages follow the version of the spec: spec `1.3` is implemented by `1.3.x`.

A published version can never be replaced: fix forward with a new patch version.

### One-time setup

npm can only trust a publisher for a package that already exists, so the first publish of
a package is manual. Do these steps once, in order.

1. **Let the workflow open pull requests.** In the organization and then in the repository,
   _Settings → Actions → General → Workflow permissions_: enable **Allow GitHub Actions to create
   and approve pull requests**.
2. **The `npm` environment.** In the repository's _Settings → Environments_, create an environment
   named exactly `npm`, and restrict its deployment branches to `main`.
3. **The first publish.** From a clean checkout of `main`:

   ```sh
   pnpm install --frozen-lockfile
   pnpm build
   pnpm --filter "./packages/*" publish --access public
   ```

4. **The trusted publisher**, with npm 11.15 or later:

   ```sh
   npm trust github @json-to-prql/core --file release.yml --repo json-to-prql/json-to-prql --environment npm --allow-publish
   npm trust github @json-to-prql/types --file release.yml --repo json-to-prql/json-to-prql --environment npm --allow-publish
   ```

5. **Merge the Version Packages pull request.** From here on, the workflow publishes.
6. **Lock it down.** On npm, for each package, _Settings → Publishing access_: require two-factor
   authentication and disallow tokens.

### Adding a package

A new package under `packages/` is added to the `fixed` group in
`.changeset/config.json`, and needs steps 3 and 4 above for its name before its first release.

## Python package

`json-to-prql` on PyPI is released by the
[`Release Python`](.github/workflows/release-python.yml) workflow through PyPI **trusted
publishing** (OIDC). There is no PyPI token anywhere.

### Day to day

1. In a pull request, set the new `version` in `packages/python/pyproject.toml`, add its entry to
   `packages/python/CHANGELOG.md` and run `uv lock` in `packages/python` (the lock file records
   the version).
2. **Merge it to release.** On a push to `main` that changes `pyproject.toml`, the workflow runs
   the checks of the package, builds the wheel and the source distribution, verifies that they
   hold only the library, the README and the license, and asks PyPI whether the version exists.
   Only a version PyPI does not have is published; then the workflow pushes the git tag
   `python/v<version>`.

The summary of the run says what it decided: whether the version is already on PyPI and whether
the run publishes.

A change to `pyproject.toml` that keeps the version (a new classifier, a tool setting) runs the
same checks and publishes nothing.

To rehearse a release, run the workflow by hand (_Actions → Release Python → Run workflow_). A
manual run is a dry run: it builds, checks and lists the content of the package, and never
publishes or tags.

### Versions

- The Python package has its own version, independent of the npm packages.
- While the format is not stable, the version is `0.x`: a breaking change bumps the minor, anything
  else the patch.
- From `1.0.0`, the package follows the version of the spec: spec `1.3` is implemented by `1.3.x`.

A published version can never be replaced: fix forward with a new patch version.

### One-time setup

PyPI can trust a publisher for a project that does not exist yet, so the first release is also
made by the workflow. Do these steps once, before the first release.

1. **The `pypi` environment.** In the repository's _Settings → Environments_, create an
   environment named exactly `pypi`, and restrict its deployment branches to `main`.
2. **The pending trusted publisher.** Sign in to [PyPI](https://pypi.org) with the account that
   will own the project, open _Your account → Publishing_ and add a pending publisher for GitHub
   with:

   | Field             | Value                |
   | ----------------- | -------------------- |
   | PyPI project name | `json-to-prql`       |
   | Owner             | `json-to-prql`       |
   | Repository name   | `json-to-prql`       |
   | Workflow name     | `release-python.yml` |
   | Environment name  | `pypi`               |

   A pending publisher does not reserve the name: until the first release, someone else can still
   register `json-to-prql`. Keep the time between this step and the first release short.
3. **Enable publishing.** In the repository's _Settings → Secrets and variables → Actions →
   Variables_, create the repository variable `PYPI_RELEASE` with the value `enabled`. Without it
   the workflow builds and checks the package and never publishes.
4. **The first release.** The version in `packages/python/pyproject.toml` is not on PyPI yet, so
   the next push to `main` that changes this file publishes it: merge a pull request that touches
   the file. The first publication creates the project and turns the pending publisher into a
   regular one.
5. **Lock it down.** On PyPI, enable two-factor authentication for the owner account and do not
   create API tokens for the project.

Do not rename `release-python.yml` or the `pypi` environment afterwards: PyPI matches both.

## Rust crate

`json-to-prql` on crates.io is released by the
[`Release Rust`](.github/workflows/release-rust.yml) workflow through crates.io **trusted
publishing** (OIDC). After the first publication there is no crates.io token anywhere.

### Day to day

1. In a pull request, set the new `version` in `packages/rust/Cargo.toml`, add its entry to
   `packages/rust/CHANGELOG.md` and run `cargo check` in `packages/rust` (the lock file records
   the version).
2. **Merge it to release.** On a push to `main` that changes `Cargo.toml`, the workflow runs the
   checks of the crate, packages it, verifies that it holds only the library, the README, the
   changelog and the license, builds the packaged crate, and asks crates.io whether the version
   exists. Only a version crates.io does not have is published; then the workflow pushes the git
   tag `rust/v<version>`.

The summary of the run says what it decided: whether the version is already on crates.io and
whether the run publishes.

A change to `Cargo.toml` that keeps the version (a new keyword, a dependency bound) runs the same
checks and publishes nothing.

To rehearse a release, run the workflow by hand (_Actions → Release Rust → Run workflow_). A
manual run is a dry run: it checks, packages and lists the content of the crate, and never
publishes or tags.

### Versions

- The Rust crate has its own version, independent of the other packages.
- While the format is not stable, the version is `0.x`: a breaking change bumps the minor, anything
  else the patch.
- From `1.0.0`, the crate follows the version of the spec: spec `1.3` is implemented by `1.3.x`.

A published version can never be replaced: fix forward with a new patch version. `cargo yank`
only stops new projects from choosing a version.

### One-time setup

crates.io can only trust a publisher for a crate that already exists, so the first publication is
manual, with an API token. Do these steps once, in order.

1. **The `crates-io` environment.** In the repository's _Settings → Environments_, create an
   environment named exactly `crates-io`, and restrict its deployment branches to `main`.
2. **The first publication.** Sign in to [crates.io](https://crates.io) with the GitHub account
   that will own the crate, verify its email address and create an API token with the scope
   `publish-new` (_Account Settings → API Tokens_). Then, from a clean checkout of `main`:

   ```sh
   cd packages/rust
   scripts/check-package.sh
   cargo publish --locked --token <token>
   git tag rust/v0.1.0
   git push origin rust/v0.1.0
   ```

   Revoke the token on crates.io right after.
3. **The trusted publisher.** On crates.io, open the crate's _Settings → Trusted Publishing_, add
   a GitHub publisher with:

   | Field             | Value              |
   | ----------------- | ------------------ |
   | Repository owner  | `json-to-prql`     |
   | Repository name   | `json-to-prql`     |
   | Workflow filename | `release-rust.yml` |
   | Environment       | `crates-io`        |

4. **Enable publishing.** In the repository's _Settings → Secrets and variables → Actions →
   Variables_, create the repository variable `CRATES_RELEASE` with the value `enabled`. Without
   it the workflow checks and packages the crate and never publishes.
5. **Lock it down.** In the same settings page of the crate, turn on the option that accepts new
   versions only through trusted publishing, and keep no API token that can publish the crate.

From here on, a version that crates.io does not have is published by the workflow.

Do not rename `release-rust.yml` or the `crates-io` environment afterwards: crates.io matches
both.

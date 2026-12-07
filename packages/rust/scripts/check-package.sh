#!/usr/bin/env bash
# Checks what would be published: `scripts/check-package.sh`, in packages/rust.
#
# The crate may hold the library, the README, the changelog and the license, plus the files Cargo
# adds by itself, and nothing else: no tests, no fixtures. Its only dependency is serde_json.
# Arguments are passed on to `cargo package` (`--allow-dirty` for a tree with uncommitted changes).
set -euo pipefail
cd "$(dirname "$0")/.."

problems=0
problem() {
  echo "$1" >&2
  problems=$((problems + 1))
}

files="$(cargo package --list --locked "$@")"

while IFS= read -r file; do
  case "$file" in
    .cargo_vcs_info.json | Cargo.lock | Cargo.toml | Cargo.toml.orig) ;;
    README.md | LICENSE | CHANGELOG.md) ;;
    src/*.rs)
      [[ "$file" =~ ^src/([a-z_]+/)*[a-z_]+\.rs$ ]] || problem "unexpected file in the crate: $file"
      ;;
    *) problem "unexpected file in the crate: $file" ;;
  esac
done <<< "$files"

for file in Cargo.toml README.md LICENSE CHANGELOG.md src/lib.rs src/generated/constants.rs; do
  grep --quiet --line-regexp --fixed-strings "$file" <<< "$files" || problem "missing from the crate: $file"
done

dependencies="$(cargo tree --locked --edges normal --depth 1 --prefix none | tail --lines +2 | cut --delimiter ' ' --fields 1 | sort | paste --serial --delimiters ' ')"
[[ "$dependencies" == "serde_json" ]] || problem "the only dependency must be serde_json, found: ${dependencies:-none}"

head --lines 1 README.md | grep --quiet --line-regexp --fixed-strings "# json-to-prql" || problem "the README does not start with the name of the crate"
cmp --silent LICENSE ../../LICENSE || problem "LICENSE differs from the license of the repository"

if ((problems > 0)); then
  exit 1
fi
echo "json-to-prql: $(wc --lines <<< "$files") files, depends on $dependencies"

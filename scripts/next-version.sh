#!/usr/bin/env bash
# Prints the version the next release will get, for labelling beta and
# preview builds. Decided by the Conventional Commits since the last
# release tag (imferno-core-v<current version>):
#   a breaking change (`type!:` or a `BREAKING CHANGE` footer) -> next major
#   a `feat` commit                                             -> next minor
#   anything else                                               -> next patch
# The release itself is versioned by release-plz; this only names the
# builds in between so they don't look like a patch of the last release.
set -euo pipefail
cd "$(dirname "$0")/.."

current=$(grep '^version' crates/imferno-core/Cargo.toml | head -1 | sed 's/.*"\(.*\)"/\1/')
IFS=. read -r major minor patch <<<"$current"
tag="imferno-core-v${current}"

if ! git rev-parse -q --verify "refs/tags/${tag}" >/dev/null; then
  echo "next-version: tag ${tag} not found (shallow clone or no tags?); assuming a patch" >&2
  echo "${major}.${minor}.$((patch + 1))"
  exit 0
fi

log=$(git log --format='%s%n%b' "${tag}..HEAD")
if grep -qE '^[a-z]+(\([^)]*\))?!:|^BREAKING[ -]CHANGE' <<<"$log"; then
  echo "$((major + 1)).0.0"
elif grep -qE '^feat(\([^)]*\))?:' <<<"$log"; then
  echo "${major}.$((minor + 1)).0"
else
  echo "${major}.${minor}.$((patch + 1))"
fi

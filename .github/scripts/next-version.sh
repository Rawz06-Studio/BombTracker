#!/usr/bin/env bash
# Prints the next app version, x.y.build (docs/03-rules.md §7.1).
#
# Usage: next-version.sh <build-number> [major]
#   build-number  the run number of the release workflow, which never resets
#   major         "true" to start a new major version (the 1.0 release, a migration)
#
# It reads the first-parent commits since the last tag. With merge commits,
# those are the merged pull requests, whose subject is the pull request title.
set -euo pipefail

build_number="$1"
force_major="${2:-false}"

last_tag="$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || true)"
if [[ -z "$last_tag" ]]; then
  major=0
  minor=0
  subjects="$(git log --first-parent --format=%s HEAD)"
else
  version="${last_tag#v}"
  major="${version%%.*}"
  minor_and_build="${version#*.}"
  minor="${minor_and_build%%.*}"
  subjects="$(git log --first-parent --format=%s "${last_tag}..HEAD")"
fi

has_feature=false
has_breaking_change=false
while IFS= read -r subject; do
  if [[ "$subject" =~ ^[a-z]+(\([^\)]*\))?!: ]]; then
    has_breaking_change=true
  elif [[ "$subject" =~ ^feat(\([^\)]*\))?: ]]; then
    has_feature=true
  fi
done <<< "$subjects"

if [[ "$force_major" == "true" ]]; then
  major=$((major + 1))
  minor=0
elif [[ "$has_breaking_change" == "true" && "$major" -ge 1 ]]; then
  # A migration. During 0.x a breaking change only counts as a feature:
  # 1.0 is started by hand with "major".
  major=$((major + 1))
  minor=0
elif [[ "$has_feature" == "true" || "$has_breaking_change" == "true" ]]; then
  minor=$((minor + 1))
fi

echo "${major}.${minor}.${build_number}"

#!/usr/bin/env bash
# Prints the next app version, x.y.build or x.y.build-rc.n (docs/03-rules.md §7.1).
#
# Usage: next-version.sh <build-number> [major] [stage]
#   build-number  the run number of the release workflow, which never resets
#   major         "true" to start a new major version (the 1.0 release, a migration)
#   stage         "same" (default): keep the stage of the last release; during
#                 a series of release candidates, a merged feature (breaking
#                 or not) moves to the next one
#                 "rc": start a series of release candidates, or the next one
#                 "stable": drop the release candidate suffix
#
# It reads the first-parent commits since the last tag. With merge commits,
# those are the merged pull requests, whose subject is the pull request title.
set -euo pipefail

build_number="$1"
force_major="${2:-false}"
stage="${3:-same}"

case "$stage" in
  same | rc | stable) ;;
  *)
    echo "unknown stage \"$stage\": expected same, rc or stable" >&2
    exit 2
    ;;
esac

last_tag="$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || true)"
# The release candidate number of the last release, 0 for a stable one.
last_rc=0
if [[ -z "$last_tag" ]]; then
  major=0
  minor=0
  subjects="$(git log --first-parent --format=%s HEAD)"
else
  version="${last_tag#v}"
  if [[ "$version" == *-rc.* ]]; then
    last_rc="${version##*-rc.}"
    version="${version%%-rc.*}"
  fi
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

# A series of release candidates validates a frozen x.y (docs/03-rules.md §7.1),
# up to and including its stable release.
in_rc_series=false
if [[ "$last_rc" -gt 0 && "$force_major" != "true" ]]; then
  in_rc_series=true
fi

if [[ "$force_major" == "true" ]]; then
  major=$((major + 1))
  minor=0
elif [[ "$in_rc_series" == "true" ]]; then
  : # x.y stay as they are until the stable release.
elif [[ "$has_breaking_change" == "true" && "$major" -ge 1 ]]; then
  # A migration. During 0.x a breaking change only counts as a feature:
  # 1.0 is started by hand with "major".
  major=$((major + 1))
  minor=0
elif [[ "$has_feature" == "true" || "$has_breaking_change" == "true" ]]; then
  minor=$((minor + 1))
fi

case "$stage" in
  rc)
    if [[ "$force_major" == "true" ]]; then
      rc=1
    else
      rc=$((last_rc + 1))
    fi
    ;;
  stable) rc=0 ;;
  same)
    if [[ "$force_major" == "true" ]]; then
      rc=0
    elif [[ "$in_rc_series" == "true" && ( "$has_feature" == "true" || "$has_breaking_change" == "true" ) ]]; then
      # A new feature is a new series of tests; a fix only changes the build.
      rc=$((last_rc + 1))
    else
      rc="$last_rc"
    fi
    ;;
esac

if [[ "$rc" -gt 0 ]]; then
  echo "${major}.${minor}.${build_number}-rc.${rc}"
else
  echo "${major}.${minor}.${build_number}"
fi

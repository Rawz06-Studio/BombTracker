#!/usr/bin/env bash
# Writes latest.json, the manifest Tauri's updater reads, and attaches it to
# the release (docs/06-architecture.md §9). Each platform points to its signed
# installer of the release; the notes are the release notes.
#
# Usage: update-manifest.sh <tag>
set -euo pipefail

tag="$1"
version="${tag#v}"
base="https://github.com/${GITHUB_REPOSITORY}/releases/download/${tag}"
signatures="$(mktemp -d)"
gh release download "$tag" --pattern '*.sig' --dir "$signatures"

# A platform whose build did not finish (a runner GitHub could not provide,
# for instance) is left out: the others still get the update, and running its
# build again writes the manifest again with it.
platforms='{}'
add_platform() {
  local key="$1"
  local file="$2"
  local signature_file="$signatures/$file.sig"
  if [[ ! -f "$signature_file" ]]; then
    echo "::warning::$file is not in $tag: $key is left out of latest.json."
    return
  fi
  platforms="$(jq --arg key "$key" --arg signature "$(cat "$signature_file")" \
    --arg url "$base/$file" '. + {($key): {signature: $signature, url: $url}}' <<< "$platforms")"
}

add_platform darwin-aarch64 BombTracker-macOS.app.tar.gz
add_platform darwin-x86_64 BombTracker-macOS.app.tar.gz
add_platform windows-x86_64 BombTracker-Windows-setup.exe
add_platform linux-x86_64 BombTracker-Linux.AppImage

if [[ "$platforms" == '{}' ]]; then
  echo "no installer in $tag: latest.json is not written" >&2
  exit 1
fi

jq --null-input \
  --arg version "$version" \
  --arg notes "$(gh release view "$tag" --json body --jq .body)" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --argjson platforms "$platforms" \
  '{ version: $version, notes: $notes, pub_date: $date, platforms: $platforms }' > latest.json

gh release upload "$tag" latest.json --clobber

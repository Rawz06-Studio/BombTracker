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

signature() {
  local file="$signatures/RawZTracker-${version}-$1.sig"
  if [[ ! -f "$file" ]]; then
    echo "missing signature: $file" >&2
    exit 1
  fi
  cat "$file"
}

jq --null-input \
  --arg version "$version" \
  --arg notes "$(gh release view "$tag" --json body --jq .body)" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg base "$base" \
  --arg prefix "RawZTracker-${version}" \
  --arg mac "$(signature macOS.app.tar.gz)" \
  --arg windows "$(signature Windows-setup.exe)" \
  --arg linux "$(signature Linux.AppImage)" \
  '{
    version: $version,
    notes: $notes,
    pub_date: $date,
    platforms: {
      "darwin-aarch64": { signature: $mac, url: "\($base)/\($prefix)-macOS.app.tar.gz" },
      "darwin-x86_64": { signature: $mac, url: "\($base)/\($prefix)-macOS.app.tar.gz" },
      "windows-x86_64": { signature: $windows, url: "\($base)/\($prefix)-Windows-setup.exe" },
      "linux-x86_64": { signature: $linux, url: "\($base)/\($prefix)-Linux.AppImage" }
    }
  }' > latest.json

gh release upload "$tag" latest.json --clobber

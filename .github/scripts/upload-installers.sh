#!/usr/bin/env bash
# Gives the installers of one platform readable names and attaches them to
# the release, such as RawZTracker-0.1.13-macOS.dmg.
#
# Usage: upload-installers.sh <tag> <rust target>
set -euo pipefail

tag="$1"
target="$2"
version="${tag#v}"
bundle="target/${target}/release/bundle"
out="release-files"
mkdir -p "$out"

copy() {
  local pattern="$1" name="$2"
  local found
  found="$(find "$bundle" -path "$pattern" -type f | head -n 1)"
  if [[ -z "$found" ]]; then
    echo "missing installer: $pattern" >&2
    exit 1
  fi
  cp "$found" "$out/RawZTracker-${version}-${name}"
}

case "$target" in
  universal-apple-darwin)
    copy "*/dmg/*.dmg" "macOS.dmg"
    ;;
  x86_64-pc-windows-msvc)
    copy "*/nsis/*-setup.exe" "Windows-setup.exe"
    ;;
  x86_64-unknown-linux-gnu)
    copy "*/appimage/*.AppImage" "Linux.AppImage"
    copy "*/deb/*.deb" "Linux-Debian-Ubuntu.deb"
    ;;
  *)
    echo "unknown target: $target" >&2
    exit 1
    ;;
esac

gh release upload "$tag" "$out"/* --clobber

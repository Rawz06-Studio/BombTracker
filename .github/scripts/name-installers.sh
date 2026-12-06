#!/usr/bin/env bash
# Gives the installers of one platform readable names, such as
# BombTracker-0.1.13-macOS.dmg, in the release-files folder
# (docs/06-architecture.md §9).
#
# Usage: name-installers.sh <version> <rust target>
set -euo pipefail

version="$1"
target="$2"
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
  cp "$found" "$out/BombTracker-${version}-${name}"
}

# An installer people download from the README, also under a name without
# the version, so that releases/latest/download/<name> always works.
copy_stable() {
  copy "$1" "$2"
  cp "$out/BombTracker-${version}-$2" "$out/BombTracker-$2"
}

# An installer, and the signature the updater checks before installing it.
copy_signed() {
  copy "$1" "$2"
  copy "$1.sig" "$2.sig"
}

case "$target" in
  universal-apple-darwin)
    copy_stable "*/dmg/*.dmg" "macOS.dmg"
    # The updater replaces the app with this archive, not with the .dmg.
    copy_signed "*/macos/*.app.tar.gz" "macOS.app.tar.gz"
    ;;
  x86_64-pc-windows-msvc)
    copy_signed "*/nsis/*-setup.exe" "Windows-setup.exe"
    copy_stable "*/nsis/*-setup.exe" "Windows-setup.exe"
    ;;
  x86_64-unknown-linux-gnu)
    copy_signed "*/appimage/*.AppImage" "Linux.AppImage"
    copy_stable "*/appimage/*.AppImage" "Linux.AppImage"
    copy_stable "*/deb/*.deb" "Linux-Debian-Ubuntu.deb"
    ;;
  *)
    echo "unknown target: $target" >&2
    exit 1
    ;;
esac

ls "$out"

#!/usr/bin/env bash
# Gives the installers of one platform readable names, such as
# BombTracker-macOS.dmg, in the release-files folder (docs/06-architecture.md
# §9). The names carry no version: releases/latest/download/<name> then
# always gives the latest one, and the release page shows each file once.
#
# Usage: name-installers.sh <rust target>
set -euo pipefail

target="$1"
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
  cp "$found" "$out/BombTracker-${name}"
}

# An installer, and the signature the updater checks before installing it.
copy_signed() {
  copy "$1" "$2"
  copy "$1.sig" "$2.sig"
}

case "$target" in
  universal-apple-darwin)
    copy "*/dmg/*.dmg" "macOS.dmg"
    # The updater replaces the app with this archive, not with the .dmg.
    copy_signed "*/macos/*.app.tar.gz" "macOS.app.tar.gz"
    ;;
  x86_64-pc-windows-msvc)
    copy_signed "*/nsis/*-setup.exe" "Windows-setup.exe"
    ;;
  x86_64-unknown-linux-gnu)
    copy_signed "*/appimage/*.AppImage" "Linux.AppImage"
    copy "*/deb/*.deb" "Linux-Debian-Ubuntu.deb"
    ;;
  *)
    echo "unknown target: $target" >&2
    exit 1
    ;;
esac

ls "$out"

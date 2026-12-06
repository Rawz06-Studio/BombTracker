#!/usr/bin/env bash
# Refuses private information in commit messages and pull request texts
# (docs/03-rules.md §6.2): links to AI conversations or sessions, and email
# addresses other than the noreply ones of co-author lines.
# Usage: check-private.sh <first commit excluded> <last commit>
# The pull request title and body, if any, come in PR_TEXT.
set -euo pipefail

base="$1"
head="$2"

# A link to a conversation with an assistant, or a session trailer.
conversation='(claude\.ai/(code|chat|share)|chatgpt\.com/(c|share)/|gemini\.google\.com/(app|share)|Claude-Session:)'
# An email address, apart from noreply ones (GitHub, Anthropic...).
email='[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'

found=0
check() {
  local what="$1"
  local text="$2"
  if grep -Eiq "$conversation" <<<"$text"; then
    echo "::error::$what links to an AI conversation or session."
    found=1
  fi
  if grep -Eo "$email" <<<"$text" | grep -Eivq '^(noreply|[0-9]+\+[^@]+)@|@users\.noreply\.github\.com$'; then
    echo "::error::$what contains an email address."
    found=1
  fi
}

if [ "$base" = "0000000000000000000000000000000000000000" ] || ! git cat-file -e "$base^{commit}" 2>/dev/null; then
  range="$head"
  echo "No known start commit: checking $head only."
  range="$head^!"
else
  range="$base..$head"
fi

for commit in $(git rev-list "$range"); do
  check "Commit $(git rev-parse --short "$commit")" "$(git log -1 --format=%B "$commit")"
done
if [ -n "${PR_TEXT:-}" ]; then
  check "The pull request" "$PR_TEXT"
fi

exit "$found"

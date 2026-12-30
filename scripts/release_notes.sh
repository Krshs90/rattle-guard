#!/usr/bin/env sh
# Prints a version's section of CHANGELOG.md as GitHub release notes.
#
#   sh scripts/release_notes.sh v0.4.0
set -eu
TAG="${1:?usage: release_notes.sh vX.Y.Z}"
REPO="https://github.com/ProofGap/rattle-guard"
cd "$(dirname "$0")/.."

NOTES="$(awk -v head="## [${TAG#v}]" '
  index($0, "## [") == 1 { if (on) exit; on = index($0, head) == 1; next }
  on
' CHANGELOG.md)"
if [ -z "$NOTES" ]; then
  echo "CHANGELOG.md has no section for ${TAG}" >&2
  exit 1
fi
PREVIOUS="$(awk -v head="## [${TAG#v}]" '
  index($0, "## [") != 1 { next }
  on { split($0, part, /[][]/); print part[2]; exit }
  index($0, head) == 1 { on = 1 }
' CHANGELOG.md)"

printf '%s\n' "$NOTES" | sed '/./,$!d'
printf '\n### Install\n\n```sh\ncargo install rattle-guard\n```\n'
if [ -n "$PREVIOUS" ]; then
  printf '\n**Full changelog:** %s/compare/v%s...%s\n' "$REPO" "$PREVIOUS" "$TAG"
fi

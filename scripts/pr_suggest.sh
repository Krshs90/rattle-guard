#!/usr/bin/env bash
# Puts fixes on the lines of a pull request, each with a button that takes it over. The
# Action runs it. It never fails a build, and says nothing twice.
set -euo pipefail

warn() {
  echo "::warning title=rattle-guard::$1"
  exit 0
}

api="repos/$GITHUB_REPOSITORY/pulls/$PR_NUMBER"
known="$(mktemp)"
review="$(mktemp)"
trap 'rm -f "$known" "$review"' EXIT
gh api --paginate "$api/comments" --jq '.[] | select(.user.type == "Bot") | .body' > "$known" ||
  warn "Couldn't read the comments of this pull request."

args=(--contracts --format review --diff "${INPUT_DIFF_BASE:-origin/$PR_BASE}" --at "$PR_SHA" --known "$known")
if [ -n "${INPUT_CONFIG:-}" ]; then
  args+=(--config "$INPUT_CONFIG")
fi
"$BIN" fix "${args[@]}" -- "${INPUT_PATH:-.}" > "$review" ||
  warn "Couldn't work out fixes for this pull request. The checkout needs fetch-depth: 0."
if [ ! -s "$review" ]; then
  echo "rattle-guard: no fix to suggest"
  exit 0
fi
gh api --method POST "$api/reviews" --input "$review" > /dev/null ||
  warn "Couldn't suggest fixes. The job needs 'pull-requests: write', which a pull request from a fork doesn't get."

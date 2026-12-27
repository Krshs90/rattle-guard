#!/usr/bin/env bash
# Keeps one rattle-guard comment on a pull request up to date. The Action runs
# it. It never fails a build: the gate does that.
set -euo pipefail

warn() {
  echo "::warning title=rattle-guard::$1"
  exit 0
}

args=(--diff "${INPUT_DIFF_BASE:-origin/$PR_BASE}" --links "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/blob/$PR_SHA")
if [ -n "${INPUT_CONFIG:-}" ]; then
  args+=(--config "$INPUT_CONFIG")
fi
if [ -n "${INPUT_BASELINE:-}" ]; then
  args+=(--baseline "$INPUT_BASELINE")
fi
if [ "${INPUT_VERIFY:-}" = "true" ]; then
  args+=(--receipt "$INPUT_RECEIPT")
fi
body="$(mktemp)"
trap 'rm -f "$body"' EXIT
"$BIN" comment "${args[@]}" -- "${INPUT_PATH:-.}" > "$body" ||
  warn "Couldn't write the pull request comment. The checkout needs fetch-depth: 0."

api="repos/$GITHUB_REPOSITORY/issues"
# Only a comment by a bot, so that nobody else's is ever edited.
known="$(gh api --paginate "$api/$PR_NUMBER/comments" --jq \
  '.[] | select(.user.type == "Bot" and (.body | startswith("<!-- rattle-guard -->"))) | .id')" ||
  warn "Couldn't read the comments of this pull request."
known="${known%%$'\n'*}"

denied="Couldn't comment. The job needs 'pull-requests: write', which a pull request from a fork doesn't get."
if [ -n "$known" ]; then
  gh api --method PATCH "$api/comments/$known" -F "body=@$body" > /dev/null || warn "$denied"
elif grep -q '^<!-- rattle-guard: clear -->$' "$body"; then
  echo "rattle-guard: nothing to comment on"
else
  gh api --method POST "$api/$PR_NUMBER/comments" -F "body=@$body" > /dev/null || warn "$denied"
fi

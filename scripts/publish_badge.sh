#!/usr/bin/env bash
# Puts the score where a badge can read it: `badge.json`, alone on a branch of
# its own, `rattle-guard-badge`. The Action runs it on a push to the default
# branch. It never fails a build, and never touches another branch.
set -euo pipefail

warn() {
  echo "::warning title=rattle-guard::$1"
  exit 0
}

args=(--format json)
if [ -n "${INPUT_CONFIG:-}" ]; then
  args+=(--config "$INPUT_CONFIG")
fi
# A baseline hides known findings, and a badge that did so would say too much.
# Exit code 1 means that a gate in the settings file failed, which is no error.
scan() {
  "$BIN" scan "${args[@]}" -- "${INPUT_PATH:-.}" || [ "$?" -eq 1 ]
}
# What the settings leave out is part of what the score means.
badge="$(scan | jq -c '
  ([.notes[] | capture("^The settings leave out (?<n>[0-9]+) file").n | "\(.) files left out"] +
   [.notes[] | select(startswith("The settings turn off ")) | "rules turned off"]) as $less | {
  schemaVersion: 1,
  label: "rattle-guard",
  message: ((if .trust_score == null then "not scored" else "\(.trust_score)/100" + (if .grade == "N/A" then "" else " (\(.grade))" end) end) + (if .covered_pct == null then "" else ", \(.covered_pct)% covered" end) + ($less | map(", " + .) | join(""))),
  color: (if .grade == "N/A" and (.tcb_status | IN("NO_FINDINGS", "MINOR_FINDINGS")) then "blue" else {
    NO_FINDINGS: "brightgreen", MINOR_FINDINGS: "green", REVIEW_REQUIRED: "yellow", NOT_ENOUGH_DATA: "lightgrey"
  }[.tcb_status] // "red" end)
}')" || warn "Couldn't work out the score for the badge."

api="repos/$GITHUB_REPOSITORY/git"
branch="rattle-guard-badge"
denied="Couldn't save the badge. The job needs 'contents: write'."
known="$(gh api "repos/$GITHUB_REPOSITORY/contents/badge.json?ref=$branch" --jq '.content | @base64d' 2> /dev/null)" || known=""
if [ "$known" = "$badge" ]; then
  echo "rattle-guard: the badge is up to date"
  exit 0
fi
tree="$(jq -nc --arg text "$badge" '{tree: [{path: "badge.json", mode: "100644", type: "blob", content: $text}]}' |
  gh api --method POST "$api/trees" --input - --jq .sha)" || warn "$denied"
commit="$(jq -nc --arg tree "$tree" '{message: "Update the rattle-guard badge", tree: $tree, parents: []}' |
  gh api --method POST "$api/commits" --input - --jq .sha)" || warn "$denied"
gh api --method PATCH "$api/refs/heads/$branch" -f "sha=$commit" -F force=true > /dev/null 2>&1 ||
  gh api --method POST "$api/refs" -f "ref=refs/heads/$branch" -f "sha=$commit" > /dev/null || warn "$denied"
echo "rattle-guard: saved the badge, $badge"

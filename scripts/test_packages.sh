#!/bin/sh
# Installs the packages for this computer and runs what they have.
#
#   sh scripts/test_packages.sh FOLDER
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
folder="$(cd "$1" && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

try() {
  [ "$("$@" --version)" = "rattle-guard $version" ]
  "$@" scan "$root/examples/verified_bytes" --min-score 97 --strict > /dev/null
  # The exit code of a failed gate has to get through.
  code=0
  "$@" scan "$root/examples/ai_cheated_crate" --min-score 80 > /dev/null 2>&1 || code=$?
  [ "$code" -eq 1 ]
}

cd "$tmp"
npm init -y > /dev/null
npm install --silent --ignore-scripts "$folder/rattle-guard-$version.tgz"
try npx rattle-guard
echo "npm: ok"

python3 -m venv venv
venv/bin/pip install --quiet --no-index --find-links "$folder" rattle-guard
try venv/bin/rattle-guard
echo "Python: ok"

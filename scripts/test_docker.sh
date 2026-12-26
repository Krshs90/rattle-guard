#!/bin/sh
# Builds the image for this computer, and runs it on a repository of another user.
#
#   sh scripts/test_docker.sh FOLDER
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
docker build --quiet -t rattle-guard-test -f "$root/packages/docker/Dockerfile" "$1"
run() { docker run --rm --network none -v "$root:/work:ro" rattle-guard-test "$@"; }
run scan examples/verified_bytes --min-score 97 --strict > /dev/null
code=0
run scan examples/ai_cheated_crate --min-score 80 > /dev/null 2>&1 || code=$?
[ "$code" -eq 1 ]
run scan . --diff HEAD > /dev/null
echo "Docker: ok"

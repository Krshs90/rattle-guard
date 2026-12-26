#!/bin/sh
# Lays out one program as if a release had it for each target, for tests.
#
#   sh scripts/fake_release.sh PROGRAM FOLDER
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
mkdir -p "$2/dist"
cp "$1" "$2/dist/rattle-guard"
cp "$1" "$2/dist/rattle-guard.exe"
cd "$2"
for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu aarch64-apple-darwin x86_64-apple-darwin; do
  tar -czf "rattle-guard-v$version-$target.tar.gz" -C dist ./rattle-guard
done
(cd dist && python3 -m zipfile -c "../rattle-guard-v$version-x86_64-pc-windows-msvc.zip" rattle-guard.exe)
rm -r dist
for file in rattle-guard-v*; do sha256sum "$file" > "$file.sha256"; done

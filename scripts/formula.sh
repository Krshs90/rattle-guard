#!/bin/sh
# Prints the Homebrew formula of a release.
#
#   sh scripts/formula.sh v0.6.0 [FOLDER]
#
# FOLDER has the release's `.sha256` files. Without it, they are downloaded.
set -eu

tag="$1"
base="https://github.com/ProofGap/rattle-guard/releases/download/$tag"

sum() {
  file="rattle-guard-$tag-$1.tar.gz.sha256"
  if [ -n "${folder:-}" ]; then text="$(cat "$folder/$file")"; else text="$(curl -fsSL "$base/$file")"; fi
  hash="$(printf '%s' "$text" | cut -c1-64)"
  # Nothing but a hash goes into the formula.
  case "$hash" in *[!0-9a-f]*) echo "error: $file has no SHA-256" >&2; exit 1 ;; esac
  [ "${#hash}" -eq 64 ] || { echo "error: $file has no SHA-256" >&2; exit 1; }
  printf '%s' "$hash"
}
folder="${2:-}"
arm="$(sum aarch64-apple-darwin)"
intel="$(sum x86_64-apple-darwin)"
linux="$(sum x86_64-unknown-linux-gnu)"
linux_arm="$(sum aarch64-unknown-linux-gnu)"

cat <<END
# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://proofgap.github.io/rattle-guard/"
  version "${tag#v}"
  license "MIT"

  on_macos do
    on_arm do
      url "$base/rattle-guard-$tag-aarch64-apple-darwin.tar.gz"
      sha256 "$arm"
    end
    on_intel do
      url "$base/rattle-guard-$tag-x86_64-apple-darwin.tar.gz"
      sha256 "$intel"
    end
  end

  on_linux do
    on_arm do
      url "$base/rattle-guard-$tag-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "$linux_arm"
    end
    on_intel do
      url "$base/rattle-guard-$tag-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "$linux"
    end
  end

  def install
    bin.install "rattle-guard"
  end

  test do
    (testpath/"lib.rt").write <<~RATTLE
      pub fn f() -> u8 ensures { true } { 0 }
    RATTLE
    assert_match "RG001", shell_output("#{bin}/rattle-guard scan lib.rt --strict", 1)
  end
end
END

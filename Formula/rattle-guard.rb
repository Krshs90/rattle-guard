# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.9.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.9.0/rattle-guard-v0.9.0-aarch64-apple-darwin.tar.gz"
      sha256 "2f099a06fe14f2334d2e78481c5e9ccbf55db8f8151f62de3cc103bb0b52cf61"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.9.0/rattle-guard-v0.9.0-x86_64-apple-darwin.tar.gz"
      sha256 "53915b2d2f6fb1d22a86c943edafb48c65b1205fb94c505fa0b80083ebaa3405"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.9.0/rattle-guard-v0.9.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "7d7971a193f9b91e10d15753328122dc2424106765e359bc109e51ffa318daf1"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.9.0/rattle-guard-v0.9.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "25f96c0e0ec6caa5e205b386a56a3b386316b7fade6c051b48703a2ad35cc3fc"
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

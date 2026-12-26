# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.12.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.12.0/rattle-guard-v0.12.0-aarch64-apple-darwin.tar.gz"
      sha256 "9c790d97cffbdf0679ebc691b02915c8087247c9fc0edee582434874cffb63c0"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.12.0/rattle-guard-v0.12.0-x86_64-apple-darwin.tar.gz"
      sha256 "c4123a90a19eb8b6fb2d0b35ca0d191d4ebc5e7839501c979502f3c126199fd6"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.12.0/rattle-guard-v0.12.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "d46d5ea52e7d2ba30296ecd814b8192cdb5188403bd6b40bff1e4784bb29d344"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.12.0/rattle-guard-v0.12.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "d221439c69289245945293708c934df57186da34d3a284eed6c2e40b08fa5335"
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

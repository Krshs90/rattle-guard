# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.6.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.6.0/rattle-guard-v0.6.0-aarch64-apple-darwin.tar.gz"
      sha256 "9fc640fecbcf770d02d3ecea9ea81ff749e97904d850048db88c4ebb0204ade8"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.6.0/rattle-guard-v0.6.0-x86_64-apple-darwin.tar.gz"
      sha256 "7b27610731a562a2266b20aafd73d7bbfb4733d4cb9e723a41612b1ce6b6059d"
    end
  end

  on_linux do
    depends_on arch: :x86_64
    url "https://github.com/Krshs90/rattle-guard/releases/download/v0.6.0/rattle-guard-v0.6.0-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "8b1241cb4cc279786e69f4d038d3354c20f4d1be62e482cc32a2c4aff7efadc5"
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

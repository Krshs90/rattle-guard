# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.5.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.5.0/rattle-guard-v0.5.0-aarch64-apple-darwin.tar.gz"
      sha256 "497a58fc36c7ab8180bdb35d667352fc092ab644c40360f7a39b712339655aa4"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.5.0/rattle-guard-v0.5.0-x86_64-apple-darwin.tar.gz"
      sha256 "68cdce7fd6de6e7dcf4980769e8c2512dc2fbe48e3e9805edbe0ad13e65b185c"
    end
  end

  on_linux do
    depends_on arch: :x86_64
    url "https://github.com/Krshs90/rattle-guard/releases/download/v0.5.0/rattle-guard-v0.5.0-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "ae9ed12a449c6ccebe8bcd4706be3fa9416469fc5b7912a92331f9a263ce3088"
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

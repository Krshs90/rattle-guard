# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.8.3"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.3/rattle-guard-v0.8.3-aarch64-apple-darwin.tar.gz"
      sha256 "698144be2172106269b22e9fee3282d523140a52a6906b2d27d3f81e82590501"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.3/rattle-guard-v0.8.3-x86_64-apple-darwin.tar.gz"
      sha256 "34acd7a82fe50ba90c1505bd3e64ee872da53b82fcf04af5b27b38ca99056472"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.3/rattle-guard-v0.8.3-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "28e590f556779847a86cc274869be96f18f1cc0eeb2c8c9c2a4eeb8adfda60fa"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.3/rattle-guard-v0.8.3-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "2fde5b39199cac6ba7c9a5a8b98bbc08c1ef62267ce51f128aafb31a3f48527d"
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

# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.7.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.7.0/rattle-guard-v0.7.0-aarch64-apple-darwin.tar.gz"
      sha256 "748d1572505aa9f3922287aee8a7172071ac93168c57e6a5df84d8e4084fd2d3"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.7.0/rattle-guard-v0.7.0-x86_64-apple-darwin.tar.gz"
      sha256 "6154467fbae5e212cde0a3b0f00260a56a352114e1a1eaf430540f19a583e6ac"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.7.0/rattle-guard-v0.7.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "4626a6a1a4a76fc9b6b54286fbae219b5f7979065616b06aa447f541743c5e23"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.7.0/rattle-guard-v0.7.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "ae11fbe99abfe962b29dd7ab7f73c09b4c7773129b3e1221d0fa323230567a37"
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

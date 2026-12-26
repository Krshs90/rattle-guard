# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.10.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.10.0/rattle-guard-v0.10.0-aarch64-apple-darwin.tar.gz"
      sha256 "c0422763c05bc83d0f8706a329fdcd1ba0ebca55b65430ef1537f470169cd601"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.10.0/rattle-guard-v0.10.0-x86_64-apple-darwin.tar.gz"
      sha256 "b1fb1fe6da99fa8fa1239269f9d5818d3eb62c99725234656a785ace7e46fe14"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.10.0/rattle-guard-v0.10.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "d0e3e38a47a6901ca29dd6b776ba3aa4b0d045689a4330a0d2373233786c9d67"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.10.0/rattle-guard-v0.10.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "6105083b7fb4469fc37c56fd97f52b7926256e6991ecaed88c6daf3ba0ef0bcb"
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

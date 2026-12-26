# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.11.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.11.0/rattle-guard-v0.11.0-aarch64-apple-darwin.tar.gz"
      sha256 "9f025e83366a489611ce2cad297d2975b3a8e773a854b88bd08d7705148f727e"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.11.0/rattle-guard-v0.11.0-x86_64-apple-darwin.tar.gz"
      sha256 "17bc662844717399102f9cb2f300b95c788276aa52e7c7340fce5d78893f63ce"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.11.0/rattle-guard-v0.11.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "60ee9a1487bce283a00120a688a1b7677fcf8fa730e9e87263f99398d1e24d7a"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.11.0/rattle-guard-v0.11.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "43c939a7f6104b30c284289baccd571ea92ed557281340f6c4de227aa6dc007c"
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

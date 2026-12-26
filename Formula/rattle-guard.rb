# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.8.2"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.2/rattle-guard-v0.8.2-aarch64-apple-darwin.tar.gz"
      sha256 "0c30effa314875de7ed33ba263b71d0bc6f9f0ce9c3d733964660b7f7f41bc37"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.2/rattle-guard-v0.8.2-x86_64-apple-darwin.tar.gz"
      sha256 "d79ddca033436eba29b2ace2b91877c37e9cdde39ad1d162e5df09ab897d1517"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.2/rattle-guard-v0.8.2-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "1679d9b6c5d6dcf57b76402b2c7f4c83b247682c3a69976b1e2c1268a4c00fe7"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.2/rattle-guard-v0.8.2-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "4737a542be3b8d48bf726887e390d3d9a96f22046c33bc4dd15dd4f6c040e722"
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

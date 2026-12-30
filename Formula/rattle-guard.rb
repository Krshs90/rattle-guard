# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://proofgap.github.io/rattle-guard/"
  version "0.13.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/ProofGap/rattle-guard/releases/download/v0.13.0/rattle-guard-v0.13.0-aarch64-apple-darwin.tar.gz"
      sha256 "1dcf57202c7157492227085e5539be92e085b5f3910c7ab64603b1fc099456f1"
    end
    on_intel do
      url "https://github.com/ProofGap/rattle-guard/releases/download/v0.13.0/rattle-guard-v0.13.0-x86_64-apple-darwin.tar.gz"
      sha256 "c112a6db8bc68eafe6821def8059b1c1f779a74584931c4e0df46cde9850679e"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/ProofGap/rattle-guard/releases/download/v0.13.0/rattle-guard-v0.13.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "517896f23c76bac377d251938834882279f1dd16a525366e9361afc9b32fe255"
    end
    on_intel do
      url "https://github.com/ProofGap/rattle-guard/releases/download/v0.13.0/rattle-guard-v0.13.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "b95418650858e2910697eb58511e67021625400e411c3874b69bce572092299d"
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

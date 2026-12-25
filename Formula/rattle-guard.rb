# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.6.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.6.1/rattle-guard-v0.6.1-aarch64-apple-darwin.tar.gz"
      sha256 "fee8e35eb781b4cb1bc4a2cc42ca532588e0037f4f87f321b03830dce40654a7"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.6.1/rattle-guard-v0.6.1-x86_64-apple-darwin.tar.gz"
      sha256 "f0761efcc939ff882419655fe5cc243ee42731a380728f180dc935eadd6e36b9"
    end
  end

  on_linux do
    depends_on arch: :x86_64
    url "https://github.com/Krshs90/rattle-guard/releases/download/v0.6.1/rattle-guard-v0.6.1-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "9ac62548e117486d6a63b2ad2d513e872ef26e34513614d68641c08799fb1b08"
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

# Written by scripts/formula.sh when a release is made.
class RattleGuard < Formula
  desc "Finds Rattle contracts that say less than they seem to"
  homepage "https://krshs90.github.io/rattle-guard/"
  version "0.8.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.0/rattle-guard-v0.8.0-aarch64-apple-darwin.tar.gz"
      sha256 "c8ea98f0e6bfa23ff0fdf2e1def1acce9da602c54b585c249ab1414950799f6b"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.0/rattle-guard-v0.8.0-x86_64-apple-darwin.tar.gz"
      sha256 "7d85131a5482dca65f8f852e863125e42c79acee67787f30dea797e607d2a4d0"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.0/rattle-guard-v0.8.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "d347a4b150b0fb02624e15821e0364f73970259f8572b955c9b8ee43eb310b73"
    end
    on_intel do
      url "https://github.com/Krshs90/rattle-guard/releases/download/v0.8.0/rattle-guard-v0.8.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "6f0ecfd03e81eff16f418c081fe6b68dba6241c44d77eb24c0a4cbfdf5f81aaf"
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

class Ward < Formula
  desc "Quality gates for code written by coding agents"
  homepage "https://github.com/RicardoRB/ward-ai"
  version "1.2.3"
  license "Apache-2.0"

  on_macos do
    on_arm do
      url "https://github.com/RicardoRB/ward-ai/releases/download/v1.2.3/ward-macos-aarch64.tar.gz"
      sha256 "1111111111111111111111111111111111111111111111111111111111111111"
    end
    on_intel do
      url "https://github.com/RicardoRB/ward-ai/releases/download/v1.2.3/ward-macos-x86_64.tar.gz"
      sha256 "2222222222222222222222222222222222222222222222222222222222222222"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/RicardoRB/ward-ai/releases/download/v1.2.3/ward-linux-aarch64.tar.gz"
      sha256 "3333333333333333333333333333333333333333333333333333333333333333"
    end
    on_intel do
      url "https://github.com/RicardoRB/ward-ai/releases/download/v1.2.3/ward-linux-x86_64.tar.gz"
      sha256 "4444444444444444444444444444444444444444444444444444444444444444"
    end
  end

  def install
    bin.install "ward"
    prefix.install "LICENSE", "NOTICE", "THIRD-PARTY-LICENSES"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ward --version")
  end
end

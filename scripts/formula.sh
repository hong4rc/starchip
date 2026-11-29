#!/bin/sh
# Prints the Homebrew formula for a release from dist/SHA256SUMS.txt.
# usage: scripts/formula.sh <version> [base-url]
#   base-url defaults to the GitHub release; pass file://$PWD/dist to install a local build.
set -eu
cd "$(dirname "$0")/.."
VERSION=${1:?version}
BASE=${2:-https://github.com/hong4rc/starchip/releases/download/v$VERSION}
SUMS=dist/SHA256SUMS.txt
sum() { awk -v f="starchip-$1.tar.gz" '$2 == f { print $1 }' "$SUMS"; }
for t in macos-apple-silicon macos-intel linux-arm64 linux-amd64; do
  [ -n "$(sum "$t")" ] || { echo "no checksum for $t in $SUMS" >&2; exit 1; }
done
# Homebrew reads the version from release URLs; a local file:// URL has none, so it is spelled out.
VERSION_LINE=""
case "$BASE" in *"$VERSION"*) ;; *) VERSION_LINE="
  version \"$VERSION\"" ;; esac
cat <<RUBY
# Prebuilt binaries rather than build-from-source: starchip publishes an archive for every target
# this formula supports, and a from-source build would pull the whole Rust toolchain onto a
# machine that only wants a prompt.
class Starchip < Formula
  desc "Fast, async, easy-to-theme prompt for zsh"
  homepage "https://github.com/hong4rc/starchip"$VERSION_LINE
  license "MIT"

  on_macos do
    on_arm do
      url "$BASE/starchip-macos-apple-silicon.tar.gz"
      sha256 "$(sum macos-apple-silicon)"
    end
    on_intel do
      url "$BASE/starchip-macos-intel.tar.gz"
      sha256 "$(sum macos-intel)"
    end
  end

  on_linux do
    on_arm do
      url "$BASE/starchip-linux-arm64.tar.gz"
      sha256 "$(sum linux-arm64)"
    end
    on_intel do
      url "$BASE/starchip-linux-amd64.tar.gz"
      sha256 "$(sum linux-amd64)"
    end
  end

  def install
    bin.install "starchip"
  end

  def caveats
    <<~EOS
      Add this line at the end of ~/.zshrc:
        eval "\$(starchip init zsh)"
      For the instant prompt, add this line at the top of ~/.zshrc:
        [[ -r \${XDG_CACHE_HOME:-\$HOME/.cache}/starchip/instant.zsh ]] && source \${XDG_CACHE_HOME:-\$HOME/.cache}/starchip/instant.zsh
      Pick a theme: starchip themes
    EOS
  end

  test do
    assert_match "starchip #{version}", shell_output("#{bin}/starchip --version")
    assert_match "__starchip_precmd", shell_output("#{bin}/starchip init zsh")
    system bin/"starchip", "prompt", "--full"
  end
end
RUBY

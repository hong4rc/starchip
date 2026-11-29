#!/bin/sh
# Checks, builds and (only with --publish) publishes a release from this machine.
# usage: scripts/release-local.sh <version> [--publish]
#   check      clean tree on main, Cargo.toml has <version>, tag v<version> absent here and on
#              the remote, then tests, lint, format and the zsh end-to-end test
#   build      dist/starchip-{macos-apple-silicon,macos-intel,linux-arm64,linux-amd64}.tar.gz,
#              each binary checked to print `starchip <version>` (Linux ones inside Docker)
#   checksums  dist/SHA256SUMS.txt, and dist/starchip.rb (the Homebrew formula)
#   --publish  push main and the tag, create the GitHub release as the hong4rc account
# Without --publish nothing leaves this machine.
set -eu
cd "$(dirname "$0")/.."
VERSION=""; PUBLISH=0
for arg in "$@"; do
  case "$arg" in
    --publish) PUBLISH=1 ;;
    -*) echo "unknown option $arg" >&2; exit 2 ;;
    *) VERSION="${arg#v}" ;;
  esac
done
[ -n "$VERSION" ] || { sed -n '2,10p' "$0" >&2; exit 2; }
TAG="v$VERSION"
fail() { echo "release: $*" >&2; exit 1; }
TARGETS="macos-apple-silicon macos-intel linux-arm64 linux-amd64"

echo "== check"
[ -z "$(git status --porcelain)" ] || fail "the working tree is not clean"
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || fail "not on main"
CARGO_VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ "$CARGO_VERSION" = "$VERSION" ] || fail "Cargo.toml says $CARGO_VERSION, not $VERSION"
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null && fail "tag $TAG already exists here"
if git remote get-url origin >/dev/null 2>&1; then
  [ -z "$(git ls-remote --tags origin "refs/tags/$TAG")" ] || fail "tag $TAG already exists on the remote"
fi
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
cargo build --release --locked
scripts/test-zsh.sh target/release/starchip

echo "== build"
docker info >/dev/null 2>&1 || fail "Docker is not running: the Linux archives are built in containers"
rm -rf dist
for t in $TARGETS; do scripts/package.sh "$t"; done
for t in $TARGETS; do
  tar -tvzf "dist/starchip-$t.tar.gz" | grep -Eq "^-rwx.* starchip-$t/starchip\$" || fail "$t lost the executable bit"
done
tmp=$(mktemp -d)
for t in $TARGETS; do tar -C "$tmp" -xzf "dist/starchip-$t.tar.gz"; done
want="starchip $VERSION"
[ "$("$tmp/starchip-macos-apple-silicon/starchip" --version)" = "$want" ] || fail "macOS arm binary"
[ "$(arch -x86_64 "$tmp/starchip-macos-intel/starchip" --version)" = "$want" ] || fail "macOS Intel binary"
for p in arm64 amd64; do
  got=$(docker run --rm --platform "linux/$p" -v "$tmp":/x:ro alpine:latest "/x/starchip-linux-$p/starchip" --version)
  [ "$got" = "$want" ] || fail "linux-$p binary prints '$got'"
  got=$(docker run --rm --platform "linux/$p" -v "$tmp":/x:ro debian:stable-slim "/x/starchip-linux-$p/starchip" --version)
  [ "$got" = "$want" ] || fail "linux-$p binary on Debian prints '$got'"
done
rm -rf "$tmp"

echo "== checksums"
(cd dist && shasum -a 256 starchip-*.tar.gz > SHA256SUMS.txt && cat SHA256SUMS.txt)
scripts/formula.sh "$VERSION" > dist/starchip.rb

if [ "$PUBLISH" = 1 ]; then
  echo "== publish"
  GH_TOKEN="$(gh auth token --user hong4rc)"
  export GH_TOKEN
  git tag "$TAG"
  git push origin main "$TAG"
  gh release create "$TAG" dist/starchip-*.tar.gz dist/SHA256SUMS.txt --repo hong4rc/starchip \
    --title "$TAG" --generate-notes
  echo "Formula: dist/starchip.rb -> Formula/starchip.rb in hong4rc/homebrew-tap"
else
  echo "== not published (pass --publish to push main and $TAG and create the release)"
  echo "Try it locally: scripts/formula.sh $VERSION file://\$PWD/dist"
fi

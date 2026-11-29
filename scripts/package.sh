#!/bin/sh
# Builds one release archive: dist/starchip-<target>.tar.gz holding starchip-<target>/starchip.
# usage: scripts/package.sh <target>
#   macos-apple-silicon, macos-intel   built here with cargo
#   linux-arm64, linux-amd64           built in Docker (Alpine, static musl binary)
set -eu
cd "$(dirname "$0")/.."
TARGET=${1:?target}
IMAGE=rust:1-alpine
case "$TARGET" in
  macos-apple-silicon) TRIPLE=aarch64-apple-darwin ;;
  macos-intel) TRIPLE=x86_64-apple-darwin ;;
  linux-arm64) PLATFORM=linux/arm64 ;;
  linux-amd64) PLATFORM=linux/amd64 ;;
  *) echo "unknown target $TARGET" >&2; exit 2 ;;
esac
mkdir -p dist
OUT="dist/starchip-$TARGET"
rm -rf "$OUT" "$OUT.tar.gz"
mkdir -p "$OUT"
if [ -n "${TRIPLE:-}" ]; then
  cargo build --release --locked --target "$TRIPLE"
  cp "target/$TRIPLE/release/starchip" "$OUT/starchip"
else
  docker run --rm --platform "$PLATFORM" \
    -v "$PWD":/src:ro -v "$PWD/$OUT":/out \
    -v "starchip-cargo-$TARGET":/usr/local/cargo/registry \
    -e CARGO_TARGET_DIR=/tmp/target -w /src "$IMAGE" \
    sh -c 'apk add --no-cache musl-dev >/dev/null && cargo build --release --locked && cp /tmp/target/release/starchip /out/starchip'
fi
cp LICENSE README.md "$OUT/"
chmod 755 "$OUT/starchip"
tar -C dist -czf "$OUT.tar.gz" "starchip-$TARGET"
rm -rf "$OUT"
echo "$OUT.tar.gz"

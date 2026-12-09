#!/usr/bin/env bash
# Build dist/keywhere_<version>-1_<amd64|arm64>.deb and
# dist/keywhere-<version>-1.<x86_64|aarch64>.rpm for the build machine's
# architecture from target/release/keywhere (run build-appimage.sh first, or cargo build
# --release). nfpm is pinned by version and SHA-256.
#
# deb/rpm installs belong to the system package manager: the in-app updater
# only tells their users about new versions, it never replaces the files.
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT=$PWD

# KEYWHERE_ARCH is the Debian name; nfpm maps it to the RPM one.
case $(uname -m) in
  x86_64)
    export KEYWHERE_ARCH=amd64 NFPM_PLATFORM=x86_64
    NFPM_SHA=2afaa5ffb5e3493402e31e7c67a5a1fb42133e3f66fc315ca0051934125561c7 ;;
  aarch64)
    export KEYWHERE_ARCH=arm64 NFPM_PLATFORM=arm64
    NFPM_SHA=d4eee71839e92c68cbd3b101640bad32d2856fc551acae0635be9118e48c9d9c ;;
  *) echo "error: no nfpm pinned for $(uname -m)" >&2; exit 1 ;;
esac
NFPM_URL=https://github.com/goreleaser/nfpm/releases/download/v2.49.0/nfpm_2.49.0_Linux_$NFPM_PLATFORM.tar.gz

TOOLS=$ROOT/target/package-tools
mkdir -p "$TOOLS" "$ROOT/dist"
# Keep the pinned archive and re-verify it on every run; extract fresh.
ARCHIVE=$TOOLS/$(basename "$NFPM_URL")
if [ ! -f "$ARCHIVE" ] || ! echo "$NFPM_SHA  $ARCHIVE" | sha256sum -c --status; then
  curl -fsSL --retry 3 -o "$ARCHIVE.part" "$NFPM_URL"
  echo "$NFPM_SHA  $ARCHIVE.part" | sha256sum -c --quiet
  mv "$ARCHIVE.part" "$ARCHIVE"
fi
rm -f "$TOOLS/nfpm"
tar -xzf "$ARCHIVE" -C "$TOOLS" nfpm

[ -x target/release/keywhere ] || cargo build --release --locked -p keywhere
export KEYWHERE_VERSION=$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="keywhere"))')
target/release/keywhere --version | grep -q "^Keywhere $KEYWHERE_VERSION " || {
  echo "error: target/release/keywhere is not version $KEYWHERE_VERSION" >&2; exit 1; }

export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}
for fmt in deb rpm; do
  "$TOOLS/nfpm" package --config packaging/linux/nfpm.yaml --packager "$fmt" --target dist/
done
ls -1 dist/*.deb dist/*.rpm

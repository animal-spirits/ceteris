#!/usr/bin/env bash
# Stage the release app for the host platform into dist/<os>-<arch>/ with SHA256SUMS (RFC 0404).
# Linux: a flat directory (app, CLI, config/, pack/, notices). macOS: Ceteris.app, with the app and
# the CLI in Contents/MacOS and config/, pack/ and the notices in Contents/Resources.
# Usage: [PREBUILT_PACK=DIR] scripts/package_app.sh [extra cargo args]
#   PREBUILT_PACK  the prebuilt redistributable pack (RFC 0333), checked against the release
#                  profile and staged as pack/, which the app opens on first run
set -euo pipefail
cd "$(dirname "$0")/.."

os=$(uname -s | tr '[:upper:]' '[:lower:]')
arch=$(uname -m)
case "$arch" in arm64) arch=aarch64 ;; esac
case "$os-$arch" in
  linux-x86_64 | linux-aarch64 | darwin-aarch64) ;;
  *) echo "unsupported platform: $os-$arch" >&2; exit 1 ;;
esac

out="dist/$os-$arch"
rm -rf "$out"
mkdir -p "$out"

if [ "$os" = darwin ]; then
  bin="$out/Ceteris.app/Contents/MacOS"
  res="$out/Ceteris.app/Contents/Resources"
else
  bin="$out" res="$out"
fi
mkdir -p "$bin" "$res"

cargo build --release --locked --manifest-path app/Cargo.toml "$@"
cargo build --release --locked --bin ceteris
cp app/target/release/ceteris-app "$bin/"
cp target/release/ceteris "$bin/"
cp LICENSE NOTICE "$res/"
# The pack configuration, read-only; the app copies it into the per-user data folder, where the
# cache and any fuller pack it builds live.
cp -R crates/ceteris-pack/config "$res/config"
# Generated notices (ADR 0217): every linked crate's licence, the fonts built into the app, and
# the data sources a pack can be built from.
cargo run --release --locked -p ceteris-notices -- \
  --manifest-path Cargo.toml --manifest-path app/Cargo.toml \
  --include "IBM Plex fonts, SIL Open Font License 1.1=app/ui/fonts/LICENSE-IBMPlex.txt" \
  --include "Source Serif 4 font, SIL Open Font License 1.1=app/ui/fonts/LICENSE-SourceSerif4.md" \
  --out "$res/THIRD-PARTY-NOTICES.txt"
# Not the staged binary: its first run, with its output written into the bundle, fails with EIO
# on macOS. The target binary has run already.
target/release/ceteris pack credits > "$res/DATA-CREDITS.txt"

if [ -n "${PREBUILT_PACK:-}" ]; then
  target/release/ceteris pack check-sources --profile release --pack "$PREBUILT_PACK"
  cp -R "$PREBUILT_PACK" "$res/pack"
fi

if [ "$os" = darwin ]; then
  version=$(sed -n 's/^version = "\(.*\)"$/\1/p' app/Cargo.toml | head -n 1)
  sed "s/@VERSION@/$version/g" release/macos/Info.plist > "$out/Ceteris.app/Contents/Info.plist"
  icons=app/assets/identity/icons
  iconset=$(mktemp -d)/ceteris.iconset
  mkdir -p "$iconset"
  cp "$icons/favicon-day-16.png" "$iconset/icon_16x16.png"
  cp "$icons/favicon-day-32.png" "$iconset/icon_16x16@2x.png"
  cp "$icons/favicon-day-32.png" "$iconset/icon_32x32.png"
  cp "$icons/icon-carved-day-64.png" "$iconset/icon_32x32@2x.png"
  for n in 128 256 512; do
    cp "$icons/icon-carved-day-$n.png" "$iconset/icon_${n}x${n}.png"
    cp "$icons/icon-carved-day-$((n * 2)).png" "$iconset/icon_${n}x${n}@2x.png"
  done
  iconutil -c icns -o "$res/ceteris.icns" "$iconset"
fi

if [ "$os" = linux ]; then
  icons=app/assets/identity/icons
  for n in 16 32; do
    install -Dm644 "$icons/favicon-day-$n.png" "$out/share/icons/hicolor/${n}x${n}/apps/ceteris.png"
  done
  for n in 64 128 256 512; do
    install -Dm644 "$icons/icon-carved-day-$n.png" "$out/share/icons/hicolor/${n}x${n}/apps/ceteris.png"
  done
  install -Dm644 release/linux/ceteris.desktop "$out/share/applications/ceteris.desktop"
fi

(cd "$out" && if command -v sha256sum >/dev/null; then find . -type f ! -name SHA256SUMS -exec sha256sum {} +; else find . -type f ! -name SHA256SUMS -exec shasum -a 256 {} +; fi | sort -k2 > SHA256SUMS)
echo "$out"

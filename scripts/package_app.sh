#!/usr/bin/env bash
# Stage the release app for the host platform into dist/<os>-<arch>/ with SHA256SUMS.
# Usage: [PREBUILT_PACK=DIR] scripts/package_app.sh [extra cargo args]
#   PREBUILT_PACK  the prebuilt redistributable pack (RFC 0333), checked against the release
#                  profile and staged as pack/ beside the app, which opens it on first run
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

cargo build --release --locked --manifest-path app/Cargo.toml "$@"
cargo build --release --locked --bin ceteris
cp app/target/release/ceteris-app "$out/"
cp target/release/ceteris "$out/"
cp LICENSE NOTICE "$out/"
# Generated notices (ADR 0217): every linked crate's licence, the fonts built into the app, and
# the data sources a pack can be built from.
cargo run --release --locked -p ceteris-notices -- \
  --manifest-path Cargo.toml --manifest-path app/Cargo.toml \
  --include "IBM Plex fonts, SIL Open Font License 1.1=app/ui/fonts/LICENSE-IBMPlex.txt" \
  --include "Source Serif 4 font, SIL Open Font License 1.1=app/ui/fonts/LICENSE-SourceSerif4.md" \
  --out "$out/THIRD-PARTY-NOTICES.txt"
"$out/ceteris" pack credits > "$out/DATA-CREDITS.txt"

if [ -n "${PREBUILT_PACK:-}" ]; then
  target/release/ceteris pack check-sources --profile release --pack "$PREBUILT_PACK"
  cp -R "$PREBUILT_PACK" "$out/pack"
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

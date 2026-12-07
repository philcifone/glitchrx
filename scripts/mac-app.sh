#!/usr/bin/env bash
# Build glitchrx.app and a zip of it on a Mac (Apple Silicon).
# docs/macos.md has the one-time setup this needs. After photoRx's
# scripts/mac-app.sh, without its sidecar: glitchRx's server runs inside
# the app, so the app is one binary.
#
#   scripts/mac-app.sh           (or: just mac-app)
#
# Results, under target/release/bundle/macos/:
#   glitchrx.app
#   glitchrx_X.Y.Z_aarch64.zip   the app zipped, to send to someone
#
# No .dmg: making one has Finder lay out its window by AppleScript, which
# times out when Terminal may not control Finder or over SSH (-1712, as
# photoRx found). A zip is as easy to install: double-click it, drag the
# app to Applications.
set -euo pipefail
cd "$(dirname "$0")/.."

[[ "$(uname -s)" == Darwin ]] || { echo "mac-app builds on macOS only" >&2; exit 1; }

# 1. The web GUI, which the server inside the app embeds. libjpeg-turbo is
#    built from source and linked in on a Mac (crates/glitchrx-core's
#    Cargo.toml); libwebp always is.
(cd web && npm ci && npm run build)

# 2. The app. Bundling is turned on for this build only, for the app
#    bundle alone (the Linux builds are packaged by the PKGBUILD and
#    install-desktop.sh).
(cd crates/glitchrx-desktop && cargo tauri build --bundles app \
  --config '{"bundle":{"active":true}}')

APP=target/release/bundle/macos/glitchrx.app

# 3. Nothing outside macOS itself may be linked: a library from Homebrew
#    would be missing on another Mac. otool lists what each binary loads.
for bin in "$APP"/Contents/MacOS/*; do
  if otool -L "$bin" | tail -n +2 | grep -v -e '^[[:space:]]*/usr/lib/' -e '^[[:space:]]*/System/'; then
    echo "$bin loads a library from outside macOS (above): it would not run on another Mac" >&2
    exit 1
  fi
done

# 4. A zip to send. ditto keeps what a Mac app needs (its signature,
#    extended attributes), which plain zip can lose.
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ZIP="target/release/bundle/macos/glitchrx_${VERSION}_aarch64.zip"
rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"

cat <<MSG

Built:
  $APP
  $ZIP   (to send to someone)

To install it on this Mac, replacing an older copy:
  rm -rf /Applications/glitchrx.app
  cp -R $APP /Applications/
MSG

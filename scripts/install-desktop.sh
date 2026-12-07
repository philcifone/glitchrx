#!/usr/bin/env bash
# Build the desktop app and install it for the current user, so it shows up
# in the application launcher with its icon. Nothing goes outside ~/.local,
# and no root is needed.
#
#   scripts/install-desktop.sh            build and install
#   scripts/install-desktop.sh --remove   uninstall
#
# Installs:
#   ~/.local/bin/glitchrx-desktop
#   ~/.local/bin/glitchrx            (the server Keep running's service runs)
#   ~/.local/share/applications/glitchrx-desktop.desktop
#   ~/.local/share/icons/hicolor/{32x32,128x128,256x256,512x512}/apps/app.glitchrx.png
#   ~/.local/share/mime/packages/app.glitchrx.xml   (what a .glrx is)
#
# Before 0.4.0 the app id was org.glitcharaxia.glitchrx; installing or
# removing also clears files left under that name.
#
# With the file type registered, a double click on a .glrx project opens it
# in the app.
#
# The launcher entry is named after the binary, which is the window's app
# id on Wayland (and its class on X11), so the desktop can match a running
# window to its icon.
set -euo pipefail
cd "$(dirname "$0")/.."

ID=app.glitchrx
OLD_ID=org.glitcharaxia.glitchrx
ENTRY=glitchrx-desktop.desktop
BIN="$HOME/.local/bin/glitchrx-desktop"
CLI="$HOME/.local/bin/glitchrx"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor"
MIME="$HOME/.local/share/mime"
SIZES=(32x32 128x128 256x256 512x512)
SOURCES=(32x32.png 128x128.png 128x128@2x.png icon.png)

refresh() {
  # Optional caches; harmless when the tools are missing.
  update-desktop-database "$APPS" 2>/dev/null || true
  gtk-update-icon-cache -q -t "$ICONS" 2>/dev/null || true
  update-mime-database "$MIME" 2>/dev/null || true
}

# Files under the pre-0.4.0 app id.
rm -f "$MIME/packages/$OLD_ID.xml"
for s in "${SIZES[@]}"; do rm -f "$ICONS/$s/apps/$OLD_ID.png"; done

if [[ "${1:-}" == "--remove" ]]; then
  # Keep running's service, if the app wrote one here (D-106).
  UNIT="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/glitchrx.service"
  if [[ -f "$UNIT" ]]; then
    systemctl --user disable --now glitchrx.service 2>/dev/null || true
    rm -f "$UNIT"
    systemctl --user daemon-reload 2>/dev/null || true
  fi
  rm -f "$BIN" "$CLI" "$APPS/$ENTRY" "$MIME/packages/$ID.xml"
  for s in "${SIZES[@]}"; do rm -f "$ICONS/$s/apps/$ID.png"; done
  refresh
  echo "glitchrx desktop removed"
  exit 0
fi

# The GUI is embedded at build time, so build it first.
(cd web && { [[ -d node_modules ]] || npm ci; } && npm run build)
cargo build --release -p glitchrx-desktop -p glitchrx-cli

install -Dm755 target/release/glitchrx-desktop "$BIN"
install -Dm755 target/release/glitchrx "$CLI"
for i in "${!SIZES[@]}"; do
  install -Dm644 "crates/glitchrx-desktop/icons/${SOURCES[$i]}" "$ICONS/${SIZES[$i]}/apps/$ID.png"
done
install -Dm644 "crates/glitchrx-desktop/mime/$ID.xml" "$MIME/packages/$ID.xml"
install -d "$APPS"
cat > "$APPS/$ENTRY" <<DESKTOP
[Desktop Entry]
Type=Application
Name=glitchrx
GenericName=Photo databender
Comment=Databend photos the way Audacity would
Exec=$BIN %f
MimeType=application/vnd.glitchrx.project;application/vnd.glitcharaxia.project;
Icon=$ID
Terminal=false
Categories=Graphics;2DGraphics;RasterGraphics;
StartupWMClass=glitchrx-desktop
DESKTOP
refresh
echo "installed: $BIN"
echo "launcher entry: $APPS/$ENTRY"

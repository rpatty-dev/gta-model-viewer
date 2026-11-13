#!/bin/sh
# Installs GTA Model Viewer for the current user (~/.local). Run from the extracted tarball.
set -e
cd "$(dirname "$0")"
BIN="$HOME/.local/bin"; APPS="$HOME/.local/share/applications"; ICONS="$HOME/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$BIN" "$APPS" "$ICONS"
install -m 755 gta-model-viewer "$BIN/gta-model-viewer"
install -m 644 gta-model-viewer.png "$ICONS/gta-model-viewer.png"
sed "s|^Exec=gta-model-viewer|Exec=$BIN/gta-model-viewer|" gta-model-viewer.desktop > "$APPS/gta-model-viewer.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
echo "Installed to $BIN/gta-model-viewer"

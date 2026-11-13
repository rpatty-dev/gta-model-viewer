#!/bin/sh
# Builds "GTA Model Viewer.app" and, with --dmg, a drag-to-Applications disk image.
# Optional: TARGET=universal builds arm64 + x86_64 and merges them with lipo.
set -e
cd "$(dirname "$0")"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="GTA Model Viewer.app"
if [ "$TARGET" = "universal" ]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  cargo build --release --target aarch64-apple-darwin
  cargo build --release --target x86_64-apple-darwin
  mkdir -p target/universal
  lipo -create -output target/universal/gta-model-viewer \
    target/aarch64-apple-darwin/release/gta-model-viewer target/x86_64-apple-darwin/release/gta-model-viewer
  BIN=target/universal/gta-model-viewer
else
  cargo build --release
  BIN=target/release/gta-model-viewer
fi
rm -rf "$APP" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/"
cp assets/icon.icns "$APP/Contents/Resources/icon.icns"
sed "s/VERSION/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
codesign --force --deep --sign - "$APP" 2>/dev/null || true # ad-hoc: required on Apple silicon
echo "Built $APP"
if [ "$1" = "--dmg" ]; then
  STAGE=$(mktemp -d)
  cp -R "$APP" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  DMG="gta-model-viewer-$VERSION-macos.dmg"
  rm -f "$DMG"
  hdiutil create -volname "GTA Model Viewer" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
  rm -rf "$STAGE"
  echo "Built $DMG"
fi

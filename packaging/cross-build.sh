#!/bin/sh
# Builds Linux (x86_64, glibc 2.31+) and Windows (x64) release artifacts from macOS or Linux.
# Needs: zig, cargo-zigbuild, cargo-deb, mingw-w64, msitools (wixl).
set -e
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist

# Linux
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.31
LBIN=target/x86_64-unknown-linux-gnu/release/gta-model-viewer
cargo deb --no-build --no-strip --target x86_64-unknown-linux-gnu --output "dist/gta-model-viewer_${V}_amd64.deb"
D="gta-model-viewer-$V-linux-x86_64"
rm -rf "dist/$D" && mkdir -p "dist/$D"
cp "$LBIN" README.md LICENSE packaging/linux/gta-model-viewer.desktop packaging/linux/install.sh "dist/$D/"
cp assets/icon-256.png "dist/$D/gta-model-viewer.png"
tar -C dist -czf "dist/$D.tar.gz" "$D" && rm -rf "dist/$D"

# Windows
cargo build --release --target x86_64-pc-windows-gnu
WBIN=target/x86_64-pc-windows-gnu/release/gta-model-viewer.exe
wixl -a x64 -D Version="$V" -D Exe="$WBIN" -D Icon=assets/icon.ico -o "dist/gta-model-viewer-$V-windows-x64.msi" packaging/windows/installer.wxs
Z="dist/gta-model-viewer-$V-windows-x64-portable.zip"
rm -f "$Z" && zip -qj "$Z" "$WBIN" README.md LICENSE

ls -la dist

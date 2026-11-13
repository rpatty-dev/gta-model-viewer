#!/bin/sh
# Regenerates every icon format from assets/icon.svg (needs rsvg-convert; iconutil on macOS).
set -e
cd "$(dirname "$0")/../assets"
rsvg-convert -w 1024 -h 1024 icon.svg -o icon.png
rsvg-convert -w 256 -h 256 icon.svg -o icon-256.png
SET=$(mktemp -d)/icon.iconset && mkdir -p "$SET"
for s in 16 32 128 256 512; do
  rsvg-convert -w $s -h $s icon.svg -o "$SET/icon_${s}x${s}.png"
  rsvg-convert -w $((s*2)) -h $((s*2)) icon.svg -o "$SET/icon_${s}x${s}@2x.png"
done
command -v iconutil >/dev/null && iconutil -c icns "$SET" -o icon.icns
python3 - <<'PY'
import struct, subprocess
sizes = [16, 24, 32, 48, 64, 128, 256]
pngs = [subprocess.run(['rsvg-convert', '-w', str(s), '-h', str(s), 'icon.svg'], capture_output=True, check=True).stdout for s in sizes]
off = 6 + 16 * len(sizes); ent = b''
for s, p in zip(sizes, pngs):
    ent += struct.pack('<BBBBHHII', s % 256, s % 256, 0, 0, 1, 32, len(p), off); off += len(p)
open('icon.ico', 'wb').write(struct.pack('<HHH', 0, 1, len(sizes)) + ent + b''.join(pngs))
PY
echo "icons regenerated"

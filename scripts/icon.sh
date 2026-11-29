#!/usr/bin/env bash
# Makes icon/Bamboo.icns from icon/bamboo.svg, with the tools every Mac has: QuickLook
# draws the SVG, scripts/icon-mask.swift cuts it to the shape of an app icon, and sips
# and iconutil make the sizes and the .icns. Run it again after changing the SVG.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
svg="$root/icon/bamboo.svg"
out="$root/icon/Bamboo.icns"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The SVG fills a square of 1024 (cut at its sides if it is not square), so QuickLook
# leaves no border.
cat > "$work/square.svg" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1024" height="1024" viewBox="0 0 1024 1024">
  <image x="0" y="0" width="1024" height="1024" preserveAspectRatio="xMidYMid slice" xlink:href="file://$svg"/>
</svg>
SVG
qlmanage -t -s 1024 -o "$work" "$work/square.svg" >/dev/null
swift "$root/scripts/icon-mask.swift" "$work/square.svg.png" "$work/icon.png"

set="$work/Bamboo.iconset"
mkdir "$set"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$work/icon.png" --out "$set/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$work/icon.png" --out "$set/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$out"
echo "wrote $out"

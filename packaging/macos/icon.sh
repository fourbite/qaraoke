#!/bin/bash
# Draws Qaraoke.icns from icon.svg. Needs rsvg-convert (brew install librsvg), which a build does not.
set -euo pipefail
cd "$(dirname "$0")"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
set="$work/Qaraoke.iconset"
mkdir "$set"
for size in 16 32 128 256 512; do
  rsvg-convert --width $size --output "$set/icon_${size}x$size.png" icon.svg
  rsvg-convert --width $((size * 2)) --output "$set/icon_${size}x$size@2x.png" icon.svg
done
iconutil --convert icns --output Qaraoke.icns "$set"

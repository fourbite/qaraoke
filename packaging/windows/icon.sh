#!/bin/bash
# Draws Qaraoke.ico from the icon of macOS. Needs rsvg-convert and magick (brew install librsvg imagemagick),
# which a build does not.
set -euo pipefail
cd "$(dirname "$0")"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
pictures=()
for size in 16 24 32 48 64 128 256; do
  rsvg-convert --width $size --output "$work/$size.png" ../macos/icon.svg
  pictures+=("$work/$size.png")
done
magick "${pictures[@]}" Qaraoke.ico

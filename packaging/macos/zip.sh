#!/bin/bash
# Makes the zip that people download, and its SHA-256, next to the app. Usage: zip.sh APP [ENDING]
set -euo pipefail
cd "$(dirname "$1")"
app=$(basename "$1") ending=${2:-}

version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
zip=Qaraoke-$version-macos-arm64$ending.zip
rm -f "$zip" "$zip.sha256"
ditto -c -k --keepParent "$app" "$zip"
shasum -a 256 "$zip" | tee "$zip.sha256"

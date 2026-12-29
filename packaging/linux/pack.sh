#!/bin/bash
# Makes the files of a release from the folder of an app: the AppImage that people download, the package and the list
# that an update reads, and their SHA-256. Usage: pack.sh APP VERSION FOLDER. The folder is emptied first.
set -euo pipefail
cd "$(dirname "$0")/../.."
packaging=$PWD/packaging
app=$1 version=$2 out=$3

id=dev.fourbite.qaraoke
name=Qaraoke-$version-linux-x64
rm -rf "$out"
mkdir -p "$out"
# With zstd, the app opens faster than with the gzip that Velopack takes by itself.
"${VPK:-packaging/vpk.sh}" pack --packId "$id" --packTitle Qaraoke --packAuthors Fourbite --packVersion "$version" \
  --packDir "$app" --mainExe qaraoke --runtime linux-x64 --channel linux --compression zstd --outputDir "$out" \
  --delta None

cd "$out"
mv "$id.AppImage" "$name.AppImage"
# Only vpk and apps from before Velopack read these.
rm -f assets.linux.json RELEASES-linux
"$packaging/sha256.sh" ./*.AppImage ./*.nupkg ./*.json | sed 's| [ *]\./|  |' | tee "$name.sha256"

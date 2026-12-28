#!/bin/bash
# Makes the files of a release from the folder of an app: the setup program that people download, the package
# and the list that an update reads, and their SHA-256. Usage: pack.sh APP VERSION FOLDER. The folder is emptied
# first.
#
# The setup is for one person and needs no administrator.
set -euo pipefail
cd "$(dirname "$0")/../.."
packaging=$PWD/packaging
app=$1 version=$2 out=$3
echo "No certificate: there is none for Windows yet, so Windows warns before it opens the setup."

# Everything in %LOCALAPPDATA%\<id> is deleted with the app. The library is in %LOCALAPPDATA%\Qaraoke, so this
# must never be that name.
id=dev.fourbite.qaraoke
name=Qaraoke-$version-windows-x64
rm -rf "$out"
mkdir -p "$out"
"${VPK:-packaging/vpk.sh}" pack --packId "$id" --packTitle Qaraoke --packAuthors Fourbite --packVersion "$version" \
  --packDir "$app" --mainExe qaraoke.exe --icon packaging/windows/Qaraoke.ico --runtime win-x64 --channel win \
  --outputDir "$out" --noPortable --delta None

cd "$out"
mv "$id-win-Setup.exe" "$name-setup.exe"
# Only vpk and apps from before Velopack read these.
rm -f assets.win.json RELEASES
"$packaging/sha256.sh" ./*.exe ./*.nupkg ./*.json | sed 's| [ *]\./|  |' | tee "$name.sha256"

#!/bin/bash
# Makes the files of a release from an app: the zip that people download, the package and the list that an update
# reads, and their SHA-256. Usage: pack.sh APP FOLDER. The folder is emptied first.
#
# DEVELOPER_ID    "Developer ID Application: ...", the certificate that signs the app
# NOTARY_PROFILE  the name under which notarytool keeps the notary key, see docs/release.md
#
# With both, the app opens on every Mac, also offline. Without them, macOS asks people before it opens the app.
# It is signed here and not before, because Velopack puts its updater into the app.
set -euo pipefail
cd "$(dirname "$0")/../.."
packaging=$PWD/packaging
app=$1 out=$2

if [ -n "${DEVELOPER_ID:-}${NOTARY_PROFILE:-}" ]; then
  : "${DEVELOPER_ID:?is not set, but NOTARY_PROFILE is}" "${NOTARY_PROFILE:?is not set, but DEVELOPER_ID is}"
  channel=osx ending=
  signature=(--signAppIdentity "$DEVELOPER_ID" --notaryProfile "$NOTARY_PROFILE")
else
  # A channel of its own, so that a signed app never updates itself to one without a signature.
  channel=osx-unsigned ending=-unsigned
  # A downloaded app without any signature counts as damaged, so there is always one.
  signature=(--signAppIdentity -)
  echo "No certificate: the app is not signed, and macOS asks before it opens it."
fi

id=dev.fourbite.qaraoke
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
name=Qaraoke-$version-macos-arm64$ending
rm -rf "$out"
mkdir -p "$out"
# An app that Apple refuses ends this.
"${VPK:-packaging/vpk.sh}" pack --packId "$id" --packTitle Qaraoke --packVersion "$version" --packDir "$app" \
  --mainExe qaraoke --runtime osx-arm64 --channel "$channel" --outputDir "$out" --noInst --delta None \
  --signEntitlements packaging/macos/qaraoke.entitlements "${signature[@]}"

cd "$out"
mv "$id-$channel-Portable.zip" "$name.zip"
# Only vpk and apps from before Velopack read these.
rm -f "assets.$channel.json" "RELEASES-$channel"
"$packaging/sha256.sh" ./*.zip ./*.nupkg ./*.json | sed 's| [ *]\./|  |' | tee "$name.sha256"

#!/bin/bash
# Has Apple check the app that build.sh signed, and puts the answer into it, so that it opens on every
# Mac, also offline. Makes the zip again.
#
# NOTARY_KEY_FILE  the notary key (.p8) from App Store Connect. Keep it outside of the repository
# NOTARY_KEY_ID    its id
# NOTARY_ISSUER    the issuer id of the team
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${NOTARY_KEY_FILE:?is not set}" "${NOTARY_KEY_ID:?is not set}" "${NOTARY_ISSUER:?is not set}"

app=target/packaging/Qaraoke.app
upload=target/packaging/notarize.zip
trap 'rm -f "$upload"' EXIT
ditto -c -k --keepParent "$app" "$upload"
xcrun notarytool submit "$upload" --wait \
  --key "$NOTARY_KEY_FILE" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER"
# This fails when Apple did not accept the app. "xcrun notarytool log" with the id above says why.
xcrun stapler staple "$app"
xcrun stapler validate "$app"
spctl --assess --type execute --verbose=2 "$app"
packaging/macos/zip.sh "$app"

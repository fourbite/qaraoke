# Release

A tag makes a draft with an app that is not signed. A maintainer replaces that app with a signed one and
publishes the draft. Nothing is published by itself.

## Before the tag

1. No Urgent or High bug is open, see [Bugs](bugs.md).
2. `version` in `Cargo.toml` is the new one, and that is merged.
3. The CI run of that commit on `main` passed on every system. Start one by hand when it left macOS out.

## Tag

```sh
git tag v0.1.0 origin/main
git push origin v0.1.0
```

This builds the app and makes a draft release with `Qaraoke-0.1.0-macos-arm64-unsigned.zip`, its SHA-256, and
notes that say how to open an app without a signature.

## Sign

On a Mac with Apple silicon, with the certificate in its keychain and the tools from
[Build it](../README.md#build-it):

```sh
git clone --branch v0.1.0 https://github.com/fourbite/qaraoke /tmp/qaraoke
cd /tmp/qaraoke
DEVELOPER_ID="Developer ID Application: NAME (TEAM)" packaging/macos/build.sh
NOTARY_KEY_FILE=~/keys/notary.p8 NOTARY_KEY_ID=ID NOTARY_ISSUER=ISSUER packaging/macos/notarize.sh
```

The app keeps the name of the folder it was built in, so do not build it in your home folder.

Keep the notary key outside of the repository. The last lines have to say `accepted` and
`source=Notarized Developer ID`. Then look at the app itself:

1. Put the zip on a Mac or a user account that never had Qaraoke, and turn the network off.
2. Open the app with a double click. macOS asks once whether to open a downloaded app, and nothing else.
3. Add a folder and sing a song. Listen to it.

## Publish

```sh
cd target/packaging
gh release upload v0.1.0 Qaraoke-0.1.0-macos-arm64.zip Qaraoke-0.1.0-macos-arm64.zip.sha256
gh release delete-asset v0.1.0 Qaraoke-0.1.0-macos-arm64-unsigned.zip
gh release delete-asset v0.1.0 Qaraoke-0.1.0-macos-arm64-unsigned.zip.sha256
```

Write the notes of the draft again: what is new, the Medium and Low bugs that people will notice, and the new
SHA-256. Take out the part about opening an app without a signature. Then publish it.

Without the certificate, the app from the draft works too, and its notes stay as they are.

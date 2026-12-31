# Release

Each version has its own branch, so that work on the next one goes on in `main`. A tag makes a draft with
the packages of macOS, Windows and Linux, which are not signed. A maintainer replaces the ones of macOS with signed ones
and publishes the draft. Nothing is published by itself.

## The branch

Make it when everything planned for the version is in `main`:

```sh
git push origin origin/main:refs/heads/release/0.2
```

From then on only fixes go in. A fix is merged into `main` first, and then copied with
`git cherry-pick -x <commit>`, so that the next version has it too.

## Before the tag

1. No Urgent or High bug is open, see [Bugs](bugs.md).
2. `version` in `Cargo.toml` of the branch is the new one. `main` gets the number of the next version.
3. [Known problems](known-problems.md) and the guide, in [Thai](guide/th.md) and [English](guide/en.md), are about
   the new version in `main`.
4. The CI run of the last commit of the branch passed on every system:
   `gh workflow run ci.yml --ref release/0.2`

5. `NEW` in `crates/qaraoke/src/words.rs` has the version and what is new in it, in one line and both languages, in `main` and
   in the branch. The app says it once after the update. A version with only fixes keeps the line of the one before, and the
   app then only says its number.

6. No newer [QuickJS-ng](https://github.com/quickjs-ng/quickjs/releases) fixes something that matters here, and none of its
   [security reports](https://github.com/quickjs-ng/quickjs/security/advisories) is about the version in
   `crates/qaraoke-plugins/src/script/engine/build.sh`. `cargo deny` does not see what is in that `.wasm`. A new one is built with that script, and `engine.yml` builds it again on GitHub.

## Tag

```sh
git tag v0.2.0 origin/release/0.2
git push origin v0.2.0
```

This makes the packages of all systems, tries an update with them, and makes a draft release. Its notes say how
to open an app without a signature, and have the SHA-256 of each file:

| File | What it is |
|---|---|
| `Qaraoke-0.2.0-macos-arm64-unsigned.zip` | The app for macOS |
| `Qaraoke-0.2.0-windows-x64-setup.exe` | The setup for Windows |
| `dev.fourbite.qaraoke-0.2.0-full.nupkg` | The app for Windows, for an update |
| `Qaraoke-0.2.0-linux-x64.AppImage` | The app for Linux |
| `dev.fourbite.qaraoke-0.2.0-linux-full.nupkg` | The app for Linux, for an update |
| `dev.fourbite.qaraoke-0.2.0-osx-unsigned-full.nupkg` | The app for macOS, for an update |
| `releases.<channel>.json` | The list in which the app looks for a new version |
| `Qaraoke-0.2.0-<system>.sha256` | The SHA-256 of the files of one system |

The channel is `win`, `linux`, `osx` for a signed app, or `osx-unsigned`. An app only updates itself inside its own channel,
so a signed app never becomes an unsigned one. The app looks only at the release that GitHub calls the latest.

## Sign

The notary key goes into the keychain once. Keep its file outside of the repository:

```sh
xcrun notarytool store-credentials qaraoke --key ~/keys/notary.p8 --key-id ID --issuer ISSUER
```

Then, on a Mac with Apple silicon, with the certificate in its keychain and the tools from
[Build it](../README.md#build-it):

```sh
git clone --branch v0.2.0 https://github.com/fourbite/qaraoke /tmp/qaraoke
cd /tmp/qaraoke
export DEVELOPER_ID="Developer ID Application: NAME (TEAM)" NOTARY_PROFILE=qaraoke
packaging/macos/build.sh
packaging/try-update.sh
```

The app keeps the name of the folder it was built in, so do not build it in your home folder.

`build.sh` signs the app, waits for Apple to accept it, and leaves the files in `target/packaging/release`. It ends
with an error when Apple or `spctl` refuses. When only that went wrong, `packaging/macos/pack.sh
target/packaging/Qaraoke.app target/packaging/release` does it again without building.

`try-update.sh` makes two made-up versions, which Apple checks too, and updates one to the other in a folder of its
own. It has to say `accepted` and `source=Notarized Developer ID` for each version, and end with
`the update works`.

Then look at the app itself:

1. Put the zip on a Mac or a user account that never had Qaraoke, and turn the network off.
2. Open the app with a double click. macOS asks once whether to open a downloaded app, and nothing else.
3. Add a folder and sing a song. Listen to it.

There is no certificate for Windows yet, so its setup stays as the tag made it. The pictures of its screens on
Windows 11 are in the run of the tag, under `pictures-…`. Look at them, and at the ones of Ubuntu and Fedora next to them. Linux needs no signature. Open its
AppImage once on a real desktop with GNOME, because CI has none.

## Publish

First take every file of the unsigned app out of the draft, then add all the signed ones:

```sh
for file in $(gh release view v0.2.0 --json assets --jq '.assets[].name | select(contains("unsigned"))'); do
  gh release delete-asset v0.2.0 "$file" --yes
done
gh release upload v0.2.0 target/packaging/release/*
```

Write the notes of the draft again: what is new, links to the [known problems](known-problems.md) and to
[Get help](../SUPPORT.md), and the SHA-256 of the files that are in the draft now. Take out the part about macOS,
which is for an app without a signature, and keep the ones about Windows and Linux. Without the certificate, the app from the
draft works too, and both parts stay. The web page offers only the signed app, so it then stays as it was.

Then publish it, with a post in the Announcements of Discussions:

```sh
gh release edit v0.2.0 --draft=false --discussion-category Announcements
```

From then on, every app from 0.2 on finds the version by itself and installs it when it is closed. The notes are the page
that Cmd + U opens in the app.

A fix for a version that is not the newest one gets `--latest=false` too, because the web page offers the latest.

Afterwards:

1. Open [qaraoke.fourbite.dev](https://qaraoke.fourbite.dev). The release builds it again with `site.yml` of its tag. A
   tag without that file, such as `v0.1.0`, starts nothing, so start it by hand: `gh workflow run site.yml`
2. Look at the news channel on [Discord](https://discord.gg/EfhAApyK5p), where the version is announced by itself. When
   it is not there, the webhook in the settings of the repository says why.
3. In a pull request, give the page and the guide the pictures of this version, and read whether their texts still fit:
   `for p in docs/images/released/*.png; do git show "v0.2.0:docs/images/${p##*/}" > "$p"; done`
4. Change what still speaks of the version before, or says that there is nothing to download: the README and the
   pinned discussion.

## Try the packages without a release

`packaging/macos/build.sh`, `packaging/linux/build.sh`, or `packaging/windows/build.sh` in the Git Bash of Windows, makes the packages, and
`packaging/try-update.sh` tries them. A pull request that changes how they are made does the same on GitHub.

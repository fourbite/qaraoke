#!/bin/bash
# Tests of the packaging scripts, without a network, a certificate or a Mac.
set -euo pipefail
cd "$(dirname "$0")"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

echo "a download is refused when its SHA-256 differs"
echo "sounds" >"$work/source"
right=$(./sha256.sh "$work/source" | cut -d ' ' -f 1)
wrong=${right//[0-9]/0}
if ./download.sh "file://$work/source" "$wrong" "$work/out/file" 2>/dev/null; then
  fail "a wrong file was taken"
fi
[ -z "$(ls "$work/out")" ] || fail "a wrong file was left behind"

echo "a right one is taken, and not loaded again"
./download.sh "file://$work/source" "$right" "$work/out/file"
cmp "$work/source" "$work/out/file"
./download.sh "file://$work/gone" "$right" "$work/out/file"

echo "a file that was damaged later is loaded again"
echo "damaged" >"$work/out/file"
./download.sh "file://$work/source" "$right" "$work/out/file"
cmp "$work/source" "$work/out/file"

# Stand-ins for the tools that are not on every system. The one for vpk writes down what it is asked for and
# makes the files that vpk makes.
mkdir "$work/bin"
cat >"$work/bin/plutil" <<'TOOL'
#!/bin/bash
echo 1.2.3
TOOL
cat >"$work/bin/vpk" <<'TOOL'
#!/bin/bash
echo "$*" >>"$CALLS"
[ -z "${REFUSED:-}" ] || exit 1
while [ $# -gt 0 ]; do
  case $1 in
    --channel) channel=$2 ;;
    --outputDir) out=$2 ;;
    --packId) id=$2 ;;
    --packVersion) version=$2 ;;
  esac
  shift
done
for file in "$id-$channel-Portable.zip" "$id-$channel-Setup.exe" "$id-$version-$channel-full.nupkg" \
  "releases.$channel.json" "assets.$channel.json"; do
  echo "$file" >"$out/$file"
done
case $channel in
  win)
    rm "$out/$id-$channel-Portable.zip"
    mv "$out/$id-$version-$channel-full.nupkg" "$out/$id-$version-full.nupkg"
    ;;
  linux)
    rm "$out/$id-$channel-Setup.exe"
    mv "$out/$id-$channel-Portable.zip" "$out/$id.AppImage"
    ;;
  *) rm "$out/$id-$channel-Setup.exe" ;;
esac
TOOL
chmod +x "$work/bin/"*
export CALLS=$work/calls VPK=$work/bin/vpk
unset DEVELOPER_ID NOTARY_PROFILE
out=$work/release
pack_macos() {
  : >"$CALLS"
  env PATH="$work/bin:$PATH" "$@" macos/pack.sh Qaraoke.app "$out" >/dev/null 2>&1
}
signed=(DEVELOPER_ID="Developer ID" NOTARY_PROFILE=notary)

echo "half of what signing needs is refused, and nothing is made"
for half in "${signed[@]}"; do
  if pack_macos "$half"; then
    fail "it went on with only $half"
  fi
  [ ! -s "$CALLS" ] || fail "something ran with only $half"
done

echo "an app without a certificate says so, and has updates of its own"
pack_macos || fail "it does not pack without a certificate"
expected="Qaraoke-1.2.3-macos-arm64-unsigned.sha256
Qaraoke-1.2.3-macos-arm64-unsigned.zip
dev.fourbite.qaraoke-1.2.3-osx-unsigned-full.nupkg
releases.osx-unsigned.json"
[ "$(LC_ALL=C ls "$out")" = "$expected" ] || fail "the files were: $(ls "$out")"
grep -q -- "--signAppIdentity -$" "$CALLS" || fail "it has no signature at all"

echo "a signed one is notarized, and nothing of the other is left"
pack_macos "${signed[@]}" || fail "it does not pack with a certificate"
expected="Qaraoke-1.2.3-macos-arm64.sha256
Qaraoke-1.2.3-macos-arm64.zip
dev.fourbite.qaraoke-1.2.3-osx-full.nupkg
releases.osx.json"
[ "$(LC_ALL=C ls "$out")" = "$expected" ] || fail "the files were: $(ls "$out")"
grep -q -- "--signAppIdentity Developer ID --notaryProfile notary$" "$CALLS" || fail "it is not notarized"

echo "an app that Apple refuses leaves no files"
if pack_macos "${signed[@]}" REFUSED=1; then
  fail "it went on after vpk failed"
fi
[ -z "$(ls "$out")" ] || fail "there are files after vpk failed"

echo "macOS lets the app listen, with a reason in both languages, and nothing more"
grep -q "NSMicrophoneUsageDescription" macos/Info.plist || fail "macOS ends an app that listens without a reason"
for language in en th; do
  grep -q '^NSMicrophoneUsageDescription = ".*";$' "macos/$language.lproj/InfoPlist.strings" || fail "no reason in $language"
done
grep -qF "$(sed -n 's/^NSMicrophoneUsageDescription = "\(.*\)";$/\1/p' macos/en.lproj/InfoPlist.strings)" macos/Info.plist ||
  fail "the two reasons in English differ"
grep -q -- "--signEntitlements packaging/macos/qaraoke.entitlements " "$CALLS" || fail "it is signed without them"
[ "$(grep -o "<key>.*</key>" macos/qaraoke.entitlements)" = "<key>com.apple.security.device.audio-input</key>" ] ||
  fail "the entitlements are not the one for the microphone"

echo "on Windows the app is not installed over the library"
windows/pack.sh Qaraoke 1.2.3 "$work/windows" >/dev/null
[ -f "$work/windows/Qaraoke-1.2.3-windows-x64-setup.exe" ] || fail "there is no setup"
if grep -q -- "--packId Qaraoke " "$CALLS"; then
  fail "removing the app would remove the library"
fi

echo "for Linux there is one file to download, and it can update itself"
linux/pack.sh Qaraoke.AppDir 1.2.3 "$work/linux" >/dev/null
expected="Qaraoke-1.2.3-linux-x64.AppImage
Qaraoke-1.2.3-linux-x64.sha256
dev.fourbite.qaraoke-1.2.3-linux-full.nupkg
releases.linux.json"
[ "$(LC_ALL=C ls "$work/linux")" = "$expected" ] || fail "the files were: $(ls "$work/linux")"

echo "a desktop finds the icon by the name that the windows have"
name=$(sed -n 's/^pub(crate) const APP_ID: &str = "\(.*\)";$/\1/p' ../crates/qaraoke/src/main_window.rs)
for key in Icon StartupWMClass; do
  grep -qx "$key=$name" "linux/$name.desktop" || fail "$key is not $name"
done

echo "a draft needs the whole files of all systems"
pack_macos
if ./draft.sh "$out" "$work/notes.md" 2>/dev/null; then
  fail "it took one system for three"
fi
cp "$work/windows/"* "$out/"
if ./draft.sh "$out" "$work/notes.md" 2>/dev/null; then
  fail "it took two systems for three"
fi
cp "$work/linux/"* "$out/"
./draft.sh "$out" "$work/notes.md" >/dev/null
grep -q "Qaraoke-1.2.3-windows-x64-setup.exe" "$work/notes.md" || fail "the notes have no SHA-256"
for way in "Open Anyway" "Run anyway" "chmod +x"; do
  grep -q "$way" "$work/notes.md" || fail "the notes do not say how to open an app without a signature: $way"
done
echo "changed" >>"$out/Qaraoke-1.2.3-windows-x64-setup.exe"
if ./draft.sh "$out" "$work/notes.md" >/dev/null 2>&1; then
  fail "it took a changed file"
fi

echo "all packaging tests passed"

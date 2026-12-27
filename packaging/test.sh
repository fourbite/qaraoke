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
right=$(shasum -a 256 "$work/source" | cut -d ' ' -f 1)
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

# Stand-ins for the tools of Apple. They write down what they are asked for.
mkdir "$work/bin"
for tool in xcrun spctl ditto plutil; do
  cat >"$work/bin/$tool" <<'TOOL'
#!/bin/bash
echo "${0##*/} $*" >>"$CALLS"
[[ "${0##*/} $*" != "${BROKEN:-nothing} "* ]]
TOOL
  chmod +x "$work/bin/$tool"
done
export CALLS=$work/calls
notarize() {
  : >"$CALLS"
  mkdir -p ../target/packaging
  env PATH="$work/bin:$PATH" "$@" macos/notarize.sh >/dev/null 2>&1
}
key=(NOTARY_KEY_FILE=key.p8 NOTARY_KEY_ID=id NOTARY_ISSUER=issuer)

echo "without a notary key, nothing is sent"
if notarize env -u NOTARY_KEY_FILE NOTARY_KEY_ID=id NOTARY_ISSUER=issuer; then
  fail "it went on without a key"
fi
[ ! -s "$CALLS" ] || fail "something ran without a key"

echo "an app that Apple refuses gets no zip"
for step in "xcrun notarytool" "xcrun stapler" spctl; do
  if notarize "${key[@]}" BROKEN="$step"; then
    fail "it went on after $step failed"
  fi
  [ "$(grep -c '^ditto' "$CALLS")" = 1 ] || fail "there is a zip after $step failed"
done

echo "the zip is made after the answer of Apple is in the app"
# The stand-in makes no zip, so the script ends at its SHA-256, with a file to clean up.
notarize "${key[@]}" || true
rm -f ../target/packaging/Qaraoke--macos-arm64.zip.sha256
steps=$(cut -d ' ' -f 1-3 "$CALLS" | grep -v '^plutil' | sed 's/ -c -k//; s/ --assess.*//')
expected="ditto
xcrun notarytool submit
xcrun stapler staple
xcrun stapler validate
spctl
ditto"
[ "$steps" = "$expected" ] || fail "the steps were: $steps"

echo "all packaging tests passed"

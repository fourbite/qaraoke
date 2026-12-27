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

echo "all packaging tests passed"

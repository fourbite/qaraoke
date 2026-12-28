#!/bin/bash
# Downloads a file and refuses it when it is not the expected one. Usage: download.sh URL SHA256 FILE
set -euo pipefail
url=$1 sha256=$2 file=$3
packaging=$(dirname "$0")

is_right() {
  [ "$("$packaging/sha256.sh" "$1" | cut -d ' ' -f 1)" = "$sha256" ]
}

if [ -f "$file" ] && is_right "$file"; then
  exit
fi
mkdir -p "$(dirname "$file")"
# It gets its name only after the check, so that a wrong or half file is never used.
part="$file.part"
trap 'rm -f "$part"' EXIT
curl --silent --show-error --fail --location --retry 3 --output "$part" "$url"
if ! is_right "$part"; then
  echo "refused, because its SHA-256 is not $sha256: $url" >&2
  exit 1
fi
mv -f "$part" "$file"

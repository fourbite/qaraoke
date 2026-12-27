#!/bin/bash
# Downloads the SoundFont of the app and prints where it is. Decision 3 in docs/decisions.md says why this
# one. A new version also needs its license in packaging/licenses and its line in THIRD_PARTY.md.
set -euo pipefail
cd "$(dirname "$0")/.."

commit=684543d5e5efaef08d02be50dcda8d552478fa60
sha256=9575028c7a1f589f5770fccc8cff2734566af40cd26ed836944e9a5152688cfe
file=target/packaging/GeneralUser-GS.sf2

packaging/download.sh \
  "https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/$commit/GeneralUser-GS.sf2" "$sha256" "$file"
echo "$file"

#!/bin/bash
# Puts every license of the app into a folder. Usage: licenses.sh TARGET FOLDER
set -euo pipefail
cd "$(dirname "$0")/.."
target=$1 folder=$2
out=target/packaging

case $(uname -s) in
  Darwin)
    about=cargo-about-0.9.3-aarch64-apple-darwin
    sha256=45520df8680978a6e7c4023ace0e3f311c73efc208cd68e5a7f4ed4822fa0349
    ;;
  Linux)
    about=cargo-about-0.9.3-x86_64-unknown-linux-musl
    sha256=3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4
    ;;
  *)
    about=cargo-about-0.9.3-x86_64-pc-windows-msvc
    sha256=9e2942533ef1c592c4a70bdb384cae1550a3f5fc9ae40379b6662e3d2f16fe02
    ;;
esac
packaging/download.sh \
  "https://github.com/EmbarkStudios/cargo-about/releases/download/0.9.3/$about.tar.gz" \
  "$sha256" "$out/$about.tar.gz"
tar -xzf "$out/$about.tar.gz" -C "$out"

mkdir -p "$folder"
cp LICENSE "$folder/Qaraoke.txt"
cp THIRD_PARTY.md "$folder/"
cp crates/qaraoke/assets/fonts/NotoSansThai-OFL.txt packaging/licenses/GeneralUser-GS.txt \
  packaging/licenses/Velopack.txt packaging/licenses/QuickJS.txt "$folder/"
if [ "$(uname -s)" = Linux ]; then
  cp packaging/licenses/AppImage.txt "$folder/"
fi
cp packaging/licenses/phone-page.md "$folder/Page on the phone.md"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$folder/Rust standard library.html"
"$out/$about/cargo-about" generate --locked --fail --config packaging/licenses/about.toml \
  --target "$target" --manifest-path crates/qaraoke/Cargo.toml \
  --output-file "$folder/Rust packages.txt" packaging/licenses/about.hbs

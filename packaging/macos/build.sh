#!/bin/bash
# Makes target/packaging/Qaraoke.app for Apple silicon, and a zip of it with its SHA-256.
#
# DEVELOPER_ID="Developer ID Application: ..." signs it with that certificate. After that, notarize.sh
# makes it open on every Mac. Without one, macOS asks people before it opens the app.
#
# Options go to cargo. A Mac without the Metal compiler can use --features gpui_platform/runtime_shaders
# to try things out. Never release such an app: it compiles its shaders at each start.
set -euo pipefail
cd "$(dirname "$0")/../.."

target=aarch64-apple-darwin
out=target/packaging
app=$out/Qaraoke.app
resources=$app/Contents/Resources
licenses=$resources/Licenses

about=cargo-about-0.9.3-$target
packaging/download.sh \
  "https://github.com/EmbarkStudios/cargo-about/releases/download/0.9.3/$about.tar.gz" \
  45520df8680978a6e7c4023ace0e3f311c73efc208cd68e5a7f4ed4822fa0349 "$out/$about.tar.gz"
tar -xzf "$out/$about.tar.gz" -C "$out"
sound_font=$(packaging/sound-font.sh)

# The program names the place in the code when it fails. That must not name the person who built it. The
# shaders of GPUI still name the folder of target, see docs/release.md.
sysroot=$(rustc --print sysroot)
export RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$sysroot=rust"
cargo build --locked --release --target "$target" -p qaraoke "$@"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$licenses"
cp "target/$target/release/qaraoke" "$app/Contents/MacOS/qaraoke"
cp packaging/macos/Qaraoke.icns "$resources/"
cp "$sound_font" "$resources/"

version=$(cargo pkgid --locked -p qaraoke)
version=${version##*[#@]}
cp packaging/macos/Info.plist "$app/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"

cp LICENSE "$licenses/Qaraoke.txt"
cp THIRD_PARTY.md "$licenses/"
cp crates/qaraoke/assets/fonts/NotoSansThai-OFL.txt packaging/licenses/GeneralUser-GS.txt "$licenses/"
cp "$sysroot/share/doc/rust/COPYRIGHT-library.html" "$licenses/Rust standard library.html"
"$out/$about/cargo-about" generate --locked --fail --config packaging/licenses/about.toml \
  --manifest-path crates/qaraoke/Cargo.toml --output-file "$licenses/Rust packages.txt" \
  packaging/licenses/about.hbs

# Nothing else inside is a program, so signing the app signs all of it. An app without any signature
# counts as damaged after a download, so there is always one. The hardened runtime is always on, so that
# an app from CI behaves like the one that is released.
if [ -n "${DEVELOPER_ID:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$DEVELOPER_ID" "$app"
  ending=
else
  codesign --force --options runtime --timestamp=none --sign - "$app"
  # So that nobody takes it for the one that opens without a question.
  ending=-unsigned
fi
codesign --verify --strict --verbose=2 "$app"
packaging/macos/zip.sh "$app" "$ending"

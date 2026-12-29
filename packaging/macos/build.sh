#!/bin/bash
# Makes target/packaging/Qaraoke.app for Apple silicon, and with pack.sh the files of a release from it.
#
# DEVELOPER_ID and NOTARY_PROFILE sign it, see pack.sh.
#
# Options go to cargo. A Mac without the Metal compiler can use --features gpui_platform/runtime_shaders
# to try things out. Never release such an app: it compiles its shaders at each start.
set -euo pipefail
cd "$(dirname "$0")/../.."

target=aarch64-apple-darwin
app=target/packaging/Qaraoke.app
resources=$app/Contents/Resources
sound_font=$(packaging/sound-font.sh)

# The program names the place in the code when it fails. That must not name the person who built it. The
# shaders of GPUI still name the folder of target, see docs/release.md.
sysroot=$(rustc --print sysroot)
export RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$sysroot=rust"
cargo build --locked --release --target "$target" -p qaraoke "$@"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$resources"
cp "target/$target/release/qaraoke" "$app/Contents/MacOS/qaraoke"
cp packaging/macos/Qaraoke.icns "$sound_font" "$resources/"
cp -R packaging/macos/en.lproj packaging/macos/th.lproj "$resources/"
packaging/licenses.sh "$target" "$resources/Licenses"

version=$(cargo pkgid --locked -p qaraoke)
version=${version##*[#@]}
cp packaging/macos/Info.plist "$app/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"

packaging/macos/pack.sh "$app" target/packaging/release

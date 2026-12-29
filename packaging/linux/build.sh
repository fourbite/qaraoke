#!/bin/bash
# Makes target/packaging/Qaraoke.AppDir, the folder that becomes the AppImage, and with pack.sh the files of a release
# from it. Options go to cargo.
#
# The app runs with the C library of the system that builds it and with every later one. So a release is built on
# Ubuntu 24.04. It needs the packages in ../../README.md, squashfs-tools and unzip.
set -euo pipefail
cd "$(dirname "$0")/../.."

target=x86_64-unknown-linux-gnu
app=target/packaging/Qaraoke.AppDir
sound_font=$(packaging/sound-font.sh)

# As in ../macos/build.sh, no folder of this computer stays in the program. It finds the libraries of the app by its own
# place, because a variable would also reach every program that it starts. The old kind of that path also counts for the
# libraries that these need themselves.
flags=(
  "-Clink-arg=-Wl,--disable-new-dtags"
  "-Clink-arg=-Wl,-rpath,\$ORIGIN/../lib"
  "--remap-path-prefix=$PWD=."
  "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
  "--remap-path-prefix=$(rustc --print sysroot)=rust"
)
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f' && echo "${flags[*]}")
export CARGO_ENCODED_RUSTFLAGS
cargo build --locked --release --target "$target" -p qaraoke "$@"

rm -rf "$app"
mkdir -p "$app/usr/bin" "$app/usr/lib"
cp packaging/linux/AppRun packaging/linux/dev.fourbite.qaraoke.desktop "$app/"
cp packaging/macos/icon.svg "$app/dev.fourbite.qaraoke.svg"
cp packaging/macos/icon.svg "$app/.DirIcon"
cp "target/$target/release/qaraoke" "$sound_font" "$app/usr/bin/"
packaging/licenses.sh "$target" "$app/usr/bin/Licenses"

# Not every desktop has these. The others are the C library, and what belongs to the sound and the display of the
# computer, where only its own fits.
for library in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  file=$(ldd "target/$target/release/qaraoke" | sed -n "s|^\s*$library => \(/\S*\) .*|\1|p")
  cp -L "${file:?"the app does not use $library"}" "$app/usr/lib/$library"
done

version=$(cargo pkgid --locked -p qaraoke)
packaging/linux/pack.sh "$app" "${version##*[#@]}" target/packaging/release

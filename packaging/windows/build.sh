#!/bin/bash
# Makes target/packaging/Qaraoke, the folder of the app for Windows, and with pack.sh the files of a release
# from it. Run it in Git Bash. Options go to cargo.
set -euo pipefail
cd "$(dirname "$0")/../.."

target=x86_64-pc-windows-msvc
folder=target/packaging/Qaraoke
sound_font=$(packaging/sound-font.sh)

# As in ../macos/build.sh, no folder of this computer stays in the program. Windows does not come with the
# C runtime, and an app that works offline cannot load it, so it goes inside.
flags=(
  -Ctarget-feature=+crt-static
  "--remap-path-prefix=$(cygpath -w "$PWD")=."
  "--remap-path-prefix=$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")=cargo"
  "--remap-path-prefix=$(rustc --print sysroot)=rust"
)
# Cargo reads flags with spaces in them only like this.
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f' && echo "${flags[*]}")
export CARGO_ENCODED_RUSTFLAGS
cargo build --locked --release --target "$target" -p qaraoke "$@"

rm -rf "$folder"
mkdir -p "$folder"
cp "target/$target/release/qaraoke.exe" "$sound_font" "$folder/"
packaging/licenses.sh "$target" "$folder/Licenses"

version=$(cargo pkgid --locked -p qaraoke)
packaging/windows/pack.sh "$folder" "${version##*[#@]}" target/packaging/release

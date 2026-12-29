#!/bin/bash
# Runs vpk, the packaging tool of Velopack, on macOS, on Linux and in the Git Bash of Windows. It and the .NET that it
# needs are downloaded into target/packaging, so nothing is installed. Decision 11 in docs/decisions.md says why
# this version. A new one also needs packaging/licenses/Velopack.txt again.
set -euo pipefail

version=1.2.161
vpk_sha256=2b56ce117f803fc70c103cb423bd040e395e40370f6ff6e10818e9ff9c26a323
dotnet="dotnet-runtime-10.0.16"
case $(uname -s) in
  Darwin)
    tar=/usr/bin/tar
    dotnet+=-osx-arm64.tar.gz
    dotnet_sha256=fa832935df78a4fc7888645bc7adf7fa6ec402acb94b3b032e32d74904409b52
    ;;
  Linux)
    tar=tar
    dotnet+=-linux-x64.tar.gz
    dotnet_sha256=44eba45968ab7c657bb4eed34de8833c0e682703ab86d0748bb837f0e349f123
    ;;
  MINGW* | MSYS*)
    # The one of Windows also opens a zip, and Git Bash has nothing else that does.
    tar=$(cygpath -S)/tar.exe
    dotnet+=-win-x64.zip
    dotnet_sha256=d1259eddbd6dcbceee3ec848373bbd22dffc49961807fea1912e2da29ce61e74
    ;;
  *)
    echo "there are packages for macOS, Windows and Linux only" >&2
    exit 1
    ;;
esac

packaging=$(cd "$(dirname "$0")" && pwd)
tools=$packaging/../target/packaging/tools
mkdir -p "$tools"

# Usage: unpack ARCHIVE FOLDER
unpack() {
  [ ! -d "$2" ] || return 0
  # It gets its name when it is whole.
  rm -rf "$2.part"
  mkdir "$2.part"
  local open=("$tar" -xf "$1" -C "$2.part")
  # A package is a zip, which the tar of Linux does not open.
  if [[ $(uname -s) = Linux && $1 = *.nupkg ]]; then
    open=(unzip -q "$1" -d "$2.part")
  fi
  "${open[@]}"
  mv "$2.part" "$2"
}

"$packaging/download.sh" "https://builds.dotnet.microsoft.com/dotnet/Runtime/10.0.16/$dotnet" \
  "$dotnet_sha256" "$tools/$dotnet"
"$packaging/download.sh" \
  "https://github.com/velopack/velopack/releases/download/$version/vpk.$version.nupkg" \
  "$vpk_sha256" "$tools/vpk-$version.nupkg"
unpack "$tools/$dotnet" "$tools/${dotnet%.*}.d"
unpack "$tools/vpk-$version.nupkg" "$tools/vpk-$version"

"$tools/${dotnet%.*}.d/dotnet" "$tools/vpk-$version/tools/net10.0/any/vpk.dll" \
  --skip-updates --legacyConsole "$@"

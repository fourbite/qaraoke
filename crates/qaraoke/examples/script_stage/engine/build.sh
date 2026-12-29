#!/usr/bin/env bash
# Builds quickjs.wasm from the QuickJS that comes with rquickjs-sys, so that both ways run the same engine.
#   build.sh <folder of wasi-sdk 35> <folder of rquickjs-sys 0.15.0>
#
# The one here was made on macOS with wasi-sdk 35.0 (SHA-256 of the archive for arm64:
# 257b6c4cf1fa06006418c59e7c53a5ccf7d7020a8f18698ddef5550c17db3109) and rquickjs-sys 0.15.0
# (a0204d8d85764c3e52c58764a91cfcd962d4f3eeb7cba6f37f570e86d4c3a940). Its own SHA-256 is
# 9968c305e2be266dc82fdc35fc96a68b25c9fd7d9b6beaa608d83a84bb39a8f4.
set -euo pipefail
sdk=$1 source=$2/quickjs
cd "$(dirname "$0")"
"$sdk/bin/clang" --target=wasm32-wasip1 -mexec-model=reactor -O2 -DNDEBUG -D_GNU_SOURCE \
  -DEMSCRIPTEN=1 -DFE_DOWNWARD=0 -DFE_UPWARD=0 -Wno-implicit-const-int-float-conversion \
  -I"$source" glue.c "$source"/{quickjs,libregexp,libunicode,dtoa}.c \
  -Wl,--strip-all,--stack-first,--max-memory=$((48 * 1024 * 1024)),-z,stack-size=$((1024 * 1024)) -o quickjs.wasm
ls -l quickjs.wasm

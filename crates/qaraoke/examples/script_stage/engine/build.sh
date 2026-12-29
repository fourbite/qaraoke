#!/usr/bin/env bash
# Builds quickjs.wasm from the QuickJS that comes with rquickjs-sys, so that both ways run the same engine.
#   build.sh <folder of wasi-sdk 35> <folder of rquickjs-sys 0.15.0>
set -euo pipefail
sdk=$1 source=$2/quickjs
cd "$(dirname "$0")"
"$sdk/bin/clang" --target=wasm32-wasip1 -mexec-model=reactor -O2 -DNDEBUG -D_GNU_SOURCE \
  -DEMSCRIPTEN=1 -DFE_DOWNWARD=0 -DFE_UPWARD=0 -Wno-implicit-const-int-float-conversion \
  -I"$source" glue.c "$source"/{quickjs,libregexp,libunicode,dtoa}.c \
  -Wl,--strip-all,--stack-first,--max-memory=$((48 * 1024 * 1024)),-z,stack-size=$((1024 * 1024)) -o quickjs.wasm
ls -l quickjs.wasm

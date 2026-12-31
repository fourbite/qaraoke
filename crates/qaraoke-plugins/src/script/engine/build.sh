#!/usr/bin/env bash
# Builds quickjs.wasm, the engine for scripts, from QuickJS-ng and glue.c. The same sources give the same bytes.
#   build.sh <folder of wasi-sdk 35.0> <folder of QuickJS-ng 0.19.0>
#
# Where the two come from, and the SHA-256 of what was unpacked:
#   https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-35, the archive for arm64 and macOS
#     257b6c4cf1fa06006418c59e7c53a5ccf7d7020a8f18698ddef5550c17db3109
#   https://github.com/quickjs-ng/quickjs/archive/refs/tags/v0.19.0.tar.gz
#     99e20b45dc75293abad3a795957de1a5302e16bdbc707c93550aaf20c9891baf
#
# It writes the SHA-256 of the result into quickjs.wasm.sha256, and a test compares the two.
set -euo pipefail
sdk=$1 source=$2
cd "$(dirname "$0")"
"$sdk/bin/clang" --target=wasm32-wasip1 -mexec-model=reactor -O2 -DNDEBUG -D_GNU_SOURCE \
  -DEMSCRIPTEN=1 -DFE_DOWNWARD=0 -DFE_UPWARD=0 -Wno-implicit-const-int-float-conversion \
  -I"$source" glue.c "$source"/{quickjs,libregexp,libunicode,dtoa}.c \
  -Wl,--strip-all,--stack-first,--max-memory=$((48 * 1024 * 1024)),-z,stack-size=$((1024 * 1024)) -o quickjs.wasm
shasum -a 256 quickjs.wasm | cut -d ' ' -f 1 > quickjs.wasm.sha256
cat quickjs.wasm.sha256

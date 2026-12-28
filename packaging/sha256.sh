#!/bin/bash
# shasum -a 256, also in the Git Bash of Windows, which has only the other tool for it.
set -euo pipefail
if command -v shasum >/dev/null; then
  exec shasum -a 256 "$@"
fi
exec sha256sum "$@"

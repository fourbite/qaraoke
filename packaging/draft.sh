#!/bin/bash
# Checks the files of a release and writes the notes of its draft. Usage: draft.sh FOLDER NOTES
set -euo pipefail
packaging=$(cd "$(dirname "$0")" && pwd)
folder=$1 notes=$2

sums=("$folder"/*.sha256)
[ "${#sums[@]}" = 3 ] || {
  echo "there are not the files of three systems" >&2
  exit 1
}
(cd "$folder" && "$packaging/sha256.sh" --check ./*.sha256)
{
  printf '# Open it / วิธีเปิด\n\n'
  cat "$packaging/macos/unsigned.md"
  echo
  cat "$packaging/windows/unsigned.md"
  echo
  cat "$packaging/linux/unsigned.md"
  printf '\n## SHA-256\n\n```\n'
  cat "${sums[@]}"
  printf '```\n'
} >"$notes"

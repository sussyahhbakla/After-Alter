#!/bin/bash
# bae.sh <folder>: the newest released BAE for this system into <folder>, on GitHub's computers; prints the program.
set -euo pipefail
mkdir -p "$1"; cd "$1"
if [ "${RUNNER_OS:-}" = Windows ]; then
  gh release download -R "$GITHUB_REPOSITORY" -p 'BAE-*-x86_64-windows.zip' >&2
  unzip -q ./*.zip
  find "$PWD" -name bae.exe | head -1
else
  gh release download -R "$GITHUB_REPOSITORY" -p 'BAE-*-aarch64-macos.dmg' >&2
  hdiutil attach -quiet -nobrowse -mountpoint "$PWD/image" ./*.dmg >&2
  echo "$PWD/image/BAE.app/Contents/MacOS/bae"
fi

#!/usr/bin/env bash
# Builds FormPly3D.exe and the installer FormPly3D-Setup-<Version>.exe.
# Runs under Linux (cross-compiling with MinGW) and under Windows (Git Bash, MSVC or GNU).
# Requirements under Linux:
#   rustup target add x86_64-pc-windows-gnu
#   sudo apt install mingw-w64 nsis
# Option: PROFILE=ci for machines with little memory (without LTO).
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE="${PROFILE:-release}"
TARGET="${TARGET:-x86_64-pc-windows-gnu}"
VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
DIST="dist/windows"

cargo build --profile "$PROFILE" --target "$TARGET" -p formply3d
mkdir -p "$DIST"
OUT="target/$TARGET/$PROFILE/formply3d.exe"
[ "$PROFILE" = "dev" ] && OUT="target/$TARGET/debug/formply3d.exe"
cp "$OUT" "$DIST/FormPly3D.exe"
# Symbole entfernen: deutlich kleinere Datei
if command -v x86_64-w64-mingw32-strip >/dev/null && [[ "$TARGET" == *gnu ]]; then
  x86_64-w64-mingw32-strip "$DIST/FormPly3D.exe"
fi
makensis -V2 -DVERSION="$VERSION" -DDIST="../../$DIST" packaging/windows/formply3d.nsi
ls -lh "$DIST"

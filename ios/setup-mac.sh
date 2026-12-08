#!/bin/bash
# Richtet den Mac einmal für FormPly3D (iPad) ein und baut die App.
#   Im Terminal:  bash ~/Desktop/formply/ios/setup-mac.sh
# Das Skript darf beliebig oft laufen: Was schon da ist, überspringt es.
set -euo pipefail
cd "$(dirname "$0")"
IOS="$(pwd)"
ROOT="$(cd .. && pwd)"
# alles zusätzlich in build.log, damit sich ein Fehler nachlesen lässt
exec > >(tee "$IOS/build.log") 2>&1
step() { printf '\n\033[1;31m== %s\033[0m\n' "$1"; }
export PATH="$HOME/.cargo/bin:$PATH"

step "1/3 Xcode prüfen"
if ! xcodebuild -version >/dev/null 2>&1; then
    echo "Xcode ist nicht ausgewählt. Bitte einmal eingeben (fragt nach deinem Mac-Passwort):"
    echo "  sudo xcode-select -s /Applications/Xcode.app"
    echo "und dann dieses Skript erneut starten."
    exit 1
fi
xcodebuild -version | head -1
if ! xcodebuild -license check >/dev/null 2>&1; then
    echo "Die Xcode-Lizenz muss einmal bestätigt werden (Mac-Passwort):"
    sudo xcodebuild -license accept
fi
xcodebuild -runFirstLaunch >/dev/null 2>&1 || sudo xcodebuild -runFirstLaunch

step "2/3 Rust"
if ! command -v rustup >/dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
fi
cd "$ROOT"
# FormPly3D-Core (fehlt im ZIP-Download von GitHub)
bash scripts/fetch-core.sh
# die Rust-Version aus rust-toolchain.toml, dazu die Ziele iPad und Simulator
rustup toolchain install
rustup target add aarch64-apple-ios x86_64-apple-ios
cargo --version

step "3/3 FormPly3D für das iPad übersetzen und das App-Paket bauen (das erste Mal 30–60 Minuten)"
bash "$IOS/make-ipa.sh"

printf '\n\033[1;32mFertig.\033[0m\n'
echo "• Zum Installieren mit SideStore/AltStore: $IOS/FormPly3D.ipa"
open -R "$IOS/FormPly3D.ipa" 2>/dev/null || true

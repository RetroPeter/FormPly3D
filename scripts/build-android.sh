#!/usr/bin/env bash
# Baut FormPly3D für Android als APK (dist/android/FormPly3D.apk).
# Braucht: Rust mit dem Ziel aarch64-linux-android, cargo-ndk, das Android-NDK (ANDROID_NDK_HOME),
# das Android-SDK (ANDROID_HOME) mit Plattform 35, Java 17 und Gradle (siehe BAUEN-Android.md).
set -euo pipefail
cd "$(dirname "$0")/.."

profile="${1:-release}"
cargo ndk -t arm64-v8a -P 30 -o android/app/src/main/jniLibs build --profile "$profile" -p formply3d-android
# without debug information: Gradle strips only when it finds the NDK itself
"$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip --strip-debug android/app/src/main/jniLibs/arm64-v8a/*.so
(cd android && gradle --no-daemon assembleRelease)

mkdir -p dist/android
cp android/app/build/outputs/apk/release/app-release.apk dist/android/FormPly3D.apk
echo "fertig: dist/android/FormPly3D.apk"

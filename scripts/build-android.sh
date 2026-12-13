#!/usr/bin/env bash
# Builds FormPly3D for Android as an APK (dist/android/FormPly3D.apk).
# Needs: Rust with the target aarch64-linux-android, cargo-ndk, the Android NDK (ANDROID_NDK_HOME),
# the Android SDK (ANDROID_HOME) with platform 35, Java 17 and Gradle (see BAUEN-Android.md).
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

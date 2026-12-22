#!/usr/bin/env bash
# Builds FormPly3D for Android: the APK to install by hand (dist/android/FormPly3D.apk).
# Needs: Rust with the target aarch64-linux-android, cargo-ndk, the Android NDK (ANDROID_NDK_HOME),
# the Android SDK (ANDROID_HOME) with platform 36, Java 17 and Gradle (see BAUEN-Android.md).
set -euo pipefail
cd "$(dirname "$0")/.."

profile="${1:-release}"
# 16 KB memory pages: devices with them (from Android 15 on) load the library only so aligned
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
cargo ndk -t arm64-v8a -P 30 -o android/app/src/main/jniLibs build --profile "$profile" -p formply3d-android
# without debug information: Gradle strips only when it finds the NDK itself
"$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip --strip-debug android/app/src/main/jniLibs/arm64-v8a/*.so
(cd android && gradle --no-daemon assembleRelease)

mkdir -p dist/android
cp android/app/build/outputs/apk/release/app-release.apk dist/android/FormPly3D.apk
echo "fertig: dist/android/FormPly3D.apk"

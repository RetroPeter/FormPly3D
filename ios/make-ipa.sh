#!/bin/bash
# Builds FormPly3D.ipa for SideStore or AltStore (they sign it with your Apple ID when they
# install it). Needs only Xcode's command line tools, no Xcode project:
#   bash ios/make-ipa.sh      →  ios/FormPly3D.ipa
set -euo pipefail
cd "$(dirname "$0")"
IOS="$(pwd)"
ROOT="$(cd .. && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

TARGET=aarch64-apple-ios
MIN_IOS=15.0
# the same numbers as the Xcode project, so both ways of building give one version
VERSION="$(grep -m1 'MARKETING_VERSION' FormPly3D.xcodeproj/project.pbxproj | tr -dc '0-9.')"
BUILD="$(grep -m1 'CURRENT_PROJECT_VERSION' FormPly3D.xcodeproj/project.pbxproj | tr -dc '0-9')"
BUNDLE_ID=de.retropeter.formply3d
SDK="$(xcrun --sdk iphoneos --show-sdk-path)"
SDK_VERSION="$(xcrun --sdk iphoneos --show-sdk-version)"

# Without link-time optimisation and debug lines: on an older Mac LTO takes long, needs much
# disk space and has lost its temporary files ("failed to copy bitcode to object file").
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_DEBUG=false
echo "• FormPly3D (Rust) für das iPad"
cd "$ROOT"
env -u SDKROOT cargo build -p formply3d-ios --release --target "$TARGET"
LIB="$ROOT/target/$TARGET/release/libformply3d_ios.a"

# The system libraries the Rust code needs, as rustc reports them (kept for the next run,
# when nothing is rebuilt and rustc says nothing).
LIBS_FILE="$ROOT/target/$TARGET/release/native-libs.txt"
NOTE="$(env -u SDKROOT cargo rustc -p formply3d-ios --release --target "$TARGET" -- --print native-static-libs 2>&1 | sed -n 's/.*native-static-libs: //p' | tail -1)"
[ -n "$NOTE" ] && echo "$NOTE" > "$LIBS_FILE"
NATIVE=()
if [ -s "$LIBS_FILE" ]; then
    read -r -a NATIVE < "$LIBS_FILE"
fi
for fw in UIKit Metal QuartzCore CoreGraphics CoreFoundation Foundation Security IOKit UniformTypeIdentifiers; do
    NATIVE+=(-framework "$fw")
done
NATIVE+=(-lobjc -liconv -lc++ -lresolv)

echo "• App zusammenbauen"
cd "$IOS"
rm -rf build FormPly3D.ipa
APP="build/Payload/FormPly3D.app"
mkdir -p "$APP"

xcrun --sdk iphoneos clang -arch arm64 -isysroot "$SDK" -miphoneos-version-min="$MIN_IOS" \
    -O2 -fobjc-arc main.m "$LIB" "${NATIVE[@]}" -Wl,-dead_strip -o "$APP/FormPly3D"
xcrun --sdk iphoneos strip -x "$APP/FormPly3D" 2>/dev/null || true

# Info.plist: the values Xcode would fill in, and the ones it adds for the device
cp Info.plist "$APP/Info.plist"
cp PrivacyInfo.xcprivacy "$APP/"
PB=/usr/libexec/PlistBuddy
$PB -c "Set :CFBundleExecutable FormPly3D" -c "Set :CFBundleIdentifier $BUNDLE_ID" \
    -c "Set :CFBundleShortVersionString $VERSION" -c "Set :CFBundleVersion $BUILD" "$APP/Info.plist"
$PB -c "Add :MinimumOSVersion string $MIN_IOS" "$APP/Info.plist"
$PB -c "Add :UIDeviceFamily array" -c "Add :UIDeviceFamily:0 integer 2" "$APP/Info.plist"
$PB -c "Add :CFBundleSupportedPlatforms array" -c "Add :CFBundleSupportedPlatforms:0 string iPhoneOS" "$APP/Info.plist"
$PB -c "Add :DTPlatformName string iphoneos" -c "Add :DTPlatformVersion string $SDK_VERSION" \
    -c "Add :DTSDKName string iphoneos$SDK_VERSION" "$APP/Info.plist"

# the app icon
xcrun actool Assets.xcassets --compile "$APP" --platform iphoneos --minimum-deployment-target "$MIN_IOS" \
    --app-icon AppIcon --target-device ipad --output-partial-info-plist build/icons.plist >/dev/null
$PB -c "Merge build/icons.plist" "$APP/Info.plist"
plutil -convert binary1 "$APP/Info.plist"
printf 'APPL????' > "$APP/PkgInfo"

(cd build && zip -qry ../FormPly3D.ipa Payload)
echo "Fertig: $IOS/FormPly3D.ipa ($(du -h FormPly3D.ipa | cut -f1))"

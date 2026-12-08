#!/bin/bash
# Called by Xcode before it links the app: builds FormPly3D (Rust) for the device or the
# simulator Xcode builds for. The library lands in target/<target>/release, where the
# project's LIBRARY_SEARCH_PATHS look for it.
set -euo pipefail

# Xcode starts scripts with a short PATH: add rustup's and Homebrew's
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

case "${PLATFORM_NAME:-iphoneos}" in
    iphonesimulator)
        if [ "$(uname -m)" = "arm64" ]; then TARGET=aarch64-apple-ios-sim; else TARGET=x86_64-apple-ios; fi ;;
    *)
        TARGET=aarch64-apple-ios ;;
esac

if ! command -v cargo >/dev/null; then
    echo "error: Rust fehlt. Siehe BAUEN-iPad.md (rustup installieren)." >&2
    exit 1
fi
cd "$SRCROOT/.."
bash scripts/fetch-core.sh
# inside the repository, so rustup uses the version from rust-toolchain.toml
if ! rustup target list --installed | grep -qx "$TARGET"; then
    echo "note: Rust-Ziel $TARGET wird installiert …"
    rustup target add "$TARGET"
fi
# Without link-time optimisation and debug lines: on an older Mac LTO takes long, needs much
# disk space and has lost its temporary files ("failed to copy bitcode to object file").
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_DEBUG=false
# Xcode's SDKROOT points at the iPad's SDK; the build scripts of the Rust crates run on the
# Mac and must not link against it. rustc finds the iPad SDK itself (xcrun).
env -u SDKROOT cargo build -p formply3d-ios --release --target "$TARGET"

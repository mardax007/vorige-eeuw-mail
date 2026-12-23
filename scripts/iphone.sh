#!/usr/bin/env bash
# Builds the iPhone app in WSL, without a Mac (docs/iphone.md). Run it from Windows with
# `node scripts/iphone.mjs`; that builds the screens first and can put the app on the phone.
#
# Needs in WSL: Rust with the target aarch64-apple-ios, Swift, and xtool with Apple's SDK.
set -euo pipefail

version="$1"
repo="$(cd "$(dirname "$0")/.." && pwd)"
work="${VEM_IPHONE_DIR:-$HOME/.cache/vem-iphone}"
sdk="$HOME/.swiftpm/swift-sdks/darwin.artifactbundle/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk"
target=aarch64-apple-ios
export PATH="$HOME/.cargo/bin:$HOME/.local/share/swiftly/bin:$HOME/.local/bin:$PATH"

for tool in cargo clang llvm-ar swift xtool; do
  command -v "$tool" > /dev/null || { echo "Not found in WSL: $tool (docs/iphone.md)" >&2; exit 1; }
done
[ -d "$sdk" ] || { echo "Apple's iPhone SDK is missing: run 'xtool setup' in WSL (docs/iphone.md)" >&2; exit 1; }
[ -d "$repo/dist" ] || { echo "The screens are not built: use 'node scripts/iphone.mjs'" >&2; exit 1; }

# 1. The Rust side, as one static library.
export SDKROOT="$sdk"
export IPHONEOS_DEPLOYMENT_TARGET=16.0
export CC_aarch64_apple_ios=clang AR_aarch64_apple_ios=llvm-ar
export CARGO_TARGET_DIR="$work/target"
export VEM_VERSION="$version"
cd "$repo"
TAURI_CONFIG="{\"version\":\"$version\"}" \
  cargo rustc --locked -p vem --lib --release --target "$target" --features tauri/custom-protocol --crate-type staticlib
unset SDKROOT

# 2. The Swift package, with Tauri's own Swift parts from the crates Cargo just used.
app="$work/app"
mkdir -p "$app/plugins" "$app/rust"
rm -rf "$app/Sources" "$app/.tauri" "$app"/plugins/*
cp -r "$repo/iphone/." "$app/"
sed -i "s/@VERSION@/$version/" "$app/Info.plist"
cp "$CARGO_TARGET_DIR/$target/release/libvem_lib.a" "$app/rust/"

crate_dir() {
  cargo metadata --locked --format-version 1 --filter-platform "$target" --manifest-path "$repo/Cargo.toml" \
    | python3 -c 'import json, os, sys
name = sys.argv[1]
print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"] == name))' "$1"
}
mkdir -p "$app/.tauri" "$app/plugins/.tauri"
cp -r "$(crate_dir tauri)/mobile/ios-api" "$app/.tauri/tauri-api"
ln -sfn "$app/.tauri/tauri-api" "$app/plugins/.tauri/tauri-api"
for plugin in barcode-scanner dialog notification opener; do
  cp -r "$(crate_dir "tauri-plugin-$plugin")/ios" "$app/plugins/tauri-plugin-$plugin"
  # One and the same Tauri package for all of them, by one path.
  sed -i 's#\.\./\.tauri/tauri-api#../../.tauri/tauri-api#' "$app/plugins/tauri-plugin-$plugin/Package.swift"
done
rm -rf "$app/plugins/.tauri"
# The plugin (2.8.1) remembers its notifications only while the app runs, and stops the whole app on a
# tap on an older one. Without the two details it asks for, such a tap just opens the app.
handler="$app/plugins/tauri-plugin-notification/Sources/NotificationHandler.swift"
sed -i -e 's/notificationsMap\[request\.identifier\]!/notificationsMap[request.identifier]/' \
  -e 's/notificationRequest\.sound/notificationRequest?.sound/' \
  -e 's/notificationRequest\.attachments/notificationRequest?.attachments/' "$handler"
if grep -q 'identifier\]!' "$handler" || ! grep -q 'notificationRequest?\.sound' "$handler"; then
  echo "The notification plugin changed: look at the patch in scripts/iphone.sh" >&2
  exit 1
fi

# 3. The app itself.
cd "$app"
VEM_RUST_LIB_DIR="$app/rust" xtool dev build -c release --ipa
mkdir -p "$repo/target/iphone"
cp "$app/xtool/VemMail.ipa" "$repo/target/iphone/vorige-eeuw-mail.ipa"
echo "Ready: target/iphone/vorige-eeuw-mail.ipa"

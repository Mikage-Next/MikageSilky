#!/usr/bin/env bash
# Builds the iOS app as an unsigned IPA, for signing on install (AltStore,
# Sideloadly, a developer account's own signing) or for TrollStore.
#
#   tools/mobile/ios.sh [out.ipa]     # default: target/mobile/silky-player.ipa
#
# Needs macOS with Xcode and the Rust target aarch64-apple-ios.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
res="$root/crates/silky-mobile/ios"
out="${1:-$root/target/mobile/silky-player.ipa}"
work="$root/target/mobile/ios"
target=aarch64-apple-ios

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
build="${IOS_BUILD_NUMBER:-1}"

cd "$root"
export IPHONEOS_DEPLOYMENT_TARGET=15.0
SDKROOT="$(xcrun --sdk iphoneos --show-sdk-path)" \
    cargo build -p silky-mobile --bin silky-mobile --release --locked --target "$target"

rm -rf "$work"
bundle="$work/Payload/SilkyPlayer.app"
mkdir -p "$bundle" "$(dirname "$out")"
cp "target/$target/release/silky-mobile" "$bundle/SilkyPlayer"
strip -x "$bundle/SilkyPlayer"
sed -e "s/@VERSION@/$version/" -e "s/@BUILD@/$build/" "$res/Info.plist" > "$bundle/Info.plist"
plutil -convert binary1 "$bundle/Info.plist"
cp "$res"/AppIcon*.png "$bundle/"
printf 'APPL????' > "$bundle/PkgInfo"
# An ad-hoc signature: enough for TrollStore; other installers sign again.
codesign --force --sign - --timestamp=none "$bundle"

rm -f "$out"
out="$(cd "$(dirname "$out")" && pwd)/$(basename "$out")"
(cd "$work" && zip -q -r -y "$out" Payload)
echo "built $out"

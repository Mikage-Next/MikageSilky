#!/usr/bin/env bash
# Runs the app in the iOS simulator, an iPhone and an iPad, and takes a
# picture of its first page every few seconds while it turns on its side and
# back, and one more in Chinese.
#
#   tools/mobile/ios-sim.sh [folder]     # default: target/mobile/screens
#
# Needs a Mac with Xcode, a simulator runtime and the Rust target
# aarch64-apple-ios-sim.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:-target/mobile/screens}"
target=aarch64-apple-ios-sim
id=moe.cheney233.silkyrs
# Seconds between turns.
turn=20

cd "$root"
mkdir -p "$out"
export IPHONEOS_DEPLOYMENT_TARGET=15.0
SDKROOT="$(xcrun --sdk iphonesimulator --show-sdk-path)" \
    cargo build -p silky-mobile --bin silky-mobile --locked --target "$target"

bundle="$root/target/mobile/sim/SilkyPlayer.app"
rm -rf "$bundle"
mkdir -p "$bundle"
cp "target/$target/debug/silky-mobile" "$bundle/SilkyPlayer"
sed -e "s/@VERSION@/0/" -e "s/@BUILD@/1/" -e "s/iPhoneOS</iPhoneSimulator</" \
    crates/silky-mobile/ios/Info.plist > "$bundle/Info.plist"
cp crates/silky-mobile/ios/AppIcon*.png "$bundle/"
codesign --force --sign - --timestamp=none "$bundle"

for kind in iPhone iPad; do
    device="$(xcrun simctl list devices available |
        sed -n "s/^ *$kind.*(\([0-9A-F-]\{36\}\)).*/\1/p" | head -1)"
    [ -n "$device" ] || { echo "no $kind simulator"; exit 1; }
    xcrun simctl list devices | grep "$device"
    xcrun simctl bootstatus "$device" -b
    xcrun simctl install "$device" "$bundle"
    SIMCTL_CHILD_SILKY_UI_TURN=$turn xcrun simctl launch \
        --stdout="$root/$out/$kind.log" --stderr="$root/$out/$kind.err" "$device" "$id"
    # The app's start takes a while and differs, so the turns are not timed.
    SECONDS=0
    while [ $SECONDS -lt $((turn * 4)) ]; do
        xcrun simctl io "$device" screenshot \
            "$out/$kind-$(printf %03d $SECONDS).png"
        sleep 8
    done
    xcrun simctl terminate "$device" "$id"
    xcrun simctl launch --stderr="$root/$out/$kind-zh.err" "$device" "$id" \
        -AppleLanguages "(zh-Hans)"
    sleep 25
    xcrun simctl io "$device" screenshot "$out/$kind-zh.png"
    xcrun simctl shutdown "$device"
done

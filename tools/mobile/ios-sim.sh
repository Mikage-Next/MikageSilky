#!/usr/bin/env bash
# Runs the app in the iOS simulator, an iPhone and an iPad, and takes pictures
# of its first page upright, turned on its side and turned back.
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
# Seconds between turns: the app gets this long to start and to settle.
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
    sleep $((turn * 3 / 4))
    for shot in 1-upright 2-side 3-back; do
        xcrun simctl io "$device" screenshot "$out/$kind-$shot.png"
        sleep $((turn - 1))
    done
    xcrun simctl shutdown "$device"
done

#!/usr/bin/env bash
# Builds the Android app (an APK for arm64 phones and tablets).
#
#   tools/mobile/android.sh [out.apk]     # default: target/mobile/silky-player.apk
#
# Needs: the Rust target aarch64-linux-android, cargo-ndk, and an Android
# SDK with build-tools and a platform (ANDROID_HOME, or ANDROID_SDK_ROOT),
# plus its NDK (ANDROID_NDK_HOME), and a JDK, 11 or later (JAVA_HOME, or
# javac on PATH), which also has the keytool used when no key is given.
#
# Signing, from the environment:
#   ANDROID_KEYSTORE          a keystore file (or ANDROID_KEYSTORE_BASE64, its
#                             contents in base64)
#   ANDROID_KEYSTORE_PASSWORD its password
#   ANDROID_KEY_ALIAS         the key (default: silky)
#   ANDROID_KEY_PASSWORD      the key's password (default: the keystore's)
# ANDROID_ABIS picks the ABIs (default arm64-v8a; x86_64 for an emulator).
# Without a keystore the APK is signed with a new throwaway key, so it can't
# be installed over a build signed with another key.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
app="$root/crates/silky-mobile/android"
out="${1:-$root/target/mobile/silky-player.apk}"
work="$root/target/mobile/android"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
[ -n "$sdk" ] || { echo "set ANDROID_HOME to the Android SDK" >&2; exit 1; }
[ -n "${ANDROID_NDK_HOME:-}" ] || { echo "set ANDROID_NDK_HOME to the NDK" >&2; exit 1; }

# d8, apksigner and keytool take java from PATH.
[ -z "${JAVA_HOME:-}" ] || export PATH="$JAVA_HOME/bin:$PATH"
command -v javac >/dev/null || { echo "set JAVA_HOME to a JDK" >&2; exit 1; }

tools="$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)"
platform="$(ls -d "$sdk"/platforms/android-* | sort -V | tail -1)"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
IFS=. read -r major minor patch <<<"${version%%-*}"
code=$((major * 10000 + minor * 100 + patch))
code="${ANDROID_VERSION_CODE:-$code}"

rm -rf "$work"
mkdir -p "$work/apk/lib" "$(dirname "$out")"

cd "$root"
abis=()
for abi in ${ANDROID_ABIS:-arm64-v8a}; do abis+=(-t "$abi"); done
cargo ndk "${abis[@]}" -P 26 -o "$work/apk/lib" build -p silky-mobile --lib --release --locked

mkdir -p "$work/classes" "$work/dex"
find "$app/java" -name '*.java' -print0 |
    xargs -0 javac -source 11 -target 11 -Xlint:-options -encoding utf-8 \
        -classpath "$platform/android.jar" -d "$work/classes"
find "$work/classes" -name '*.class' -print0 |
    xargs -0 "$tools/d8" --release --min-api 26 --lib "$platform/android.jar" --output "$work/dex"

"$tools/aapt2" compile --dir "$app/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/unaligned.apk" -I "$platform/android.jar" \
    --manifest "$app/AndroidManifest.xml" \
    --version-code "$code" --version-name "$version" \
    "$work/res.zip"
(cd "$work/apk" && zip -q -r "$work/unaligned.apk" lib)
(cd "$work/dex" && zip -q "$work/unaligned.apk" classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/unaligned.apk" "$work/aligned.apk"

ks="${ANDROID_KEYSTORE:-}"
pass="${ANDROID_KEYSTORE_PASSWORD:-}"
alias="${ANDROID_KEY_ALIAS:-silky}"
if [ -z "$ks" ] && [ -n "${ANDROID_KEYSTORE_BASE64:-}" ]; then
    ks="$work/release.keystore"
    printf '%s' "$ANDROID_KEYSTORE_BASE64" | base64 -d > "$ks"
fi
if [ -z "$ks" ]; then
    echo "no keystore given: signing with a throwaway key" >&2
    ks="$work/throwaway.keystore"
    pass="throwaway"
    keytool -genkeypair -keystore "$ks" -storepass "$pass" -alias "$alias" \
        -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=silky-rs" >/dev/null 2>&1
fi
"$tools/apksigner" sign --ks "$ks" --ks-pass "pass:$pass" --ks-key-alias "$alias" \
    --key-pass "pass:${ANDROID_KEY_PASSWORD:-$pass}" --v4-signing-enabled false --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify "$out"
echo "built $out"

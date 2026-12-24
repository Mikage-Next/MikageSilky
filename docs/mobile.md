# Android and iOS

English | [简体中文](mobile.zh-CN.md)

`silky-mobile` is the player for phones and tablets: a list of the games in the app's folder, and the same player as on the desktop once one is picked. Builds come with each [release](https://github.com/itsCheney/silky-rs/releases).

## Installing

- **Android** (8.0 or newer, arm64): install `silky-player-<version>-android-arm64.apk`.
- **iOS and iPadOS** (15 or newer): `silky-player-<version>-ios-unsigned.ipa` is not signed for the App Store. Install it with AltStore, Sideloadly or your own developer account, which sign it on the way; TrollStore takes it as it is.

## Adding games

Copy each game's folder (the one with `Patch.xml` or its `.arc` files) into the app's folder:

| | App folder |
| --- | --- |
| Android | `Android/data/moe.cheney233.silkyrs/files` on the device's storage (over USB from a computer, or a file manager that can open `Android/data`) |
| iOS | Files > On My iPhone (or iPad) > Silky Player, or Finder or iTunes file sharing from a computer |

A disc image (`.iso`) of the package works as well, as it is. The list shows every folder and image there that opens as a game, and looks again each time the app comes back to it. Picking a game with several text languages asks which one.

Inside the app folder:

- `saves/<game folder>`: the saves of each game (for an image, its name without `.iso`).
- `fonts/`: font files (`.ttf`, `.ttc`, `.otf`) used for the text before the system's. Without them the player takes Noto Sans CJK or Droid Sans Fallback on Android, and Hiragino or PingFang on iOS.

## Touch

| Touch | Same as |
| --- | --- |
| Tap | Left click |
| Drag | Moving the mouse with the button down (sliders) |
| A second finger while one is down | Right click (hides the message window, or closes a screen) |
| Back (Android) | Right click |

On the game list a drag scrolls and Back leaves the language choice. When a game ends or stops with an error, the app goes back to the list and shows the error there.

## Gaps

- No on-screen keyboard: name entry keeps its default name, and there is no paste.
- No mouse wheel, so the backlog opens only from the game's own button where it has one.
- Movies in ASF files (先輩が私の妄想にドージンする) are skipped, as in builds without the `ffmpeg` feature.
- Tried in an Android emulator (game list, a game's title and story, leaving and coming back) and on the desktop with a mouse, not yet on phones or on iOS.

## Building

The app is the `silky-mobile` crate: a shared library for Android's NativeActivity, and a binary for iOS. On a desktop, `cargo run -p silky-mobile -- <folder>` shows the game list for a folder.

```sh
tools/mobile/android.sh    # target/mobile/silky-player.apk
tools/mobile/ios.sh        # target/mobile/silky-player.ipa (macOS with Xcode)
```

`android.sh` needs the Rust target `aarch64-linux-android`, `cargo-ndk`, an Android SDK with build-tools and a platform (`ANDROID_HOME`) and its NDK (`ANDROID_NDK_HOME`). It signs with the keystore in `ANDROID_KEYSTORE` (or `ANDROID_KEYSTORE_BASE64`), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` (default `silky`) and `ANDROID_KEY_PASSWORD`; `ANDROID_ABIS` picks the ABIs (default `arm64-v8a`, add `x86_64` for an emulator). Without a keystore it makes a throwaway key, and that APK can't be installed over one signed with another key. `ios.sh` needs the target `aarch64-apple-ios` and signs ad hoc only.

The [release workflow](../.github/workflows/release.yml) runs both, together with the desktop builds, when a `v*` tag is pushed (or when run by hand with a tag), and opens a draft release with the files. It reads the same keystore settings from the repository's secrets.

# Android and iOS

English | [简体中文](mobile.zh-CN.md)

`silky-mobile` is the player for phones and tablets: a library of your games, and the same player as on the desktop once one is picked. The app itself speaks English and Simplified Chinese. Builds come with each [release](https://github.com/itsCheney/silky-rs/releases).

## Installing

- **Android** (8.0 or newer, arm64): install `silky-player-<version>-android-arm64.apk`.
- **iOS and iPadOS** (15 or newer): `silky-player-<version>-ios-unsigned.ipa` is not signed for the App Store. Install it with AltStore, Sideloadly or your own developer account, which sign it on the way; TrollStore takes it as it is.

## Adding games

**Add games** in the app opens the system's file picker: pick a game's folder (the one with `Patch.xml` or its `.arc` files) or a disc image (`.iso`) of the package. The app copies it into its own folder, so that needs the space once more, and the original can go afterwards. Copying goes on while you look at other pages, but not with the app closed. Android's picker takes folders and files apart, so there are two buttons.

Copying from a computer works as well. Put the folder or the image, as it is, into the app's folder:

| | App folder |
| --- | --- |
| Android | `Android/data/moe.cheney233.silkyrs/files` on the device's storage (over USB, or a file manager that can open `Android/data`) |
| iOS | Files > On My iPhone (or iPad) > Silky Player, or Finder or iTunes file sharing from a computer |

The app looks there again each time it comes back to the front.

Inside the app folder:

- `saves/<game folder>`: the saves of each game (for an image, its name without `.iso`). Removing a game in the app leaves them.
- `fonts/`: font files (`.ttf`, `.ttc`, `.otf`) used for the text before the system's. Without them the player takes Noto Sans CJK or Droid Sans Fallback on Android, and Hiragino or PingFang on iOS. The settings can pick one of them.
- `settings.json`: the app's settings.

## Playing

The library shows the game played last on top, with the picture of its newest save; **Continue** loads that save. The other games are below. A game's page has its title menu, its saves, the text language where there are several, and removes the game.

A game plays sideways; on an iPad, either way up. The screen of a phone is wider than the picture, and four buttons stand in the black bar beside it, away from the camera (below the picture on tablets):

| Button | Same as |
| --- | --- |
| Menu | The app's menu: the title menu, the keyboard at a name entry, leaving the game |
| Back | Right click (hides the message window, or closes a screen) |
| Log | Mouse wheel up (opens the backlog) |
| Skip, held | Ctrl held |

And on the picture:

| Touch | Same as |
| --- | --- |
| Tap | Left click |
| Drag | Moving the mouse with the button down (sliders) |
| Two-finger tap | Right click |
| Swipe down | Mouse wheel up |
| Back (Android) | Right click |

The settings put the buttons on the other side or hide them (a three-finger tap then opens the menu), and turn the two gestures off. At a name entry the app asks for the name in a dialog, with the phone's own keyboard.

When a game stops with an error, a page shows what happened, with a button that copies it for a report.

## Gaps

- Movies in ASF files (先輩が私の妄想にドージンする) are skipped, as in builds without the `ffmpeg` feature.
- Tried in an Android emulator (picking and copying a game, the library, a game's title and story, saving, the menu, going to the home screen and back) and on the desktop with a mouse. On iOS only the first page is looked at, in the simulator; games there are not tried yet.

## Building

The app is the `silky-mobile` crate: a shared library for Android's NativeActivity, and a binary for iOS. On a desktop, `cargo run -p silky-mobile -- <folder>` shows the app for a folder, and `SILKY_UI_SIZE=390x844` gives it a phone's shape (in points; `SILKY_UI_INSETS=47,0,47,21` leaves room for a camera).

```sh
tools/mobile/android.sh    # target/mobile/silky-player.apk
tools/mobile/ios.sh        # target/mobile/silky-player.ipa (macOS with Xcode)
tools/mobile/ios-sim.sh    # pictures from the iOS simulator in target/mobile/screens
```

The last one starts the app on an iPhone and an iPad simulator and takes pictures while it turns on its side and back, and one in Chinese. The "iOS screens" workflow does the same after a change to the app and keeps the pictures.

`android.sh` needs the Rust target `aarch64-linux-android`, `cargo-ndk`, an Android SDK with build-tools and a platform (`ANDROID_HOME`), its NDK (`ANDROID_NDK_HOME`) and a JDK, 11 or newer, for the small Java part that opens the file picker and the name dialog. It signs with the keystore in `ANDROID_KEYSTORE` (or `ANDROID_KEYSTORE_BASE64`), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` (default `silky`) and `ANDROID_KEY_PASSWORD`; `ANDROID_ABIS` picks the ABIs (default `arm64-v8a`, add `x86_64` for an emulator). Without a keystore it makes a throwaway key, and that APK can't be installed over one signed with another key. `ios.sh` needs the target `aarch64-apple-ios` and signs ad hoc only.

The [release workflow](../.github/workflows/release.yml) runs both, together with the desktop builds, when a `v*` tag is pushed (or when run by hand with a tag), and opens a draft release with the files. It reads the same keystore settings from the repository's secrets.

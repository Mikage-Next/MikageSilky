# silky-rs

[![CI](https://github.com/itsCheney/silky-rs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/itsCheney/silky-rs/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/itsCheney/silky-rs)](https://github.com/itsCheney/silky-rs/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

**English** | [简体中文](README.zh-CN.md)

This is MikageSilky, the fork of [silky-rs](https://github.com/itsCheney/silky-rs) used by Mikage. On top of upstream it reads fan translation folders (`kimaten2_chs`: GBK scripts and redrawn name plates, chosen as a language), plays E-mote with MikageMotion, and adds `crates/mikage-silky`, the C interface for the iOS app; the `mikage` branch follows upstream `main`.

A cross-platform reimplementation, in Rust, of the Silky's engine (the "Silky Engine" used by SILKY'S PLUS and elf titles from 2014 on).

**Status:** work in progress. Twelve games run, some more completely than others; see [docs/games.md](docs/games.md). Other Silky Engine games are untested.

## Screenshots

<table>
  <tr><th colspan="2">ふゆから、くるる。</th></tr>
  <tr><td><img src="docs/screenshots/fuyukuru-title.webp" width="400" alt="Title screen (English)"></td><td><img src="docs/screenshots/fuyukuru-scene.webp" width="400" alt="A line of the story (English)"></td></tr>
  <tr><td align="center">Title screen (English)</td><td align="center">A line of the story (English)</td></tr>
  <tr><th colspan="2">バタフライシーカー</th></tr>
  <tr><td><img src="docs/screenshots/butterflyseeker-title.webp" width="400" alt="Title screen"></td><td><img src="docs/screenshots/butterflyseeker-scene.webp" width="400" alt="Two characters and text"></td></tr>
  <tr><td align="center">Title screen</td><td align="center">Two characters and text</td></tr>
  <tr><th colspan="2">言の葉舞い散る夏の風鈴</th></tr>
  <tr><td><img src="docs/screenshots/kotonatsu-title.webp" width="400" alt="Title screen"></td><td><img src="docs/screenshots/kotonatsu-scene.webp" width="400" alt="Message window and button ring"></td></tr>
  <tr><td align="center">Title screen</td><td align="center">Message window and button ring</td></tr>
  <tr><th colspan="2">景の海のアペイリア</th></tr>
  <tr><td><img src="docs/screenshots/apeiria-title.webp" width="400" alt="Title screen"></td><td><img src="docs/screenshots/apeiria-mail.webp" width="400" alt="The αMAIL screen"></td></tr>
  <tr><td align="center">Title screen</td><td align="center">The αMAIL screen</td></tr>
</table>

The games belong to their makers and are not part of this repository.

## Play

You need your own copy of the game. Get silky-rs from the [releases](https://github.com/itsCheney/silky-rs/releases).

- **Windows, macOS, Linux:** run `silky-player <game folder>`. A disc image (`.iso`) opens directly too. `--lang zh-hans` picks Simplified Chinese where the game has it.
- **Android 8.0+ (arm64):** install the APK and add your game in the app.
- **iOS and iPadOS 15+:** the IPA is unsigned; install it with AltStore, Sideloadly, TrollStore or your own developer account.

The mobile apps have not been tried on real devices yet; see [docs/mobile.md](docs/mobile.md).

| Key | Action |
| --- | --- |
| Click, Enter, Space | Go on |
| Hold Ctrl | Skip |
| Right click | Hide the message window, or close a screen |
| Mouse wheel up | Backlog |
| Escape | Close a screen or end a movie |

## Build

Rust 1.88 or newer. Linux also needs the ALSA headers (`libasound2-dev`).

```sh
git clone --recursive https://github.com/itsCheney/silky-rs
cd silky-rs
cargo run --release -p silky-player -- <game folder>
```

Run `cargo test --workspace` before committing.

## Docs

- [Games](docs/games.md), [running](docs/running.md), [Android and iOS](docs/mobile.md)
- [Engine](docs/engine.md), [engine builds](docs/builds/README.md), [game commands](docs/game-commands.md)
- [Adding a game](docs/adding-a-game.md), [command line tools](docs/cli.md), [traces](docs/trace.md)

## Rules

- Game data never goes into the repository: no scripts, sound, programs or dumps, and no pictures other than the screenshots in `docs/screenshots/`. Tests use small files built in code.
- The runtime never runs the game's program. It only reads it as data, for the few games that keep text or tables there. Copy protection is out of scope.
- Unknown opcodes and engine functions are reported with their arguments, never treated as success.

## Credits and licence

The archive, LZSS, AKB and VSD layouts follow [GARbro](https://github.com/morkt/GARbro) (MIT). The script opcode table started from TesterTesterov's [mesScriptAsseAndDisassembler](https://github.com/TesterTesterov/mesScriptAsseAndDisassembler). See [THIRD_PARTY.md](THIRD_PARTY.md).

GPL-3.0-or-later. See [LICENSE](LICENSE). E-mote is played by [MikageMotion](https://github.com/Mikage-Next/MikageMotion), also GPL-3.0-or-later. `crates/silky-runtime/src/emote/draws.rs` (adapted from [siglus_rs](https://github.com/xmoezzz/siglus_rs)) is MPL-2.0.

The licence gives no rights to the original games, their programs, pictures, sound or scripts.

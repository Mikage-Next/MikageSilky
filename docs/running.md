# Running

English | [简体中文](running.zh-CN.md)

## Building

Rust 1.88 or newer. The E-mote player is a submodule, so clone with `--recursive` or fetch it first.

```sh
git submodule update --init
cargo build --release
cargo test --workspace
```

The binaries land in `target/release`. CI builds Windows binaries on each push (the `silky-rs-windows` artifact); tagged releases carry builds for every platform. The Android and iOS apps are in [mobile.md](mobile.md).

### Movies in ASF files (optional)

先輩が私の妄想にドージンする keeps its movies in ASF files (VC-1 video, WMA Pro sound), which the built-in MPEG-1 decoder cannot read. The `ffmpeg` feature of `silky-runtime` (passed through by `silky-player` and `silky-run`) decodes them with a trimmed, LGPL-only FFmpeg linked statically. It is off by default; without it the build is unchanged and those movies are skipped.

```sh
tools/ffmpeg/build.sh                            # fetches FFmpeg n7.1 and installs into target/ffmpeg
cargo build --release --features silky-player/ffmpeg,silky-run/ffmpeg
```

`tools/ffmpeg/build.sh [prefix]` needs git, make and a C compiler (nasm is used when found); `FFMPEG_SRC=<dir>` builds an existing source tree instead of fetching one. The cargo build looks for the libraries in `target/ffmpeg`, or in `SILKY_FFMPEG_DIR`, and stops with a message naming the script when they are missing. The libraries are about 23 MB in all.

## silky-player

```sh
silky-player <game folder>                 # the game's first language
silky-player <game folder> --lang zh-hans  # Simplified Chinese (or 1)
silky-player <game folder> --font msyh.ttc --font arial.ttf
```

Saves go to `%APPDATA%\silky-rs\<game folder name>` on Windows (`~/Library/Application Support/silky-rs/...` on macOS, `$XDG_DATA_HOME/silky-rs/...` or `~/.local/share/silky-rs/...` elsewhere); `--saves <folder>` picks another. Without `--font` the player looks for the fonts the game names (Arial, Microsoft YaHei, Microsoft JhengHei or MS Gothic, by language, in the Windows fonts folder), then common fonts on macOS and Linux. Left click, Enter or Space goes on; held Ctrl hurries the text on, unread text too; right click hides the message window (the settings can change that); the wheel up opens the backlog; Escape closes a screen or ends a movie. なないろリンカネーション has the original's window menu (on the window on Windows, on the menu bar on macOS, none on Linux) and window title, and its close button asks before quitting; see [its page](games/nanairo.md#window-menu-window-title-and-close-button). Where the original lets the arrow keys move the pointer between buttons and Enter click, so does the player; in 同級生 they also walk the hero on the map (faster with Shift or Ctrl). The player composes frames on the GPU through wgpu (Metal, Vulkan, D3D12): the runtime records what each frame draws and `silky_runtime::compose` draws it at window size, keeping pictures, glyphs and E-mote models on the GPU. `--software` (or a machine without a usable GPU) draws frames in software instead. `--trace <file>` writes the engine calls of the session to a trace file when the window closes (see [trace.md](trace.md)).

## Disc images

```sh
silky-player game.iso
```

The package discs carry the game ready made in a folder (`image`) next to the installer, so an image of the disc plays without installing it. The game is the first folder in the image, going down level by level, that holds `Patch.xml`, `FileInfo.xml` or `Script.arc`. Images are read as ISO 9660 (with Joliet names) or UDF, with 2048-byte sectors; `.mdf`, `.bin` and compressed images are not. Saves go to a folder named after the image, without its extension.

An update that came later is not in the image. To play the updated game, unpack the image with `silky-tool disc` and copy the update's files into the game's folder.

## Embedding

`silky-runtime::Session` holds a running game (interpreter, runtime, renderer, interface) and takes pointer, key and clock input; the desktop player and future embeddings only forward input and show its frames.

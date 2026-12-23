# What the Mikage fork adds

This is a fork of silky-rs (branch `mikage`). It keeps upstream's files as
they are, so upstream can be merged again; everything below is added beside
them.

## Fan translation folders

A folder next to the game's archives, named like `kimaten2_chs`, with
scripts and images of a fan translation, is read in place of the game's own
files and offered as a language (Simplified Chinese for `_chs`, Traditional
for `_cht`). Pass `--lang zh-hans` to the player or the runner, or
`SILKY_LANGUAGE_SIMPLIFIED_CHINESE` to the C interface.

## E-mote

E-mote characters are drawn by
[MikageMotion](https://github.com/Mikage-Next/MikageMotion), which Cargo
fetches; silky-rs uses Eluna. The model's pose is worked out on the CPU, its
meshes are bent on the GPU. To take a newer MikageMotion, change `rev` in the
root `Cargo.toml`.

## mikage-silky (C interface)

`crates/mikage-silky` (library `mikage_silky`) is a C interface that lets the Mikage iOS app run a game
into a view whose layer is a CAMetalLayer, and pull its sound. The header is
`platform/ios/include/silky_mobile.h`. Library code is in `session.rs`
(shared with the runner), `gpu.rs` (wgpu presentation), `input.rs`,
`audio.rs` and `log.rs`. The few engine helpers it needs (button-bar
commands, which buttons are usable) are in `crates/silky-runtime/src/mikage.rs`.

The app links seven engines into one library, so this fork draws with wgpu
30.0.2 (silky-rs: 25), with MikageMotion's `wgpu-30` feature, and
`mikage-silky` builds as an `rlib`. For a library of its own:

    cargo rustc -p mikage-silky --release --target aarch64-apple-ios --crate-type staticlib

## Headless runner

`silky-mobile-run` drives the same session code without a window, with
scripted input, and saves PNG frames. It is how the interface is checked
without a device.

    cargo build -p mikage-silky --features runner --release
    target/release/silky-mobile-run <game folder> --font <font file> \
        [--lang ja|zh-hans|zh-hant|en] [--saves DIR] [--height H] \
        [--tap X,Y@MS]... [--key VK@MS]... [--cmd N@MS]... \
        [--shot PATH@MS]... [--end MS]

Times are game milliseconds (the clock runs in 16 ms steps), taps are in game
pixels, keys are Windows virtual-key codes (`0x0D`), commands are the
`SILKY_COMMAND_*` numbers. It prints the languages, each change of state and
of the control bits, and any error. Frames come from the GPU compositor when
there is an adapter, else from the software canvas.

## Movies in ASF files

The `ffmpeg` feature (先輩が私の妄想にドージンする's movies) links the app's
shared `FFmpeg.framework` when `SILKY_FFMPEG_FRAMEWORK` names it (its
`Headers/` are used for the shim); without it, upstream's static libraries
are used as before.

## Upstream workflows

`.github/workflows` is removed on this branch so pushes here don't run
upstream's desktop CI; the app's iOS CI builds the fork.

The crate was `crates/silky-mobile` until 2026-12-16, when upstream silky-rs
added its own `silky-mobile` (a standalone Android/iOS app). Upstream's crate
is kept as it is; the Mikage app builds only `mikage-silky`.

# バタフライシーカー

English | [简体中文](butterflyseeker.zh-CN.md)

Japanese build 2018 (Butterfly Seeker, Silky's Plus A5和牛). The runtime knows the game by `ButterflySeeker.exe` in its folder. Engine profile: [engine-2017](../builds/engine-2017.md). Its own `Game` commands: [game-commands.md](../game-commands.md#バタフライシーカー).

## Builds

Both are linked with Visual Studio 2013 (linker 12.0) and have the engine-2017 profile in `crates/silky-format/src/engine.rs`.

| Version | Linked (UTC) | Size | SHA-256 | Notes |
| --- | --- | --- | --- | --- |
| 1.0.1.0 | 2018-03-27 03:54:10 | 2,535,424 | `4eb6b44c84917f37e7e50bf1892ff71b5d91213d8a108bc1851e49929786790a` | The official update. The build tested |
| 1.0.2.0 | 2018-04-23 10:30:16 | 2,954,240 | `455c7ae5f9e335d1e7b27ccba1f55c05f701fc7fe6cfb8919c8d0c048e080956` | The purchaser bonus scenario patch: adds `Script2.arc` and `layer3.arc`. Listed, not run yet |

The addresses below are those of 1.0.1.0.

## Folder

The archives next to the program: `Script.arc` (with `LIBLARY.LIB`), `data.arc`, `layer.arc` and `layer2.arc`, `effect.arc`, `movie.arc`, `music.arc` and `voice.arc`. `FileInfo.xml` lists them. `data.arc` holds 22 `.AREA` layouts (backlog, config, CG, scene, sound and ending modes, save and load, title, tutorial, fill-in-the-blank and search select among them), 25 `.BIN` files and 311 `.VO` files.

## What works

Headless, `silky-run snap` plays the title screen, the opening movie and the story through chapter 1: backgrounds, event pictures, standing characters, portraits, name plates and text. It gets through the two search select screens of `S01-19.MES` (about message line 4270) and stops at the fill-in-the-blank puzzle after them (`Game.21.1` is not carried out). On a search select screen `snap` answers as a player who knows the answer: it picks the options the script's answer key marks and presses OK, and saves the screen as `searchNa.png` (as it comes up) and `searchNb.png` (with the answer picked) for the first three.

Carried out:

- Portrait (`Game.10` subs 6, 7, 9, 11, 14), speaker name by name (11), pictures (12 subs 0, 1, 2, 3, 11), characters (13: 0 loads through `LIBLARY.LIB`, 1 face, 2 apply, 3 remove, 4 remove all), title menu (110) and the extras (30 to 32), through the common set.
- 10.4 and 10.5 (scene skip point, setting off): nothing to do.
- 12.10 and 12.12: picture names for the CG mode only. They are counted as seen and nothing is drawn.
- 14: auto save point.
- 993.1: stops the shake.
- 1001: reads a value and drops it.
- 1005: zoom and white flash, as in 景の海のアペイリア.
- 1006.11: clears a list.
- 20 (search select screens, `CSerchSelect` and `CSerchSelect2` alike): `20.1` and `20.4` show the question in its black bar and the options the script registered itself (`Select.0(-1)` clears the list first), as bubbles from `reasonA_p.akb`, with the buttons 確定, 解決 and skip, over the scene. The player picks as many options as the answer key in bytes 0 to 5 holds (picks already made are kept from bytes 10 to 15), and 確定 works only with exactly that many. The call returns 1 for the right picks, 0 for wrong ones (bytes 10 to 15 mark the right picks, bytes 20 to 25 the wrong ones, and G[3] keeps the option count of the first try), 1 for 解決 at once, 2 for skip. Sounds `ses_007.wav` and `ses_008.wav` on effect channel 4. Mouse hover and click and Enter work; Esc and the right button do nothing. In `silky-player`, not checked against the original: the position of the bubbles (two columns of three), the fade-in over 15 frames and the click sound are not done, the six system buttons are not drawn, and skip never works because the flag byte that enables it is not known.
- 1007.0, 1007.1: pictures timed by the voice line (`.vo` files, laid out as in 景の海のアペイリア).
- 10008: redraw. Nothing to do, the runtime draws every frame.

Not measured yet: the position of the message text (it uses the default layout), the position of the portrait and the title menu buttons. Nothing has been checked under Wine.

## Not done yet

- 12.13 (CG seen bit) and 12.14 (a difference picture with four ints, whose meaning is not known).
- 16 (animated background overlay), 17 (search view), 18 (monitor overlay), 19 (picture centred, with zoom), 24 (picture on layer 6) and 25 (tutorial screen n).
- 21 (fill-in-the-blank puzzle), 22 (a modal screen, three ints) and 23 (case allocation puzzle).
- 33 (ending mode) and 990 (staff roll).
- 1002 (screen effect: sub 1 with three ints, sub 2), 1003 and 1010 (writes a zero-filled file).
- Engine calls the runtime does not carry out for this game yet: `BackLog.0` to `BackLog.2`, `Save.4` to `Save.6`, `Ui.2` to `Ui.4`, `MesWnd.1`, `Font.0`, `Font.1`, `OneMes.0` and `OneMes.2`.
- Build 1.0.2.0 has not been run.

## Engine

The engine calls match [engine-2017](../builds/engine-2017.md) call by call, with the three differences listed there: `Save.8`, `Sprite.12` and the size of layer 5. A trace probe for 1.0.1.0 is on that page. It has not been run under Wine yet.

## Where things are in the executable

Addresses in `ButterflySeeker.exe` 1.0.1.0 as linked (image base 0x400000). The code itself does not name them.

| What | Address |
| --- | --- |
| `Game` dispatcher (class 29; the command is in `edi` at 0x48b29d) | 0x48b270 |
| `Game.10`, portrait | 0x48b640 |
| `Game.11`, name plate | 0x48b880 |
| `Game.12`, background and difference pictures | 0x48b990 |
| `Game.13`, standing characters | 0x48bd70 |
| `Game.14`, auto save point | 0x48c410 |
| `Game.16`, animated background overlay | 0x48c570 |
| `Game.17`, search view | 0x48c8d0 |
| `Game.18`, monitor overlay | 0x48cc20 |
| `Game.19`, centred picture with zoom | 0x48cf70 |
| `Game.20`, search select screens | 0x48f470 |
| `Game.21`, fill-in-the-blank puzzle | 0x48f680 |
| `Game.22`, modal screen | 0x48fa00 |
| `Game.23`, case allocation puzzle | 0x48f8c0 |
| `Game.24`, picture on layer 6 | 0x48d430 |
| `Game.25`, tutorial screen | 0x48fae0 |
| `Game.30` to `Game.33`, extras | 0x48e7f0 |
| `Game.110`, title menu | 0x48d7e0 |
| `Game.990`, staff roll | 0x48e6d0 |
| `Game.993`, screen shake | 0x48d920 |
| `Game.1002`, screen effect | 0x48db70 |
| `Game.1005`, zoom and white flash | 0x48de70 |
| `Game.1006`, animation list | 0x48dc80 |
| `Game.1007`, voice-timed pictures | 0x48e260 |
| `Game.1009` | 0x48e350 |
| `Game.1010` | 0x48e440 |

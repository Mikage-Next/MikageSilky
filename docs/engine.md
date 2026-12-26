# Engine

English | [简体中文](engine.zh-CN.md)

How silky-rs is divided between the engine all Silky Engine games share and what each game adds.

## Engine and games

A script calls the engine with `native`: it pushes the arguments, a sub command and a class number. Classes 1 to 28 belong to the engine, which every game carries. Class 29 (`Game`) is written for each game: its commands differ from game to game, even where the number is the same.

So the code is split in two:

- The engine classes are in `crates/silky-runtime/src/host.rs` and the modules it uses (sprites, screens, sound, saves, the engine screens). They follow the engine as the executables show it, so that a game not tested yet can use them.
- Each game's own part is in `crates/silky-runtime/src/games/<game>/`: its `Game` commands, its tables and its own screens. `games/mod.rs` holds the `Game` commands that are general enough to try on any game (the common set).

A `Game` call goes to the running game's module first, then to the common set. What nobody handles is reported with its arguments and counted, never treated as success. [game-commands.md](game-commands.md) lists every `Game` command handled, with what it takes and gives back and how sure that is.

## Code layout

| Crate | What it is |
| --- | --- |
| `silky-format` | File formats. No platform code. |
| `silky-vm` | Byte code interpreter. Engine functions are handed to a host. |
| `silky-runtime` | Engine functions on a scene model, the renderer and the engine screens; each game's own part in `games/`. No platform code. `Session` takes input and gives frames. |
| `silky-tool` | Command line tool to inspect a game folder. |
| `silky-run` | Headless runner: logs engine calls, or saves frames as PNG; writes and compares traces. |
| `silky-trace` | Trace files of engine calls and the diff of two traces. Nothing in the runtime depends on it. |
| `silky-player` | Desktop player (winit, wgpu); its window is also a library for the mobile app. |
| `silky-mobile` | Android and iOS app: a game library, then the player, driven by touch. |

## File formats

- `.arc` archives with LZSS compression. `Patch.xml` or `FileInfo.xml` gives the override order (`script.arc;script1.arc`: the later one wins), and `update.arc` is read as the newest.
- `.akb` images, including `AKB+` difference images on top of a base image.
- `.MAP` text tables, one section per language.
- `.MES` scripts and `LIBLARY.LIB`: header, offset tables and byte code. Japanese builds keep their text in the scripts.
- `.VSD` movies: an MPEG-1 program stream behind a short head, decoded with [pl_mpeg](https://github.com/phoboslab/pl_mpeg). ASF movies need the optional [`ffmpeg` feature](running.md#movies-in-asf-files-optional).

## Shared features

- Backgrounds, event pictures, standing characters, the message window and selections.
- Music with loop points, sound effects and voices, mixed in software.
- Waits, fades, crossfades, rule wipes and screen shake.
- Save and load, backlog, settings and extras screens. Some games draw their own.
- Frames are composed on the GPU, or in software without one.

## Engine builds

Each game links its own copy of the engine, and the engine classes changed between copies. The runtime knows the copy by the program's link time stamp and size and follows its profile where the copies differ; [builds/](builds/README.md) lists the builds checked and a page for each profile.

## The eomaia script format

A later engine, "eomaia" by EXNOA, keeps the archive format and most of the byte code, but its scripts are `.SCRIPT`, `.LIB` and `.PACKAGE` files that start with `SCRE`. The variable and jump instructions have other numbers, `message` takes a second number, and a `native` that defines a function (class 11 to 14, sub command 1) is followed by the target where the body ends, so the instructions before it have to be known to decode it. Its `.MAP` tables have one u32 per entry (the text offset) in four sections: Japanese, English, Traditional Chinese, Simplified Chinese. The texts hold control bytes that are not decoded yet. Its game folder lists the archives in `updateInfo.json` instead of an XML file. The code is in `scre.rs`, `map.rs` and `game.rs` of `silky-format`; `silky-tool dis` and `check` read these scripts too.

## Engine classes

| Class | Name | What the runtime does |
| --- | --- | --- |
| 1 | Select | Selection settings, and `Select.2`, the engine's own selection over the options the script listed; some games pick with a `Game` command |
| 2 | MesWnd | Hides and shows the message window; in Japanese builds shows the message |
| 3 | Shake | Screen shake |
| 10 | Font | Not used: the runtime lays out text itself |
| 11 | Value | Not done yet |
| 12 | Mouse | Whether the player clicked, polled once a frame |
| 13 | Anime | Frame programs from `.ax` files that draw cells of a sheet into the background (blinking faces); read from 同級生 Remake's program and used for it only so far |
| 14 | Flag | Writes script variables to flag files and reads them back, so they last across playthroughs |
| 15, 16, 18 | Music, Effect, Voice | Channels, play, stop, fade out, whether a sound plays |
| 17 | HEffect | Plays sounds like `Effect` in engine-2017 and engine-2024-08; otherwise not done yet |
| 19 | Sprite | Sprite layers and their animations (rule wipes, dimming) |
| 20 | Screen | Fades and rule wipes |
| 21 | Script | Jump to, call and load scripts |
| 22 | BackLog | In Japanese builds brings the message text; the runtime keeps its own backlog |
| 23 | Movie | `.vsd` movies, and ASF ones with the `ffmpeg` feature |
| 24 | OneMes | The one-line message is not done; some games accept its set-up calls |
| 25 | Xml | Reads and writes the settings the original keeps in its XML file |
| 26 | Ui | Waits and per-frame polls |
| 27 | Save | The store of variables the scripts rebuild the scene from after a load: `2 (table, key, default)` reads, `4 (table, key, value, 0)` writes, `5 (table, key)` and `6 (key)` delete (from one table, from all). Kept in the scene so saves hold it; the runtime also saves the scene itself. The two バタフライシーカー games keep records of string variables instead. Done in all games except きまぐれテンプテーション2 and 同級生 Remake |
| 28 | Wait | `0 (flag, milliseconds)` waits that long; a click or skip does not cut it short. Done in なないろリンカネーション |
| 29 | Game | Per game, see [game-commands.md](game-commands.md) |

Some engine calls need nothing from this runtime (setting up the original's own message window, font or backlog, for example). Each game lists them in its `games/<game>/commands.rs`, and they count as carried out only for that game.

## How sure each part is

The docs and comments say where each behaviour comes from:

- **Compared**: checked against screenshots or a run of the original.
- **Read**: read from the executable. The code does not name addresses; the game pages list them for the build checked.
- **Scripts**: taken from how the game's scripts use the call.
- **Guess**: a value nothing confirms yet, marked in the code.

## Choices of this runtime

These are not the original's and are kept apart from what was read from it:

- Saves and settings are JSON files (`system.json` and one file per save, with a PNG thumbnail), not the original's formats.
- Fonts are given by the player; the runtime does not use the game's font setup.
- Pictures are composed at the game's size (1280 x 720; 1920 x 1080 for 同級生 Remake) and scaled once to the output; text is drawn at the output size.
- Times given in frames are read as 1/60 s.
- Where the original has a setting this runtime does not offer, it behaves as the original does with that setting off.

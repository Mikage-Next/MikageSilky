# Engine builds

English | [简体中文](README.zh-CN.md)

Each game carries its own copy of the engine, linked into its program file, and the engine classes (1 to 28) changed between these copies. The runtime reads the program's link time stamp and size and picks the build's profile (`crates/silky-format/src/engine.rs`). A program not listed gets the profile of the listed build with the same file name linked nearest in time, and an unknown game gets `engine-2026`.

| Profile | Program | Version | Linked (UTC) | Toolset | SHA-256 |
| --- | --- | --- | --- | --- | --- |
| [engine-2017](engine-2017.md) | `nanairo.exe` (なないろリンカネーション) | 1.0.0.2 | 2014-09-09 19:27:20 | Visual Studio 2013 (linker 12.0) | not recorded yet |
| [engine-2017](engine-2017.md) | `apeiria.exe` (景の海のアペイリア) | 1.0.3.0 | 2017-11-09 07:06:49 | Visual Studio 2013 (linker 12.0) | `dba4857ac6adb02b453a73694737124725bd4c91a9a7ecd60816fa7266e6317e` |
| [engine-2017](engine-2017.md) | `casablanca.exe` (景の海のアペイリア ～カサブランカの騎士～) | 1.0.0.0 | 2017-12-10 14:52:07 | Visual Studio 2013 (linker 12.0) | `4865b23597087c03a4dd7017ced9e5c48e8d4479c923705cd41bd91b4246d716` |
| [engine-2017](engine-2017.md) | `kimaten.exe` (きまぐれテンプテーション, with update 1.04) | 1.0.4.0 | 2019-12-16 04:48:49 | Visual Studio 2013 (linker 12.0) | `36148a0286bd9d31ceaec4323f4be987319bd759e68b5961c59c992b07b54700` |
| [engine-2017](engine-2017.md) | `ButterflySeeker.exe` (バタフライシーカー, update 1.0.1.0) | 1.0.1.0 | 2018-03-27 03:54:10 | Visual Studio 2013 (linker 12.0) | `4eb6b44c84917f37e7e50bf1892ff71b5d91213d8a108bc1851e49929786790a` |
| [engine-2017](engine-2017.md) | `ButterflySeeker.exe` (purchaser bonus scenario patch) | 1.0.2.0 | 2018-04-23 10:30:16 | Visual Studio 2013 (linker 12.0) | `455c7ae5f9e335d1e7b27ccba1f55c05f701fc7fe6cfb8919c8d0c048e080956` |
| [engine-2017](engine-2017.md) | `ChaosNightmare.exe` (バタフライシーカー ～カオスナイトメア～) | 1.0.0.0 | 2018-08-19 22:52:54 | Visual Studio 2013 (linker 12.0) | `89f911d627195c7d9a395adfb786cac439c4861c7fa03cdb7f7cdc08a15a600a` |
| [engine-2017](engine-2017.md) | `kotonatsu.exe` (言の葉舞い散る夏の風鈴, package disc) | 1.0.0.0 | 2018-12-09 23:04:52 | Visual Studio 2013 (linker 12.0) | `f573c3ad5ac4e9424b7cd993e40f67b7ad7346acaa5f7bd8b22cba352e749247` |
| [engine-2017](engine-2017.md) | `kotonatsu.exe` (言の葉舞い散る夏の風鈴, update 1.0.1.0) | 1.0.1.0 | 2018-12-11 04:48:07 | Visual Studio 2013 (linker 12.0) | `16ceb65bcb5e04f63d9d9f83a79234a25c4aab7c6f15b6394db7f2670c7a4cfc` |
| [engine-2017](engine-2017.md) | `kanoseka.exe` (缶詰少女ノ終末世界) | 1.0.0.0 | 2019-04-14 20:41:37 | Visual Studio 2013 (linker 12.0) | `326974a0ae9d52dc1ff624d0ffeb36f6dccd7ee34932b1c306fb9007bd5b41ff` |
| [engine-2021](#engine-2021) | `fuyukuru.exe` (ふゆから、くるる。 package) | 1.0.0.0 | 2021-09-06 20:52:27 | Visual Studio 2019 (linker 14.29) | `9797a7cb71955c0ddb4b4865e0e592166f82386a5e642bd25072922cf9d6d9fa` |
| [engine-2021](#engine-2021) | `fuyukuru.exe` (package, update 1.01) | 1.0.1.0 | 2021-09-29 05:47:46 | Visual Studio 2019 (linker 14.29) | `b5b163ceb979d9825c6586401da005d51a57f4005a93cf227ca304bf9e831988` |
| [engine-2022](engine-2022.md) | `doukyuusei.exe` (同級生 Remake, Steam) | 1.0.4.0 | 2022-03-15 07:54:45 | Visual Studio 2017 (linker 14.16) | `9c9841fbca3a422a36f7ddef696f6164b4206ff622ecdb5cc1b4f45c8b231451` |
| [engine-2024-08](engine-2024-08.md) | `doujin.exe` (先輩が私の妄想にドージンする) | 1.0.1.0 | 2024-08-30 07:40:15 | Visual Studio 2019 (linker 14.29) | not recorded |
| [engine-2024](#engine-2024) | `kimaten2.exe` (きまぐれテンプテーション2) | 1.0.0.0 | 2024-10-15 01:13:11 | Visual Studio 2019 (linker 14.29) | `5cbd99107b94befe4935bbb7b8fdd7015d715a795945b434788657dee0a50d29` |
| [engine-2026](engine-2026.md) | `fuyukuru.exe` (ふゆから、くるる。 download, Japanese, English and Chinese) | 1.0.1.0 | 2026-03-18 14:12:42 | Visual Studio 2022 (linker 14.44) | `eeaf1f25cfcc8105c0d0720a46266815c2bb3ee28696cc1374f863f8cdfdb707` |

The version is the program's version resource; the engine has no version number of its own, so the profiles are named by the year the program was linked. The same game can come in builds of different years: the ふゆから、くるる。 download was linked again in 2026 with a newer engine than its 2021 package.

## What a profile holds

Only what differs between the builds checked:

| Field | Meaning |
| --- | --- |
| `sprites_and_flags` | `Sprite.1`, the other `Sprite` calls, `Flag`, `Mouse.4` and `Mouse.5` work as read on the 2026 build |
| `sheet_store` | A layer `Sprite.1` creates hidden as a store of button sheets |
| `backlog_voice_end` | `BackLog.3` without arguments ends the voice mark of the entry |
| `movie_2_closes` | `Movie.0` takes the file alone, `Movie.3` plays, `Movie.2` closes and returns nothing |
| `heffect_sounds` | `HEffect` (class 17) plays sounds like `Effect` |
| `results` | Engine calls that return a value, or not, unlike the common list |

The `Game` commands (class 29) are not part of a profile: they belong to each game (`crates/silky-runtime/src/games/`).

## engine-2021

The ふゆから、くるる。 package (Japanese only, 1.0.0.0 and update 1.01). It differs from engine-2026 only in the movie calls, which are those of [engine-2017](engine-2017.md):

| Call | This build | engine-2026 |
| --- | --- | --- |
| `Movie.0` | (file) sets up a movie | (channel, file) |
| `Movie.3` | Plays the movie, returns whether it played | Not called |
| `Movie.2` | Closes the movie, returns nothing | Plays the movie, returns whether it played |

The package's pictures have no language suffix (`title_p.akb`; the save screen is `saveload_p.akb`); the runtime takes the plain name when the language's file is missing. See the [game page](../games/fuyukuru.md).

## engine-2024

きまぐれテンプテーション2. The movie calls are those of engine-2026. See the [game page](../games/kimaten2.md).

| Call | This build | engine-2026 |
| --- | --- | --- |
| `Sprite.1` | Loads the title's button sheet, which the title screen draws in cells | Shows the picture |
| Other `Sprite` calls, `Flag`, `Mouse.4`, `Mouse.5` | Not checked on this build: the 2026 handling is not used | Handled as read on that build |

## Adding a build

Read the time stamp at offset 8 of the PE header, the size and the version resource, add a `Build` to `BUILDS`, and give it the profile it matches. Where it differs from every profile, add one, with a page or a section here.

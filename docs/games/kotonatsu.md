# 言の葉舞い散る夏の風鈴

English | [简体中文](kotonatsu.zh-CN.md)

Japanese build, 2018 (シルキーズプラス). The runtime knows the game by `kotonatsu.exe` in its folder. Its program is built from nearly the same code as that of [景の海のアペイリア](apeiria.md), so it runs on the Apeiria module, and this page lists what differs. Engine profile: [engine-2017](../builds/engine-2017.md). The `Game` commands: [game-commands.md](../game-commands.md#言の葉舞い散る夏の風鈴).

## Builds

| Copy | Version | Linked (UTC) | Size | SHA-256 |
| --- | --- | --- | --- | --- |
| Package disc | 1.0.0.0 | 2018-12-09 23:04:52 | 1,913,344 | `f573c3ad5ac4e9424b7cd993e40f67b7ad7346acaa5f7bd8b22cba352e749247` |
| Official update 1.0.1.0 | 1.0.1.0 | 2018-12-11 04:48:07 | 1,912,320 | `16ceb65bcb5e04f63d9d9f83a79234a25c4aab7c6f15b6394db7f2670c7a4cfc` |

Both are linked with Visual Studio 2013 (linker 12.0). The addresses and comparisons on this page are those of 1.0.1.0.

## Folder

`Script.arc`, `data.arc`, `layer.arc`, `effect.arc`, `movie.arc`, `music.arc` and `voice.arc` next to the program. The update adds `script02.arc` and `voice02.arc` and a new program. To play the updated game, unpack the disc image with `silky-tool disc` and copy the update's files over the game's folder ([running.md](../running.md#disc-images)).

Two effects take their text from `kotonatsu.exe` in that folder, read at run time (the program is not run): the pages of vertical text and the timed sequence. Nothing of that text is kept in silky-rs.

## Story

The story is the same for everyone up to a choice in `K0202` with three options:

| Option | Goes on with | Staff roll in | Sets at its end |
| --- | --- | --- | --- |
| 千歳と竜一郎 | `k0301.mes` | `K0320` | byte 3010 |
| 一花、行きます | `k0401.mes` | `K0426` | byte 3011 |
| 夢への一歩 | `k0501.mes` | `K0529` | byte 3012 |

Once all three bytes are set, the title menu has a seventh entry, 夏の卒業式, which starts `k0601.mes`. These bytes are kept across saves. It is the only choice in the story.

## What differs from 景の海のアペイリア

### Message window

- Colour: red 14, green 33, blue 66 of 100, 25 % transparent.
- Text: cells of 28 pixels from x = 152, lines 40 apart, 30 cells to a line.
- Name plate: its own art; one 14-pixel middle piece for each Shift-JIS byte of the name. With a portrait up it moves to x = 219.
- Window portrait: the part cut from the body depends on the character; drawn at 40 % at (-80, 380).
- Tooltips use their own balloon art. The ring of buttons and the click-wait mark are as in Apeiria.
- Choices: bars of 780 x 74, 8 pixels apart, centred above the window.
- Yes/no dialogs: a box of 505 x 184 at (388, 207).
- System sounds are `.wav` files.
- Standing characters have their own top edges, by the letters of the body picture's name.

### Title menu

- Six entries in `title_p.akb` (cells of 395 x 46). The menu wipes in through rule 73.
- おまけ opens a list of CG, scene and music mode beside it and greys the other entries.
- 夏の卒業式 is wiped in once, the first time it is there.
- Leaves drift across the screen: 40 of them at most, every fifth one large.
- There is no idle animation or voice.

### Extras

The screens are Apeiria's with this game's places and pictures, and a line of help at the bottom (its numbers count from 0, as the program prints them).

- CG mode: 83 entries on 10 pages of nine.
- Scene mode: 13 scenes on two pages.
- Music mode: 30 tracks, eight rows at a time.

### Settings, save, load and backlog

These are drawn from the game's own layout, by the same code as Apeiria's ([apeiria.md](apeiria.md#settings-sound-save-load-and-backlog)). Here:

- The sound page has eleven voice sliders. One of them (詰草 愛) is shown only when byte 1001 is 1.
- A new install has BGM at 75 %.

### Effects

- Pages of vertical text over the scene (`Game.40`): the current line is marked in red, a full page turns over 32 frames.
- Speed lines behind the characters, or one character pulsing (`Game.1001`).
- Mosaic to black and back (`Game.1002` sub 1).
- A character moving up or down (`Game.2010`).
- Flickering coloured glows (`Game.2011`) and falling cherry petals (`Game.2012`).
- A short white picture flash (`Game.2013`).
- A timed sequence of pictures, written lines and voices, about 57 seconds long, that the script waits for and that cannot be cut short (`Game.2014`).
- The screen shake has its own steps: up and down once, then still.

Pulses, glows and petals are saved with the scene. With the scene-skip setting on, the shake and `Game.1001`, `1002` and `2010` to `2014` do nothing; the setting is not offered here.

### Staff roll

`Game.990` runs for 102 seconds: a strip of credits (`staffB` for the first and third ending, `staffA` for the other two) rising between title cards. 夏の卒業式 ends with the last one, which leaves a picture on the screen. A right click or Escape can end it early when the script allows it (bit 11 of global 55), until the last card comes in. The script only calls it with movies off; with `/Config/Movie/Play` 1 it plays `ed00.vsd` to `ed03.vsd` instead.

## Compared with the original

The original (1.0.1.0) played the whole game under Wine with movies off: the three routes, each to its staff roll, then 夏の卒業式 and back to the title. silky-rs replayed it with the same choices ([trace.md](../trace.md)), and 276,859 engine calls were compared. They agree except for three calls at start-up (`Ui.1(256)`, `Ui.1(257)`, `Ui.1(259)`), which also differ in Apeiria. Messages, whose text only the runtime's trace carries, were left out.

Compared by screenshots:

- The message window, name plate, portrait, choice bars and title menu.
- The settings, sound, save, load, note and delete screens, the yes/no boxes and both backlogs, about 50 pictures.
- The extras: the lists of the three modes, mostly with their entries still locked.
- The speed lines, the slide, the pages of vertical text, the glows, the petals and the timed sequence.
- The staff roll of the first ending.

Under Wine the last title card of that roll did not come up. The program goes from one card to the next only if it draws a frame within a few milliseconds of the fade's end, and a slow machine can miss that. silky-rs always goes on.

## Not done or not compared

Not compared on screen: the mosaic, the pulsing characters, the picture flash in detail, and full pictures in the CG mode. Voices, samples and volumes were not checked by ear.

Missing or approximate:

- Extras: no fade between a CG grid and a full picture; Ctrl and Backspace do nothing on a full picture; the CG page is not restored after a resume; entering music mode stops the music at once, without a fade.
- Vertical text: the vertical forms of punctuation are imitated by turning and shifting the glyphs.
- A character left enlarged by a pulse is not enlarged again after a load.
- `Game.961`: sub 2 (queue a voice) is not done (no script uses it), and the fade time of sub 4 is a guess.
- Staff roll: that its songs loop like other music is assumed.
- Title leaves: where a leaf's position is measured from and the unit of its turning are assumed.
- Settings screens: see [apeiria.md](apeiria.md#settings-sound-save-load-and-backlog). The BGM sample on the sound page is silent, as the file the program names is not in the game data.

## Where things are in the executable

Addresses in `kotonatsu.exe` 1.0.1.0 as linked (image base 0x400000).

| What | Address |
| --- | --- |
| `Game.10`, portrait; place; cut table | 0x476620; 0x457dd0; 0x4586e0 |
| `Game.11`, name plate; drawn | 0x476890, 0x475ea0; 0x45bfe0 |
| Message window: layers, band | 0x459800, 0x459ad0 |
| Message window: show and hide, ring fold | 0x459fb0, 0x45a350, 0x456b90, 0x4570c0 |
| Ring buttons; tooltip | 0x454b80; 0x455590, 0x4566a0 |
| Click-wait mark | 0x463a70, 0x463b00 |
| Choice screen | 0x4618f0, 0x461a80, 0x462110 |
| Yes/no dialog; dialog with a memo field | 0x44d7d0, 0x44ddf0; 0x469fc0 |
| `Game.40`, pages of vertical text: handler; open, layout, page turn, advance | 0x47a2a0; 0x453580, 0x453d80, 0x453ac0, 0x453c60 |
| `Game.961`, `Game.993` | 0x47a3b0; 0x4776d0 (steps 0x46b290, 0x46b320) |
| `Game.1001`, `Game.1002` (mosaic) | 0x477aa0; 0x477920, 0x473550 |
| `Game.2010` to `2013`; petals | 0x479470, 0x4797b0, 0x479a40, 0x479ce0; 0x448730 |
| `Game.2014`: handler, update, text, actions | 0x47a170; 0x43e2f0, 0x43e5a0, 0x43e9d0 |
| Standing characters sliding in and out | 0x445da0, 0x445ed0 |
| `Game.110`, title menu; `CTitle` | 0x477580; 0x471f30, 0x472070, 0x472dd0, 0x473030 |
| Title leaves | 0x452d10, 0x452e30, 0x4530b0 |
| `Game.30` to `Game.32`, extras | 0x478b10 |
| CG mode, scene mode, music mode | 0x43f100; 0x450f40, 0x4510d0; 0x45da40, 0x45e0a0 |
| CG seen check | 0x4414b0 to 0x441970 |
| `Game.990`, staff roll | 0x4789f0; 0x470110, 0x470450, 0x470610, 0x470720, 0x4707c0 |
| Right-click setting handlers | 0x45cd2a, 0x460f21 |
| Reset to defaults (settings pages) | 0x47c5f0, 0x47c6d0, 0x47c4d0 |
| Save rows: date and time figures; top boxes | 0x466920, 0x4669d0; 0x4667c0, 0x466870 |
| Save memo field | 0x465910 |
| Backlog: full screen, window | 0x4387c0, 0x43b170 |

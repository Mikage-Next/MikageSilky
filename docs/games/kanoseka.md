# 缶詰少女ノ終末世界

English | [简体中文](kanoseka.zh-CN.md)

Japanese build, 2019 (シルキーズプラス). The runtime knows the game by `kanoseka.exe` in its folder. The game runs on the module of [景の海のアペイリア](apeiria.md), as [言の葉舞い散る夏の風鈴](kotonatsu.md) does: about 83 % of the functions in its program match those of the latter. Its message window, title menu, system screens, effects and staff roll are its own, and this page lists what differs. Engine profile: [engine-2017](../builds/engine-2017.md). The `Game` commands: [game-commands.md](../game-commands.md#缶詰少女ノ終末世界).

## Builds

| Copy | Version | Linked (UTC) | Size | SHA-256 |
| --- | --- | --- | --- | --- |
| Package disc | 1.0.0.0 | 2019-04-14 20:41:37 | 1,885,184 | `326974a0ae9d52dc1ff624d0ffeb36f6dccd7ee34932b1c306fb9007bd5b41ff` |

It is linked with Visual Studio 2013 (linker 12.0). The addresses and comparisons on this page are those of this program.

## Folder

`Script.arc`, `data.arc`, `layer.arc`, `effect.arc`, `movie.arc`, `music.arc` and `voice.arc` next to the program. A disc image can be unpacked with `silky-tool disc` ([running.md](../running.md#disc-images)). Nothing is read from `kanoseka.exe` at run time.

## Story

The story has three choices, each with two options, and four endings:

| Choice in | Option | Goes on with | Staff roll in |
| --- | --- | --- | --- |
| `KN0209` | このまま八乙女さんと一緒にいていいんだよな。 | its ending | `KN0209` |
| `KN0209` | 何かが違う気がする。 | `kn0301.mes` | |
| `KN0307` | このまま烏森さんとずっと一緒にいたい。 | its ending | `KN0307` |
| `KN0307` | 烏森さんから離れないと……。 | `kn0401.mes` | |
| `KN0406` | 更紗を見る。 | `kn0501.mes` | `KN0601` |
| `KN0406` | 辻花を見る。 | its ending | `KN0406` |

An ending adds nothing to the title menu.

## What differs from 言の葉舞い散る夏の風鈴

### Message window

- A band 225 pixels high from y = 464, black, 50 % transparent by default, with a faint speckle.
- Text: from x = 260, lines 36 apart, four lines, a 28 pixel font with 12 pixel ruby.
- No name plate: the name is plain text above the message. It does not move for the portrait.
- A row of twelve buttons at the bottom of the screen, which folds away, and a close button at the upper right. There is no ring of buttons.
- A new setting waits 300 ms more after 。、・ and a full-width space.
- The click-wait mark is an hourglass, or a voice mark while a voice plays.
- Choices: bars of 690 x 70, 78 pixels from one to the next, centred above the window.
- Yes/no dialogs have a new layout, and one more question: jumping back from the backlog.
- Portrait and standing characters take their place from the first letter of the body picture's name.

### Title menu

- One row of six entries at the bottom of the screen. They drop in one after another and bounce.
- おまけ swaps the row for CG, scene and music mode and a way back.
- There are no leaves, idle animation or voice.

### Extras

The screens have their own art and no line of help.

- CG mode: 80 entries on 7 pages of twelve.
- Scene mode: 10 scenes on two pages of six.
- Music mode: 30 tracks, five rows at a time.
- CG and scene mode show in the header how much has been seen.

### Settings, save, load and backlog

These are this game's own pages (`games/kanoseka/system/`), run on the same saves and settings as Apeiria's. A bar of buttons at the bottom switches between settings, sound, backlog, save and load.

- Settings and sound are one page each, without scrolling.
- There are nine confirmations that can be switched off.
- The sound page has six voice sliders. A new install has BGM at 75 %.
- Save and load show two columns of four slots: 100 manual, 10 quick and 10 automatic saves, with a note on each manual one. Slots can be deleted one at a time or all at once.
- The backlog shows three entries, can play marked voices in a row and can jump back to an entry. There is no small backlog in the window.

### Effects

- Effects over the background (`Game.1001`): a turning ghost of the picture, several kinds of noise, a red pulse, turning flowers, twists, coloured waves, flames, flashing pictures.
- Effects the script waits for (`Game.1002`): text written out line by line, the screen going off like a television, a mosaic, a loading picture, a short glitch, random backgrounds turning white, ripples.
- A spiral twist that can stay on the background (`Game.989`).
- Handwriting written onto the screen (`Game.33`).
- The white of the flash can stay up (`Game.1005`).
- The screen shake is that of 言の葉舞い散る夏の風鈴.

With the scene-skip setting on, `Game.33`, `989`, `1001` and `1002` do nothing.

### Staff roll

`Game.990` runs for 90 seconds: a strip of credits rising after title cards, one set for the first three endings and another for the one in `KN0601`. A right click or Escape can end it early when the script allows it (bit 11 of global 55). The scripts call it only when movies are not set to play; with `/Config/Movie/Play` 1 they play `ed01.vsd` to `ed04.vsd` instead.

## Compared with the original

The original played the whole story under Wine with movies off, in three recordings that between them reach all four endings (choices 2,2,2; 2,2,1; 2,1 and 1). silky-rs replayed them with the same choices ([trace.md](../trace.md)), and 503,353 engine calls were compared. The calls are the same, apart from the random voice at the logo, three calls at start-up (`Ui.1(256)`, `Ui.1(257)`, `Ui.1(259)`) and a form of `MesWnd.3` whose text only the runtime's trace shows. Messages were left out.

Compared by screenshots:

- The title menu, message window and choice bars.
- The settings, sound, save and load screens and the backlog.
- The extras: the CG, scene and music lists.
- The effects and the staff rolls.
- Pictures along the whole story.

Text differs by its anti-aliasing. The original under Wine runs behind the clock, so the timing of the effects follows the numbers in the program. In the staff roll the original looks a little softer.

## Not done or not compared

Not compared on screen: full pictures in the CG mode, page changes between the system screens, and the television effect. Voices, samples and volumes were not checked by ear.

Missing or approximate:

- Arrow keys do not move the pointer on the settings, sound, save, load and backlog screens.
- Dragging the save list does not show the original's half-row step.
- At the start of `kn0501.mes` the original shows noise under a fade from white; silky-rs, run headless, shows white at once.
- The extras ask for a piece of music that is not in the game data, so they are silent when nothing is playing. The BGM sample on the sound page is silent for the same kind of reason.

## Where things are in the executable

Addresses in `kanoseka.exe` 1.0.0.0 as linked (image base 0x400000).

| What | Address |
| --- | --- |
| `Game.10`, portrait; cut table | 0x473990; 0x4557c0 |
| `Game.11`, name; drawn | 0x473bd0; 0x458f40 |
| Message window: layers, band | 0x4568e0, 0x456b60 |
| Message window: text | 0x456d30, 0x457970, 0x458a50 |
| Message window: show and hide; fold and unfold the row | 0x456fa0, 0x457320; 0x454250, 0x453ee0 |
| Buttons: made, drawn, greyed | 0x451f30, 0x4537c0, 0x453440 |
| Tooltip | 0x452850, 0x4539e0 |
| Choice screen | 0x45df90, 0x45e120, 0x45e7b0 |
| Yes/no dialog; dialog with a memo field | 0x447dc0, 0x4483f0; 0x467990 |
| `Game.12`, background | 0x473ce0 |
| `Game.13`, standing characters: handler; order, slot, top edge | 0x4740c0; 0x443cc0, 0x4440e0, 0x444160 |
| Arrow keys of the settings, sound, save and backlog pages | 0x445da0, 0x46ae90, 0x462820, 0x437850 |
| `Game.110`, title menu; `CTitle`: setup, click, drop | 0x4748c0; 0x46eef0, 0x46f0a0, 0x46fde0, 0x46fe60 |
| `Game.30` to `Game.32`, extras | 0x476ad0 |
| CG mode; grid of variants; full picture | 0x43b740, 0x43c8e0; 0x43fbd0; 0x4404e0 |
| Scene mode | 0x450210, 0x450d10 |
| Music mode | 0x45a5e0, 0x45af10 |
| `Game.33`, handwriting | 0x477430 |
| `Game.989`, spiral | 0x4766f0 |
| `Game.990`, staff roll | 0x4769b0; 0x46c940, 0x46ccd0, 0x46cf70 |
| `Game.1001`, `Game.1002`, `Game.1005` | 0x474de0, 0x474c20, 0x475ec0 |
| Text written out (`Game.1002` sub 0 and 8) | 0x45f410, 0x45f9c0 |

# バタフライシーカー ～カオスナイトメア～

English | [简体中文](chaosnightmare.zh-CN.md)

The fan disc of [バタフライシーカー](butterflyseeker.md), Japanese build 2018 (Silky's Plus). The runtime knows the game by `ChaosNightmare.exe` in its folder. It is the same engine and the same `Game` commands as the first game with a handful of additions, so this page only lists what differs; everything else is on the first game's page. Engine profile: [engine-2017](../builds/engine-2017.md). The `Game` commands: [game-commands.md](../game-commands.md#バタフライシーカー).

## Build

| Version | Linked (UTC) | Size | SHA-256 |
| --- | --- | --- | --- |
| 1.0.0.0 | 2018-08-19 22:52:54 | 3,503,104 | `89f911d627195c7d9a395adfb786cac439c4861c7fa03cdb7f7cdc08a15a600a` |

Linked with Visual Studio 2013 (linker 12.0).

## Folder

`Script.arc` (with `LIBLARY.LIB`), `data.arc`, `layer.arc`, `effect.arc`, `movie.arc`, `music.arc` and `voice.arc` next to the program. On the disc they are in the `image` folder, and silky-rs also opens the disc image itself ([running.md](../running.md#disc-images)).

## What works

The whole story, from the title through `S42.MES`: some 7,700 lines, with no engine call left undone. What is new against the first game:

- **Choices** (`CNormalSelect`): a list of five or more is shown four to a page, with a ▲ bar over it and a ▼ bar under it.
- **Search select, 20.6 to 20.8**: a third kind of screen beside the two of the first game. Each pick is judged on its own: the call returns 6 once the key is complete, 7 for skip, and else the number of the option picked.
- **Puzzles, 21.3 to 21.5**: the sentence starts out filled with keywords in brackets, some of them wrong. The player drags a keyword from the clouds onto a bracket to swap the two, and 確定 checks the lot. The keywords are red; the brackets blink white and red every 0.4 s and go from the ones found right.
- **Puzzles, 21.6 to 21.8**: no clouds. The player finds the words hidden in the text and clicks them; the call returns the number of the word found, 4 for 解決 and 5 for skip.
- The eleven puzzles of the disc are kept in code (`games/chaosnightmare/puzzles.rs`), as those of the first game are.
- **Tutorials**: two more screens, `25(4)` and `25(5)`.
- **Slides**: `1002.3` moves `bg20c.akb` and then `bg20.akb` across the screen at twice their size, `1002.4(direction, picture)` one picture of the script's choice. Both take 640 frames and the script waits.
- **Staff roll (990)**: `staff00.akb`, `staff01_00.akb` and `staff_09.akb` in turn, with the credits in one tall picture (`staff_08.akb`) rising from 13.7 s to 139.7 s. It ends at 149 s.
- **Standing characters**: names that start with `j` follow the size too.
- **Title**: the extras panel has four entries (CG, scene and music mode, 捜査手帳), and the menu answers 258 to 260 for the first three.
- **Extras (30 to 32)**: three modes and no ending list; music starts with `op_short_inst.wav`.
  - CG mode: 23 entries on two pages, 224 pictures.
  - Scene mode: two scenes on one page, in larger cells.
  - Music mode: 26 tracks, `bata_02.wav` to `bata_24.wav`, then `op_short_inst.wav`, `op_short.wav` and `ed_short.wav`.

To play it through headless with the staff roll, answer the choices in turn: a deduction asks again until the right option is taken, so a run that always takes the first one never gets out of `S32.MES`.

```sh
silky-run snap <game folder> --xml /Config/Movie/Play=0 --lines 9999 --path 0,1,2,3,4,5,0,1,2,3,4,5,...
```

Compared with the original under Wine over the whole story, from the title to the staff roll: the original was played at random and its answers replayed ([trace.md](../trace.md)). All 44,167 engine calls compared agree, except the random logo sound, a wait loop and the lines that follow from other answers in two deductions of `S23.MES`. Screenshots of the slides, the swap puzzle, its tutorial and the staff roll match too. The extras, the find puzzle's look, the third kind of search select and the choice list's page bars come from the executable's code and have not been compared on screen.

## Not done yet

- Its own save, load, settings and backlog screens: the buttons do nothing yet. The quick save and the auto save points work.
- The mouse wheel and the arrow keys in the extras, as in the first game.
- The slides are not shortened when `/Config/DisplayEffect/Speed` is 1.

## Where things are in the executable

Addresses in `ChaosNightmare.exe` 1.0.0.0 as linked (image base 0x400000).

| What | Address |
| --- | --- |
| `Game` dispatcher | 0x4934d0 |
| `Game.10`, portrait | 0x4938a0 |
| `Game.11`, speaker name | 0x493ae0 |
| `Game.12`, pictures | 0x493bf0 |
| `Game.13`, standing characters; name class | 0x493fd0; 0x44ba10 |
| `Game.14`, auto save point | 0x494670 |
| `Game.16`, animated background | 0x4947d0 |
| `Game.17`, search view | 0x494b30 |
| `Game.18`, monitor overlay | 0x494e80 |
| `Game.19`, centred picture | 0x4951d0 |
| `Game.20`, search select; run, judging | 0x497740; 0x483a10, 0x4862e0 |
| Third kind of search select: constructor, click | 0x488210, 0x488560 |
| `Game.21`, puzzles | 0x497a30 |
| Puzzle of the first game: constructor, setup | 0x453280, 0x4536f0 |
| Swap puzzle: constructor, setup, drop, check of 確定 | 0x45d4f0, 0x45d970, 0x460710, 0x460860 |
| Find puzzle: constructor, setup, click, text | 0x4634d0, 0x463710, 0x464090, 0x465350 |
| Puzzle tables: the first game's kind, the two new kinds | 0x52e860, 0x5aaca0 |
| `Game.22`, notebook | 0x498010 |
| `Game.23`, case allocation | 0x497ed0 |
| `Game.24`, picture on layer 6 | 0x495690 |
| `Game.25`, tutorial | 0x4980f0 |
| `Game.30` to `Game.33`, extras | 0x496ac0 |
| `Game.110`, title menu; `CTitle` | 0x495a40; 0x48f5e0 |
| `Game.990`, staff roll; pictures and strip, clock, fades | 0x4969a0; 0x48db90, 0x48e050, 0x48e0f0 |
| `Game.993`, screen shake | 0x495b80 |
| `Game.1002`, screen effect; mosaic, slush, the two slides | 0x495dd0; 0x491910, 0x492080, 0x4922b0, 0x4928f0 |
| `Game.1005`, zoom and white flash | 0x496140 |
| `Game.1006`, animation list | 0x495f50 |
| `Game.1007`, voice-timed pictures | 0x496530 |
| `Game.1009`, `Game.1010` | 0x496620, 0x496710 |
| Choice list: page, click | 0x476690, 0x4759d0 |
| CG mode: page, click, registration | 0x443fe0, 0x4433b0, 0x444df0 |
| CG mode: grid, full screen | 0x447360, 0x447bc0 |
| CG mode: picture table (224 rows of 0x24 bytes), entry table (23 rows of 0x10 bytes) | 0x6d4c80, 0x6d2b50 |
| Scene mode: page, click | 0x4686d0, 0x467f10 |
| Music mode: click, track list, volume bar | 0x473440, 0x473ec0, 0x474410 |
| Title extras panel: strip, entries, click | 0x48fc50, 0x4904b0, 0x48ff70 |

# きまぐれテンプテーション2

English | [简体中文](kimaten2.zh-CN.md)

Japanese build 2024 with patch 1.02. The runtime knows the game by `kimaten2.exe` in its folder; the build described here has SHA-256 `5cbd99107b94befe4935bbb7b8fdd7015d715a795945b434788657dee0a50d29`. Program version 1.0.0.0, linked 2024-10-15. Engine profile: [engine-2024](../builds/README.md#engine-2024). Its own `Game` commands: [game-commands.md](../game-commands.md#きまぐれテンプテーション2).

All 64 scripts and 712 images decode. Headless, `silky-run trace` boots to the title menu and plays the story text with speaker names, in Japanese. The game adds its own commands to the engine (native class 29); which of them return a value comes from the executable.

## Interface

The player and `silky-run snap` open it. The title menu, message window with speaker name plate, window buttons, side menu, selections, action menu and map (with the second map's panels) are drawn from the game's sheets. Window, action menu and map layouts come from the executable. The backlog, save/load screen, settings pages and yes/no dialog have the game's look, with its help lines (`.HLG` tables) and its nine voice groups on the sound page.

- The save button works at selections, the action menu and the map too; the save holds the message before them. The save and load screens switch to each other with their own buttons there as well.
- Message text has a one-pixel black edge around bold glyphs. The click-wait icon is a column of 56 x 56 cells at (1280, 0) of the window sheet, shown at (1080, 609): three heart frames, or the four speaker frames below them while the voice plays, 150 ms each, looping. The window is 40 % transparent by default.
- Event pictures put up with `Game.12` sub 10 are shown.
- Button bar: the voice loop button replays the message's voice each time it ends; skip-all also skips unread text, as held Ctrl does (the manual lists it); the jump button jumps to the next unread text, selection or scene start. Read messages are passed without being shown and the scripts see the scene skip setting on, while `skip.akb` covers the screen. A scene starts at `Game.10` sub 4, which the scripts put before each scene and before the action menu and the map. The button is grey while the message on screen is unread, while a skip runs and in a scene replay.
- Buttons and side menu entries show the game's tooltips (`MesButtonHelp.hlg`) in its balloon.
- Auto mode waits for the voice and keeps a message for the time the executable gives. Wheel down on a message goes on like a click.
- The bar's pin (a saved setting, on by default) keeps the bar shown. With it off, the bar slides down out of the screen while the pointer is above it and returns when the pointer nears the bottom.
- The costume button is grey until byte 700 is set (the scripts set it once the costume screen opens).

## Costume, notebook and collection

Drawn from their sheets; they read the script's byte variables as the executable does.

- Notebook entry `i` is open when byte `900 + i` is set; collection item `i` when byte `801 + i` is set.
- Costume: bytes 701 (form) and 708 (outfit), written back when the screen closes. Forms C and D open with bytes 711 and 712. The outfit button shows only once byte 3007 is set.
- The extras page's アンネの部屋 opens the same screen through `Game.51` with a 次へ button added. 次へ answers 2 and goes on to the scene screen. もどる answers 1 if the costume changed, 0 if not.
- From the title menu the notebook shows the copies the scripts keep at `1000 +`. Bytes from 1000 on are kept outside a game in `system.json`, so they survive loads and new games.
- Some notebook entries grow during the story: byte `940 + i` says how many parts are open, the rest of the text is cut off, and a "New" mark stands before the newest part (cut and mark positions from the executable). From the title menu the mark goes away once the entry was opened there (byte 2020 + i).
- The last collection item, a voice recording, is a play/pause button over its picture that plays five voice files in turn. The executable names them `kt_*.ogg`; they are missing from the tested copy and reported as missing.

## Title menu and extras

- Title buttons drop in one after another and bounce into place (timing from the executable). Back to title from the game menu returns to the menu, without the logos.
- Extras page: music mode needs byte 3004, notebook byte 3006, Anne Viewer and Anne's Room byte 3007 (set by the endings); until then they are grey.
- A missing sound file is reported once and skipped, as the game does.

CG, scene and music modes (`Game.30` to `Game.32`) are engine screens with layouts and tables from the executable. All three are drawn from `mode_p.akb` and keep what was seen in byte variables from 1000 on (kept across games in `system.json`).

- CG mode: 29 entries of 268 pictures, 12 entries a page, each with a seen/total count, plus the completion in per cent. Picture `i` is seen when bit `i % 8` of byte `3300 + i / 8` is set; the engine sets it when the picture on screen, with its layers, matches a row of its table, and the runtime does the same. An entry opens a grid of its pictures; a click shows one, the next click the next one seen.
- Scene mode: six scenes, seen when bytes 3101 to 3106 are set. A click plays the scene through `scmode.mes`.
- Music mode: 29 tracks (`kima2_01.wav` to `kima2_29.wav`), heard when bytes 3051 to 3079 are set (the scripts set them); seven rows with a scroll bar, and the music volume.
- Each mode's unlock button asks first, then sets every byte of its mode.

## E-mote

Anneliese is an E-mote 4 model (`.psb`, header encrypted): two files per costume, `ta`/`tb` + form + outfit (what the costume screen chooses between), with `_h0007` holding faces 0 to 7 and `_h0813` faces 8 to 13. [Eluna](https://github.com/xmoezzz/eluna) (MPL-2.0, from the fork [Mikage-Next/eluna](https://github.com/Mikage-Next/eluna)) decrypts them and runs their timelines and physics. Its sprites (textured triangles, six blend modes, stencil masks; DXT5 textures) are drawn by wgpu in the player, straight into the frame at window size, and by a small software rasterizer headless; both give the same picture. This game's key is built in; for other games the runtime searches the 2^32 keys once (a few seconds to a minute).

Two commands show her:

- `Game.10`: Anneliese walking along with the protagonist, at the bottom left, size 0.35, position (500, -930). Sub 6 loads a costume, 7 sets the face and the timeline after the faces, 13 (and 12) the pose, 16 the `a` timelines, 9 and 11 show and hide.
- `Game.40`: standing models by slot.
  - Sub 0 (and 12) loads a costume into a slot at a size in percent from the script (50 and 100 in the middle, 60 on the right); 1 sets the face; 15 the pose; 13 the pose that follows once the playing one ends (scene screen starts this way on the waiting loop); 14 the `a` timelines; 8 moves a model; 3 removes one slot and 4 all.
  - Sub 2 crossfades to the new picture over the frames those calls gave, as `Game.13` does for standing characters.
  - Sub 16 hands over the mouth track of the voice that just started (`k2*.csv`: UTF-16 numbers, 60 a second, the model's `face_talk` value 0 to 5); it moves the mouth of every Anneliese on screen while the voice plays.
  - The slot gives x (0 middle, 1 left, 2 right) and the size gives y, so the feet stay on the same line.

The animation runs at 60 frames a second on the GPU (15 in software). Turning off E-mote animation in the settings keeps the picture still. Built without the default `emote` feature, the runtime leaves these pictures out.

`Game.10` sub 4 marks the start of a scene (126 places in the scripts). It ends a running jump of the bar's jump button and turns the scene skip setting off again; otherwise it does nothing.

## Scene screen (`Game.49`)

`Game.49` is an interactive engine screen. The script first loads an `hg030100_*` model pair into slot 0. The player picks an action from the column on the right and clicks a region of the touch map `anne_h.carea`. Each action and region plays the timelines, expression and voice the executable gives for it.

- Two gauges rise as the player acts; a full gauge plays a closing animation and waits for its voice.
- Buttons switch costume, an alternate model and background, auto repeat, and gauge locks. The finish button picks a closing line and returns to the script.
- Over a body region the pointer becomes a picture of the chosen tool (`cursor.akb`, two frames of 300 ms), by the executable's tool and region table.
- In dream mode the mist (`yume.akb`) scrolls and waves along a sine, and a finish flashes white; both step every 16 ms like the engine's sprite animations.
- The one-shot timelines of these models give a length of 3 ticks while their frames run to 50 or 55; they are played to their last frame, since the game waits for them to end.
- The models clip the whole picture to a frame layer, `トリミング枠`, whose opacity is 0. A stencil source counts by its shape, whatever its opacity, so the frame still cuts the picture to the screen.
- Their effect layers and shadows use the E-mote driver's blends that read the picture below (`bm` 0x100 to 0x10b: linear dodge, linear burn, overlay, hard light, soft light, color dodge, color burn, lighten, darken, difference, exclusion, luminance), from the driver's shaders. Both renderers draw them from a copy of the picture below.
- The mosaic is the driver's `bm` 0x10c: each cell takes the picture below at its middle. The frame's blend parameter gives the number of cells across the 2000 x 2000 picture the game draws a model into (80, so cells of 25 pixels), and the cells line up with that picture. For a scene screen model the picture lies 4 pixels lower than the model's origin would put it (cell edges at y 478, 503, ... on screen; x lines up as it is).
- On loading a scene screen model the game plays difference timelines 28, 0 and 13 (and 18 when byte 708 is 1) and then main timeline 0, which brings the model to its plain waiting picture. It places these models 26 pixels higher than a standing model at the same numbers, since it hands their position to the model rather than to the picture it draws.
- A layer whose key is empty (type 0) is not drawn itself, but its children are. The models keep part of the figure under a group whose keys are all empty.

## Not done yet

- Nothing known.

## Where things are in the executable

Addresses in `kimaten2.exe` of the build above. The code itself does not name them.

| What | Address |
| --- | --- |
| `Game.10` sub 4, scene start | 0x497410 |
| `Game.10`, Anneliese beside the protagonist (500, -930, size 0.35) | 0x45c170 |
| `Game.40`, standing models | 0x4c6000 |
| `Game.40` sub 8, move a model | 0x45aa00 |
| Standing model place and draw order | 0x4577a0 |
| E-mote: cut to a main timeline | 0x452ac0 |
| E-mote: timelines played on both files | 0x457d70, 0x45a760 |
| E-mote: stop the main timeline, a difference timeline | 0x457fe0, 0x457ec0 |
| E-mote: faces 0 to 13 | 0x458630 |
| E-mote: whether a main timeline plays (one-shots wait for it) | 0x48bda0 |
| Title menu: extras unlock bytes | 0x4be440 |
| Title menu: button jump | 0x4bed40 |
| CG mode: entry table, picture table | 0x575a78, 0x573488 |
| Button bar: button states (costume by byte 700) | 0x498640 |
| Button bar: slide out and in, pointer check | 0x49a6b0, 0x49a800, 0x49df50 |
| Button bar: pin setting (`MenuLock`) read and written | 0x426730, 0x426860 |
| Jump: start (skip picture, scene skip on) | 0x497290 |
| Click-wait icon: created, frames (heart or speaker) | 0x49c4a0, 0x4a1b70 |
| Scene screen: object, init, frame | 0x542c60, 0x4844b0, 0x484a50 |
| Scene screen: buttons, actions, held actions, finish | 0x4852f0, 0x486b10, 0x48a090, 0x48ab90 |
| Scene screen: pick without repeat, voice queue, voice now | 0x48ba00, 0x48b6b0, 0x48b8e0 |
| Scene screen: breathing, back to the waiting loop | 0x48bbc0, 0x48bb10 |
| Scene screen: button animation, buttons drawn, gauges | 0x48a940, 0x486600, 0x489740, 0x489870 |
| Scene screen: voice tables | 0x58bc50..0x58ea44 |
| Scene screen: pointer picture by tool and region, table | 0x486600, 0x53c0dc |
| Game pointer (`cursor.akb`): set, frame step, place | 0x4a27a0, 0x4a2ab0, 0x4a2b60 |
| Scene screen: dream mist scroll and wave, white flash | 0x47ce30, 0x47cef0, 0x489b10 |
| E-mote model: queue the next pose (`Game.40` sub 13), play a pose, step the models | 0x45a9a0, 0x452ac0, 0x456fc0 |
| E-mote model: load (timelines played on a scene screen model), place a scene screen model | 0x45a1b0, 0x4564b0 |
| Costume screen: open, set up, click, draw, close | 0x4795b0, 0x479740, 0x479920, 0x479e20, 0x479700 |
| Sprite animation task (runs once more than its 15 ms have passed) | 0x4186f0 |
| E-mote: `Pass` on both files (driver vtable +0x110), used by the fourth tool | 0x456d20 |

Addresses in the `emotedriver.dll` that comes with it:

| What | Address |
| --- | --- |
| Blend states, from a table of 13 | 0x10061860, 0x11fc3570 |
| Draw a sprite: blend state by `bm` (0x100 to 0x10f read the picture below) | 0x10061b20 |
| Pick the shader of a blend that reads the picture below | 0x10060390 |
| Shader blobs and their sizes | 0x10d32310, 0x1014fcf0 |
| Mosaic cell size from the blend parameter | 0x10060390 |
| Copy of the picture below, snapped to the mosaic cells | 0x10065ef0 |

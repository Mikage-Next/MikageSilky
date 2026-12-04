# きまぐれテンプテーション

English | [简体中文](kimaten1.zh-CN.md)

Japanese build with the official update 1.04. The runtime knows the game by `kimaten.exe` in its folder; the build described here is 2,039,808 bytes with SHA-256 `36148a0286bd9d31ceaec4323f4be987319bd759e68b5961c59c992b07b54700`. Program version 1.0.4.0, linked 2019-12-16. Engine profile: [engine-2017](../builds/engine-2017.md). Its own `Game` commands: [game-commands.md](../game-commands.md#きまぐれテンプテーション).

The game adds its own commands to the engine (native class 29); which of them return a value comes from the executable. The runtime reads the update's `update.arc` over the other archives, newest first. Its E-mote models are the kind of the sequel ([kimaten2.md](kimaten2.md)), and the calls that take the same arguments go through the same code. The screens are the game's own: the sheets, layouts and tables differ from the sequel's.

## Interface

The player and `silky-run snap` open it. Window, button bar, action menu, investigation, map and notebook are drawn from the game's sheets, with layouts and tables from the executable. The backlog, save and load screens and the settings pages are the engine's, as in [景の海のアペイリア](apeiria.md) (the same engine build).

### Title

- Six buttons along the bottom edge, and a second page of six for the extras. They drop in one after another, 100 ms apart, and bounce into place; a page that is left falls out of sight the same way.
- The heroine's face on the title changes every five seconds, picking among four of the five faces on the sheet, and fades over 16 frames.
- Sparkles drift over the title: 20 sprites of `Prism.akb`, moved by the effect's own random numbers. The seed is fixed, so a run repeats. They sit on layer 30 with plain alpha, above the title buttons, their hover pictures and the face (all on layer 1). The exe has no separate logo slide.
- Extras page: CG, scene and music need bytes 0xbba, 0xbbb and 0xbbc, Anne Viewer 0xbbd and the notebook 0xbbe (the story sets them); until then they are grey. 戻る always works.
- The notebook opened from the title shows the copy the scripts keep 1000 bytes higher, with a button that opens every entry (`archive00_p.akb`). Bytes from 1000 on are kept outside a game in `system.json`.

### Message window and button bar

- A band along the bottom, a colour fill with a diamond texture over it; its top is the saved window position, 505 by default. The text sits in a box from (280, 66) to (1120, 202) under the top, in 28 pixel cells and 36 pixel lines; the speaker name is one line above it.
- The bar is thirteen buttons: save, load, quick save, quick load, voice loop, jump to the next selection, backlog, auto, skip read text, skip all text, settings, notebook, and one that folds the others away. A cross hides the window. What each does, and when it is grey, is in [the table below](#message-bar).
- The fold button slides the bar down to y = 720 and back up to 682 over 12 passes at 60 a second. The exe does not block input meanwhile. It moves the twelve buttons in 12 equal integer steps, one per 15 ms animation pass (the first pass shows the start, the 13th lands on the end); the 15 ms is inferred from the constructor and from the sequel's identical rule.
- The notebook button blinks when the notebook is unlocked (`Game.10` sub 15): cell 11 of `message_p.akb`, five rounds of 400 ms (lit, off, lit, off, lit). The button's tooltip balloon shows above it for the whole blink, and above any button the pointer is on while the tooltip setting is on (the balloon is built from pieces of `message_p.akb` and sized by its text, 18 pixel cells).
- Greyed buttons follow live state every frame, by rules in the exe: history needs log lines; save is grey while a scene is replayed (h69) or h70 is set; load also needs some save slot; quick save is grey in a replay; quick load needs a quick save; the notebook button follows byte 899. The map's bar greys the same way and its buttons act when pressed. The option list keeps the inputs in its own fields: +0x8a4 is h69 (scene replay), +0x8c4 is h70 (no script or engine code ever writes it, so it stays 0), +0x6a4 means some save slot exists (slots 0 to 119) and +0x724 means a quick slot exists.
- Skip mode (any of the skip buttons, not only scene skip) ends a message wait after the skip delay, but it does not end the animation and effect waits: they are blocking loops that watch only their own animations, and no key or click ends them. The `Game.1000` strip wait is a timer after its wipe with its own keys, and skip mode does not touch it. Ours matches: the waits of `Game.10`, `40`, `999`, `1001`, `1002` and the e-mote fades ignore skip and clicks, and `Game.1000` ignores skip.
- Scene skip (the jump button) never shortens a wait that is already running. It only stops the guarded calls from starting and drops the 1 ms sleep inside loops; ours sets the same state, so the guarded calls are skipped during it.
- The click-wait bat is four frames of 200 ms at (1126, window top + 90).
- Buttons show the game's tooltips in the information line.
- `Game.14` marks an auto save point.
- Save thumbnail: the exe renders every layer into the snapshot (a selection screen with its buttons, the bar and the window as drawn) and hides nothing. A selection screen allows the capture when it starts, and its bar's save and load take it before the save screen opens, so the thumbnail shows the selection screen. The save writes it shrunk to 192 by 108 (halftone, rows stored bottom up). Ours takes the thumbnail from the screen as drawn when one of the five selection screens (action, area, extra, item, map) is up. Under Wine a thumbnail saved from the action menu correlated 0.90 with a shot of the action menu and 0.37 with a shot of the message. The save screen itself is opaque: nothing of the action menu, window or bar shows behind it, and closing it with a right click restores the screen exactly.
- Ctrl and Shift: at the action menu holding either does nothing. At messages Shift is like no key and Ctrl skips. A line's voice: the script's voice call only sets the file; the window plays it when the line starts, and not when Ctrl is held then or skip mode is on. Ours does the same. Under Wine every voiced line started with Ctrl held played no voice, and every other one played.

### Action menu

`Game.42`: up to four large buttons (look around, talk, move, present evidence), packed into the first positions of `actselect.area` in that order; the script turns a kind on with bytes 0 to 3. A skip button at the lower right shows once the skip tutorial is unlocked (byte 0xbbf) and answers 100. The system buttons along the bottom (the same eight on every investigation screen) open the engine's own screens. Pointing at one of the four large buttons only shows the heart marker; the information line stays empty (the exe's hover code leaves the help text to the skip and system buttons).

The skip button shows the tutorial the first time (byte 0xbc0), then asks to confirm (`dialog.area`, `dialog_p.akb`, row 5); Yes answers 100. The tutorial (`TUTORIAL.AREA`, `MOVESKIP_TUTORIAL.AKB`, `OKbotton.akb`) plays `ses_009` and fades in and out over 8 frames. Its OK button makes no sound. In the confirm dialog Yes plays the OK sound and No plays `ses_002`. `tutorial01.akb` is a different tutorial (dragging keywords) that the skip button does not use.

### Investigation

`Game.41` lays a hotspot picture (`.carea`, one byte a pixel) over the background. The hotspot under the pointer is tinted pale yellow and the help line reads 「ここを調べる」. A press answers the hotspot's number; the back button, right click and Escape answer 100.

### Evidence choice

`Game.46` shows the pieces of evidence held (bytes 224, 231, 212, 213 and 138 switch the five on), packed into the first positions of `itemselect.area`. A press answers the piece's number from 1. Only the system buttons leave the screen. `Game.47` shows one or two evidence cards over the picture: they fade in over 12 frames, stay 128 frames and fade out over 12, with the script waiting.

### Option list

`Game.45` turns the options the script registered into a list of bars, four to a page with up and down bars to turn pages, for the talk and look menus. A press answers the number the script gave the option, plus one; the back button and right click answer 100. The labels are the strings the option bodies leave; a conditional option list comes as several runs before the selection and keeps the script's numbers. Compared with the original's first list in 02_B-2 (one bar, one option): the bar's position, size, emblem, texture and both colours (near black at rest, magenta under the pointer) match within one level of 255; labels are centred by 24 pixel cells but drawn with the message window's 28 pixel cells, and sit one pixel lower than the message window's selection text. The remaining text difference is the glyph shapes of the font used. Escape and right click close the list with 100 as in the original; `Game.45` takes no argument. In the original capture the history and load buttons were grey in this list; the headless frames leave them lit because no context is given. The list's own bar has its own rule: it greys the sixth button (quick save) for a locked notebook, and quick load and the notebook button are never grey there.

Option n is on while byte 7500 + n of the raw area is 1; the script's option wrapper sets bytes 7500 to 7563 to 1 (with st.r8) before it opens the list, and options that are not available clear theirs. Any other value draws it in grey text (128, 128, 128) with no hover, no sound and no result. A pressed bar shows the same text colour and baseline (28) as at rest, as in the exe.

### Map

`Game.43`: the six rooms (101 to 103 on the first floor, 201 to 203 on the second) as cards, an information line naming each, and the menu buttons. A room whose byte (0 to 5) is 0 is locked. Pressing a room answers 1 to 6; the back button, shown when the call's argument is 1, answers 100. A room not yet looked at (byte 810 plus its number) shows a plain card on hover. The menu's notebook button opens the notebook screen, as on the other bars. The pictures and the information line fade in and out over 12 frames; leaving stops the voice channel. The map and the other selection screens set bit 0 of the message window's flag word when they start (if h69 is 0) and clear it after leaving; the map's exit clears bit 1 (snapshot taken) first. The word only says whether a system screen may take a snapshot of the screen, and nothing else reads it, so there is nothing visible to port. Right click and Escape answer 100 at once when the argument is 1; with 0 they follow the right-click setting.

### Notebook

The 捜査手帳 lists 36 entries on three pages of 14 rows. An entry opens its page (`archive_w01.akb` and on) under a title picture. A tall page scrolls with the wheel (10 pixels a notch) or by dragging the scroll bar. Each entry has a byte (900 and on): 0 locked, 1 read, 2 or 3 new; opening a new entry reads it. One entry holds a recording, played from a button over its picture: five lines in turn (`kt_b0155`, `kt_c0201`, `kt_b0156`, `kt_c0202`, `kt_c0203`). The background and page fade in and out over 12 frames. No `Game` command opens the notebook: the script announces it with a notice, and the player opens it from the bar, the map's menu or the title.

The bottom row has six menu buttons (settings, sound, history, save, load, notebook). The notebook's own button is the current one: lit (row 2 of its picture) once byte 899 is set, grey before, and pressing it does nothing. History and load are grey as on the bar. Opened from the window's bar, the first five buttons close the notebook and the window opens what they stand for (the sound button opens the settings on their sound page). The wheel scrolls only a page that is tall enough, wherever the pointer is; with nothing open it does nothing (and does not reach the message behind).

The keys put the pointer on another element (the help line follows the hover; nothing else happens, no sound). The focus is the element under the pointer; from none, every key first goes to the first row. Ids are the area file's: rows 0 to 13, up arrow 0x100, down arrow 0x101, thumb track 0x102, back 0x200, page back 0x300, page forward 0x301, recording 0x400, unlock-all 0x500 (title copy only), menu buttons 0xf00 to 0xf05.

| Key | From | To |
| --- | --- | --- |
| Up | row n | row n-1; row 0: page back |
| Up | down arrow, back, menu button | up arrow, down arrow, page forward |
| Up | up arrow | unlock-all (title copy), else nothing |
| Down | row n | row n+1; row 13: page forward |
| Down | up arrow, down arrow | down arrow, back |
| Down | page back, page forward, unlock-all | row 0, first menu button, up arrow |
| Left | up arrow, down arrow, track | page back, page forward, row 0 |
| Left | back, unlock-all | notebook menu button, page back |
| Left | menu button n | menu button n-1 (none from the first) |
| Right | any row | up arrow |
| Right | page back, page forward | up arrow, down arrow |
| Right | menu button n | menu button n+1; the last: back |

The keys always move the pointer, whether or not the target can be pressed. A key with no entry in the table does nothing (from none it still goes to row 0). Enter presses what the pointer is on, as a click does.

The help line is written in 16 pixel cells at (668, 695), white glyphs with a black edge, smaller than the cell (see the edged text below for its ink against the original).

### Notices

`Game.44` queues a string (sub 0), shows the queue (sub 1), takes the strips down (sub 2), clears the queue (sub 3) or answers whether strips are still up (sub 4). A notice is a small pink strip, such as 「捜査手帳」が解放されました, that slides in from the right edge, stays four seconds and slides out. The strips of one batch are as wide as the longest; the older ones step down to make room. A strip is 48 pixels of sheet with a 35 pixel pink bar, at 50 pixel pitch from y = 32; its pieces are copied over each other (no seams) and the text is white with a black edge in 20 pixel cells (see the edged text below). The batch of six notices after the notebook unlock is 448 wide (19 cells). The slide, the step down and the four seconds are frame counts in the exe, so the original's speed follows its frame rate; in the Wine run the strips of a batch started 100 to 200 ms apart after each arrival, which ours (60 frames a second) does not reproduce.

## Buttons and menus

### Message bar

Cells of `message_p.akb`: x = 682 + 44 × id, y = 440 + 36 × row (row 0 normal, 1 hover, 2 on, 3 grey); the fold button sits at x = 1210 and the cross at (682, 584 + 33 × row). A button that is on or grey ignores the hover. Every button has a tooltip, the cross too (「メッセージウィンドウを非表示にします」). In the table "skipping" is skip-all or the jump (the engine has one skip flag for both), "fast" is read skip over a line already read, and "busy" is either of them at a message (not at a selection in the window).

| Id | Button | Grey when | Press | Sound |
| --- | --- | --- | --- | --- |
| 0 | Save | busy, replay | save screen | OK |
| 1 | Load | busy, no save, replay | load screen | OK |
| 2 | Quick save | busy, replay | quick save | `ses_003` |
| 3 | Quick load | busy, no quick save, replay | quick load | `ses_004` |
| 4 | Voice loop | skipping, fast at a message; on while `/Config/Voice/Loop` | flips it | OK |
| 5 | Jump | skipping, a selection, replay, h68, fast, an unread line | jump | OK |
| 6 | History | busy, no log lines | backlog | OK |
| 7 | Auto | skipping, fast; on while auto read | flips `/Config/AutoRead` | OK |
| 8 | Read skip | skipping; on while `/Config/OneMes` | flips it | OK |
| 9 | Skip all | fast; on while skipping | flips the skip flag (ignored while the jump runs) | OK |
| 10 | Settings | busy | settings, on the page last left (`/Config/TopPage`) | OK |
| 11 | Notebook | skipping, fast at a message, replay, byte 899 off | notebook screen | OK |
| 12 | Fold | skipping, read skip | folds or unfolds the bar | OK |
| 13 | Cross | never | hides the window | cancel |

A grey button plays nothing and does nothing. `/Config/OneMes` is the read skip (its button and the menu item call it 既読スキップ), not a one-message mode. Read skip is a mode: at unread text it stops but stays on (button 8 lit, fold grey) and goes on by itself at the next line read before; turning it on unfolds the bar; a right click at a message, or a selection (unless skipping is kept after choices), turns it off. The jump shows `skip.akb` over the screen while it runs, passes read lines at once, and ends at unread text or at a selection. Ours matches all of this.

Checked under Wine: the cross's tooltip and cancel sound; quick save asking nothing and playing no OK sound; the settings button's OK sound and the page kept on leaving; skip all greying every button but 9 (lit); read skip on an unread line lighting 8 and greying only the fold (the exe redraws the fold about 1.4 s later, ours at once).

### Selection bars

The action menu, investigation, evidence choice, option list and map have the same eight system buttons, with their help line at (716, 695). The grey rules are in the window section above.

| Id | Button | Press |
| --- | --- | --- |
| 0 | System | settings, system page |
| 1 | Sound | settings, sound page |
| 2 | History | backlog |
| 3 | Save | save screen |
| 4 | Load | load screen |
| 5 | Quick save | quick save (`ses_003`) |
| 6 | Quick load | quick load (`ses_004`) |
| 7 | Notebook | notebook screen (the evidence choice's help says 「アーカイブを開きます」) |

The other buttons play the OK sound; in the option list all eight play OK. Under Wine the sound button opened the sound page and the system button the system page, and with byte 899 at 0 the notebook button was grey (no hover, no sound, nothing opened), as in ours. The map's notebook button opens the same notebook screen as the other bars; under Wine it took the hover, played the OK sound and opened the notebook, and a right click closed it with the cancel sound and left the map exactly as it was. The notebook's six menu buttons are buttons 0 to 4 and the notebook itself (help 「捜査手帳を開きます」).

### Title buttons

Every title button plays the OK sound. Main page: new game; continue (needs the record of the latest save); load (needs some save); settings (on the page last left); extras (turns the page); quit (asks first). Extras page: CG, scene, music and viewer answer 257 to 260, the notebook opens the notebook screen, and back returns to the main page. The arrow keys move the pointer: from no button every arrow goes to the first one; from a button, left and right step along the row and stop at its ends, and up and down do nothing. Under Wine the main page's steps were x = 245, 415, 578, 711, 834, 998 at y = 683, as in ours.

### Menu bar and keys

The exe's window has a Win32 menu bar (resource 105):

| Menu | Item | Does |
| --- | --- | --- |
| 終了 | ゲームの終了 | quits the game |
| 終了 | タイトルへ戻る | returns to the title |
| ウィンドウ | 最小化, 最大化, 元のサイズに戻す | the window's size |
| ウィンドウ | ウィンドウ設定 | window settings |
| メッセージ | 既読スキップ | flips `/Config/OneMes` |
| メッセージ | 文章自動再生 | flips `/Config/AutoRead` |
| 環境設定 | (no items) | settings |
| ヘルプ | 電子マニュアル | opens the manual in the game folder |
| ヘルプ | バージョン情報 | version window |

Keys (accelerator table 108): Alt+F4 quits, Alt+Enter switches between full screen and a window, F1 flips auto read (no sound). Both were confirmed under Wine. Ours takes F1; our player has no window menu and no Alt+Enter for this game. The window's close command does what ゲームの終了 does; clicks on the window icon are ignored. Menu 103 belongs to a debug build and is never loaded.

### Kept from one run to the next

- Full screen: the exe keeps the window's mode in `/Screen/Status` (1 windowed, 2 full screen, 3 minimised), written whenever it changes, and posts its full screen command at start-up when the value is 2. The settings screen has no choice for it (only the menu and Alt+Enter change it). Ours keeps the same flag and starts full screen from it; leaving full screen through the system keeps windowed for next time. Under Wine, Status 2 showed a 1280 by 739 window for about 0.9 s (the exe's own loading) before it went full screen; ours switches as soon as the window is up. Status 3 starts in a window, as in ours.
- Continue: lit by the latest-save record. A save to a numbered slot or the quick save sets it (the auto save does not); deleting that slot, or clearing all, clears it, even while other saves are left. Under Wine, saving to slot 3 and then quick saving set it twice, and deleting only the quick save left Continue grey after a restart. Saves made before ours kept this record leave Continue grey until the next save.
- The bar's fold state is kept in `/Config/MesWnd/WndOpen`: the fold button writes it, and the window takes it up when it opens or a save is loaded. Turning read skip on with button 8 unfolds the bar without writing it.
- Read skip is `/Config/OneMes`. The value stays in the file, but neither a new game nor a load starts read skip from it (a load writes 0). Right-click mode 3 turns it on or off like button 8, but leaves the bar folded if it was; under Wine the read line passed, the skip stopped at the unread one, and the file kept OneMes 1 and WndOpen 0.
- A press shows row 2 while the button is held and row 0 when it is let go; the hover row comes back at the next hover check (under Wine 0.4 s later, after a quick save; ours at the next frame).

### The jump under Wine

From a save with two read lines ahead: the skip picture went up (`skip.akb`, type 2, priority 75), the read lines passed, and at the unread line the jump ended. The exe then saves to slot 121 and loads it again at once, so that line starts over and waits; ours ends in place at the same line. A second jump with that line read ran on to the action menu. Skip all pressed during the jump did nothing (the exe leaves the jump running while the scene skip setting is on); ours ignores it too.

Under Wine the bar's load button was grey right after loading the test save. The exe greys it by a "some save exists" variable kept with the saved variables, which the built save had at 0; ours looks at the slots, so with real saves the two agree.

## E-mote

The models are the sequel's: `_h0007` with faces 0 to 7 and `_h0813` with faces 8 to 13, two files per costume, opened by the same key. The game hands the driver its positions the other way round to the sequel: a positive x moves right, a positive y down.

- `Game.10`: the companion beside the message window, at size 0.35 and (-542, 400), fading in over 16 frames. Subs 6, 7, 8, 9, 11, 12, 13, 16 and 17 work as in the sequel. Sub 10 wipes the window's text, 14 takes the whole window away and 15 holds the script for two seconds and blinks the bar's notebook button (the notebook's unlock). Sub 18 is the driver's Skip: it snaps the running motions of every part of the model to their ends. Scene skip never calls it and the story does not either.
- `Game.40`: standing models by slot, with x by slot (0, -400, 400) and y from the size, so the feet stay on one line. The sequel's subs apply, plus 17 (the extra timeline alone), 18 (Skip, as in `Game.10`), 21 (stop the mouth) and 31 (clear the cache of mouth tracks); sub 16 hands over the mouth track of the voice that just started. Sub 100 flashes a slot white while the old model fades out and the new one fades in.
- `Game.48`: the one-file CG models of the update, shown over the background (`hg010200_0` is `hg010200_0.psb`). 0 loads one (fading in over 32 frames), 1 sets the face, 15 the main timeline, 2 waits for the fade in and 3 fades it out and removes it. Their place was found by laying the model's first picture over the still picture of the same CG.
- Voice-timed models: `Game.1007(file)` reads a `.vo` file, a list of changes made a set time after a voice line starts: a standing model put up or taken away in a slot, or the companion changed, fading over 12 frames (16 for the companion). Records of kind 2 (pictures laid in a layer) are used by no file of the game.

The y origin of a model (350 on screen) was fitted on one screenshot of the game, not read from the executable.

## Effects

- `Game.1000`: a line of text, a picture strip, wiped in through a rule picture (hold, frames, rule, height, width, y, x); the script waits for the wipe and then its hold. Enter, Ctrl or a click cuts it short; skip mode does not.
- `Game.999`: a picture laid over the screen. 0 fades in the picture on screen over eight frames, 1 fades it out, 2 shows it at once, 3 puts it away.
- `Game.993`: screen shake (0 resets, 2 sets the mode, 3 starts, 1 stops).
- `Game.961`: a long voice on a channel of its own that the next message does not cut; sub 1 stops it.
- `Game.1001 (type, action)`: a looping screen effect. Action 0 starts it, 1 stops it at once, 2 stops it gracefully (each sprite finishes its lap). Types 0, 1 and 4 are soot specks drifting up (1 adds a dark haze wiped in through rule 61, 4 uses the other tile). Type 2 is a darkening pulse; 3 adds two waving copies of the screen. The waves share one phase that grows by 1 for each copy drawn (2 a frame); the copies' own row steps are 1 and 2 degrees. The soot makes a batch of 4 specks (40 for type 1) every 16 to 19 frames; a speck made while none is alive starts at once, the others after up to 99 frames. Types 6 and 8 and the frame counts of `1002` sub 2 were checked against the exe and match. Type 5 is a red room with three bobbing lights. Type 6 makes the lights swell, plays a sound and waits. Type 7 is a turned and doubled screen with streaks. Type 8 is an eight-picture film. The effect loops until stopped and the script does not wait, except for type 6. When an effect starts it takes one copy of the base background picture (no overlays, models or window) and uses it for the whole effect: type 7, the waves of types 2 and 3, and `1002` subs 3 and 6.
- `Game.1002 (arg)`, the sub on top: 1 a text strip over black, revealed in 255 pieces; 2 flashes (arg 0 to 3); 3 a zoom from 1.2 to 1.0; 4 a flash, then a CG fades in and becomes the background; 5 the same with eff09; 6 two pictures in turn. All of them make the script wait.
- Types 2 and 3: the darkening picks its depth (128, 64 or 24 of 255) again at the start of every 136 frame lap. The original draws the pick from the clock, ours from the stage's generator. Black sits at depth 8 (so it is over the standing models and under the companion) and the waves at 1 and 0. Type 5's red room is the displayed screen, under the models and text; stopping the effect leaves it until a sub 4, 5 or 6 copy replaces it.
- `1002` sub 1: a black layer waits 128 frames, then fades to black over 128 while the 255 strip pieces are laid. The black is a sprite at depth 0, the depth of the last standing model slot (the sort puts the lower depth first, and a tie keeps the older sprite first), so it lies over the background and under the models of the slots in front. The standing `Game.1000` text strips are copied into the background layer when their wipe ends, so the black darkens them with the rest: in the Wine capture the strip band darkened with the same curve as the rest of the screen (on the right edge, away from the pieces, the band stayed within 3 levels of the rows above it while both fell from 255 to 0). The pieces and the template have the default depth -1, which keeps a sprite out of the depth list; they go on the background layer, which the end of the effect clears to black. Over or under the black makes no difference to the picture (the pieces are black), so ours puts them at -1, under the black and the models. Ours: black 0, pieces -1.
- `1002` subs 4 and 5: the under picture wipes in over 4 frames and the over one over 6. The loaded background then replaces the screen and the over picture fades out in 64 frames. Sub 4 arg 0 uses `eff02` (rule 305) under and `HG011100_02` (rule 35) over; arg 1 uses `eff08` (311) and `HG011100_03` (34); sub 5 uses `eff08` (311) and `eff09` (34).
- `1002` sub 6: `HG011400_01` fades in over 128 frames. `HG011400_02` waits 160, then wipes in with rule 45 over 12. The background copy waits 184 and fades in over 128, ending at frame 312; then all three go. The two pictures lie at depths 0 and 1; the copy is the script's layer 6, which the scripts keep at depth 12 (they set it to 0 for some scenes and back to 12), so it comes over the standing models and under the companion.
- Depth and blend of the effects come from the exe: an effect at depth 3 or below draws between the standing models, one from 4 to 36 over all of them and under the companion model (depth 37; its leaving copy is 36), the rest over everything. Lights, film and the flashes and pictures of 1002 blend additively; the rest use plain alpha.
- A flash on a model (`Game.40` sub 100) runs the model's colour byte from 0x80 (unchanged) to 0xff (each channel doubled, clamped) in integer steps over the flash's frames. The draw multiplies each colour channel by twice the byte over 255 and leaves alpha alone. The old model goes 0x80 to 0xff over n frames, then fades out over n; the new one starts at 0xff, fades in over n, then goes back to 0x80 over n. Ours multiplies each mesh's colour as it is drawn, clamped to 1 before it blends, as the original's pixel shader does; the opacity of a fade works on the finished picture.
- Models that leave: ghosts keep animating, as in the exe. Standing models that leave (`Game.40` subs 3 and 4) fade and slide 48 pixels (slot 1 left, slot 2 right).
- Scene skip: effect calls are skipped when `/Config/SceneSkip` is 1.
- `Mouse.4` returns the mouse's wheel counter (+1 per notch away from the player, -1 towards) and `Mouse.5(n)` sets it. The voice-wait function clears it and leaves its wait once it is not 0.
- `Game.989`: acts only when flag 89 is set. No script sets it, so it does nothing.
- `Game.35`: only sub 2 is used by the scripts. It resets an object we do not have, so it does nothing here.
- Nothing to do: `Game.1003`, `1006.11`, `1010`, `1011`, `10008`, `10009`, and the engine calls of the window set up that the game's library makes.

## Extras

CG, scene and music modes (`Game.30` to `Game.32`) are tabs of one screen: a press on a tab changes the mode without going back to the script. Clicks play `ses_001` (OK) or `ses_002` (cancel) by mode. A right click on the CG and scene modes leaves.

- CG mode: 32 entries of 261 pictures on three pages of 12, each with a seen count, and the completion in per cent. Picture `i` is seen when bit `i % 8` of byte `3300 + i / 8` is set; the runtime sets it when the picture on screen matches a row of the table, as the engine does. Registration stops while the flag at +0x8a4 is set (by the OMAKE and SCMODE scripts). An entry opens a grid of its pictures, and a click shows one full screen.
- Scene mode: eight scenes, seen when bytes 3101 to 3108 are set. A press answers the scene's number from 0 and the script plays it.
- Music mode: 24 tracks, heard when bytes 3051 to 3074 are set; eight rows with a scroll bar, and the music volume.
- Each mode's unlock button asks first, then sets every byte of its mode.
- Anne viewer (`Game.33`): the model over `bg004` with twelve outfits (bytes 3010 and on open them), fourteen expression cells, the poses of an outfit, a size slider, a list of 180 motions with a scroll bar, a blush toggle and a button that hides the others. It answers -1 when left. The buttons fade over 16 frames. A model swap fades the old one out over 12 frames and the new one in over 12; the viewer takes no input during the fades. The wheel counter keeps counting notches during a fade; once the fade is over the list moves once by five, up or down by the sign of the net count (up and down cancel). Picking the playing motion plays it again, and some motions stop the main timeline first. The old model's fade curve is the effect stage's. Picking the outfit already worn swaps the model like any other (fade out, load, fade in) and so ends the main timeline, while the face, blush and pose stay. The wheel moves the list by five rows even while the buttons are hidden; only the unlock question takes it. The labels are white glyphs with a black edge one pixel wide in fixed cells: 24 pixels for the motion rows, 16 for the help line at (648, 696), drawn like every edged text of the game (see below). A press on the scroll bar jumps the list to the pointer only when it lands outside the knob (35 by 50 pixels); the drag then sets the list to the pointer's height whenever that maps to another position than the press did, with the tracked position held at 0 or above.

## Staff roll

`Game.990`, sub 0 after the normal endings and sub 1 after the true one, differ in the strip, the cover colour and the track. A card shows behind a cover for eight seconds; from 13 seconds the strip (1280 x 3080) rises from the bottom edge at an even speed until it has gone by at 107 seconds. The call answers 1 when the roll is over. A press ends it early, but only while bit 11 of global 55 is set, as in the original.

## Compared with the original

Frames of the first action menu and the first map (second chapter) were compared with screenshots of the original at the same pointer positions (menu: look, move; map: rooms 101 and 102; plus the frame right after pressing Move). The backgrounds differ (the reference save loads a different scene), so only the interface pixels were measured: over the pixels the interface draws opaquely the map matches to an RMSE of about 3 to 5 (floors, cards, crown and wings, locked card, title, back button, information line), and the menu buttons, heart marker, pressed state and title match as well. One difference was found and fixed: the menu wrote a help line when a large button was hovered, the original does not. The history button is grey in the reference only because that save has no backlog. A right click on the map did not cancel in the reference run; the exe's handler answers 100 when the back button is on, so that is taken to be a test artefact (the click may have been missed) and was not copied.

The notebook (opened from the action menu's bar, six entries new, the rest locked) was compared with frames of the original in the chrome areas: the list column, the new and locked markers, both page pills and arrows, the title area and the lower bar match to an RMSE of about 1 (top) and 4 (the whole bottom strip, which keeps an edge-blur difference on the bar's frames in the reference that the pixels of our sheet do not reproduce). Fixed from that: the notebook's own button is lit instead of grey, history and load grey as on the bar, the help line's place, size and black edge, and the key focus (the same four keys, Right then Left then Down give the original's help lines and outlined first row). Opening takes the same 12 frame fade.

The effects were compared under Wine by overall and cell luminance curves (the original ran 11 to 35 frames a second, depending on load): types 0, 1, 2, 3, 4 and `1002` sub 1 match. `1002` sub 3 is too short for the capture to resolve. Types 5 to 8 and subs 2, 4, 5 and 6 were not captured, so they are not compared.

## Edged text

The notice strips, the notebook's help line and the Anne viewer's rows and help line share one text routine. It takes a cell (24, 20, 16 pixels; half as wide for half-width characters) and the top left of the first cell. It makes a GDI font from the config's face (`/Font/Face`, default MS Gothic, Shift-JIS character set) with height and width taken from the cell: a normal font has the cell's height, half its width as the average character width and weight 400; the font the edged text uses has two pixels less height, two less than half the cell as width, and weight 700. The height is given as a positive number, so GDI takes it as the font's cell height, its ascent plus descent by the font's Windows metrics, and not as its em. MS Gothic's ascent and descent (220 and 36 in an em of 256) add up to its em, so with it the em is the height. A glyph is read as a grey bitmap from the font and placed in a box the cell less two pixels, with its baseline at the font's ascent. The edge is the glyph drawn eight times around the colour glyph, which sits one pixel in from the box's corner. So with a cell of 20 the font is 18 pixels high, in bold, and the colour glyph starts at (1, 1) of the cell.

Ours draws these screens the same way: the font is fitted so that its Windows ascent plus descent fill the cell less two, at a whole number of pixels per em as GDI does, with the baseline at its scaled Windows ascent (a font without those tables takes the height as its em), the glyph is smeared one pixel to the right for the bold (fonts without a bold face are emboldened that way), the edge is the same smeared glyph eight times around, and the colour glyph starts at (1, 1). The width the exe asks for is not followed; ours keeps the glyph's own proportions. The word that selects bold (bit 0), the edge (bit 1), another draw mode (bit 2) and a shadow (bit 3) is script global 29: the engine's globals are a table of 32 byte values, and the text routine reads global 29's value. `START.mes` sets bits 0 and 1 and nothing else, and no other script writes it, so the text is bold and edged, as ours draws it (confirmed under Wine). The other edged text (message window, option lists, balloons) still has its own measured sizes.

Ink of the help lines and the motion rows, original under Wine against ours (ink is the colour glyph with its dark edge; measured from hovered minus unhovered frames; ours with the IPAGothic test font, before and after the cell height rule):

| Text | Original | Ours before | Ours now |
| --- | --- | --- | --- |
| Notebook help, 16 px at (668, 695), 【アンネリーゼ】を閲覧します: ink | x 674 to 888, rows +1 to +14 | x 677 to 891, +0 to +15 | x 677 to 890, +0 to +14 |
| Anne viewer help, 16 px at (648, 696), アクションモーションを再生します: ink | rows +1 to +14 | +0 to +14 | +0 to +13 |
| The same: colour | x 651 to 898, rows +2 to +13 | x 651 to 901, +2 to +13 | x 651 to 900, +2 to +12 |
| Motion row 0, 24 px at (1005, 162), アクション001: colour | x 1008 to 1156, rows +3 to +17 | x 1009 to 1157, +3 to +20 | x 1009 to 1156, +4 to +18 |

The Wine prefix has no MS Gothic, so the original most likely drew with IPAGothic too, whose Windows descent (401 in 2048) is deeper than its em leaves, which is why the 24 pixel rows were three rows too tall before. What is left is a row here and there and the notebook line's three pixels to the left: the font's rasterization and the narrower width the exe asks for, not the sizing. With MS Gothic the rule gives the em the old sizing used.

## Quick slots and the replay question

- The exe has ten quick slots (100 to 109), a stack with the newest at 100: a quick save moves every slot down one place (109 is dropped) and writes 100. Quick load reads 100. The save and load screen lists them as "Q.Save 01" to "10", newest first. Auto saves are the same kind of stack at 110 to 119, newest at 110. Ours: a quick save renames `quick` to `quick02` and so on up to `quick10` and writes `quick`; quick load reads `quick`; the quick tab lists all ten. The quick buttons grey by their own flag (+0x724, some quick slot exists), not by the slot number.
- A right click or Escape at a message while a scene is replayed (h69 is 1) asks "return to the scene list?" (dialog 7). The box is 605 by 276 at (338, 115) with the dim layer over the whole screen, the question line, a yes button at (494, 295), a no button at (694, 295) and a tick box at (660, 351) that stops the question (the setting `/Config/Dialog/07/Enable`; with it off the right click leaves at once). The areas are in `dialog.area` (0 yes, 1 no, 256 tick box). Yes ends the replay: the message wait answers 1, which the scene script takes in G 16 as the sign to return. No and right click close the box. Yes plays the interface's OK sound (`/Config/Sound/OK`, `ses_001`), and no, a right click, Escape or Delete its cancel sound (`/Config/Sound/Cancel`, `ses_002`). The box (dim layer included) fades in over 12 frames, taking no input meanwhile, and goes at once when closed. Enter and keypad Enter press the button under the pointer and nothing else; Space does nothing (the dialog leaves its Space key empty); the arrow keys move the pointer onto the buttons. Under Wine the box faded in over 12 frames and went at once on Escape, no and yes; yes played the OK sound and returned to the scene list, no and Escape the cancel sound; Return with the pointer on no closed it with the cancel sound, and Return or Space away from the buttons changed nothing. A right click at a message first turns off read skip, auto or skip mode, or shows a hidden window, and asks nothing then. The other screens of a replay ignore a right click.

## Skip, effect speed and right click

- The `Game.40` sub 18 argument is the slot (`+0x2ac`), like the other `Game.40` subs.
- The blink wait of `Game.10` sub 15 is five fixed 400 ms pauses and cannot be skipped or clicked through. The `Ui` waits hold the same way. A `Screen` fade does nothing with scene skip on, for a fade out of a screen that is covered already, or for a fade in of one that is not; otherwise it runs at least one frame and ends on no click.
- The effect speed setting (`/Config/DisplayEffect/Speed`) scales the effect timelines that are waited on: 1 halves each key's frames (at least one) and the first wait, 2 plays them in one frame, 0 leaves them. A timeline nobody waits on stays at full length.
- Right click on the action menu, investigation, evidence choice, option list, map (without a back button) and extras follows `/Config/System`: 0 puts the buttons away with the cancel sound (the next right click brings them back), 1 flips auto-read, 2 opens settings, 3 flips read skip (`/Config/OneMes`), 4 loads if a save exists, 5 saves. While a question or page is open, or the screen is leaving, right click only closes that.

## Notices and blink compared

The notice strip (geometry, rows 32 to 66, width, pitch, removal order bottom up, text place) and the notebook button's blink (rhythm and target) were compared with frames of the original under Wine. Fixed from that: the strip showed seams (the pieces were blended over each other), the text was thin and without the black edge, and the bar had no tooltip balloon (the original shows it above the notebook button while it blinks). Not matched: the original's frame rate varied during the run, so slide times differ by tens of milliseconds.

## Headless routes

`K1_ROUTE` lets a headless `silky-run snap` reach every ending (`05_bad1`, `05_bad2`, `05_03_5` with `ed00`, `06_2`, `06_1` with `06_TRUE` and `ed01`, `06_BAD3`). Use it with `--path 0`. Entries are separated by `;`.

- `sel=LABEL,...`: at a talk list, takes the first listed label that is found. Other lists go as before.
- `KIND@SCRIPT=N,...`: forces the result of a screen (`actmenu`, `area`, `exselect`, `item`, `map`) in that script, one per screen in turn.

Routes for `sel=`:

| Ending | Labels |
| --- | --- |
| bad2 | 耐える,断じてイチャイチャしない,振り払う,可愛いおじさん,あまり読まない,これ以上は近づかない,その場に腰を下ろす,声をかけつづける |
| ed00, 06_2 | 耐える,ここではイチャイチャしない,振り払う,実はまだ……,参考になります,漫画の好みを聞いてみる,知っていると答える,可愛いおじさん,あまり読まない,これ以上は近づかない,その場に腰を下ろす,声をかけつづける |
| true | 抱きしめる,ここではイチャイチャしない,振り払う,これ以上は近づかない,その場に腰を下ろす,声をかけつづける |
| bad3 | 抱きしめる,イチャイチャしていく,振り払う,実はまだ……,参考になります,漫画の好みを聞いてみる,知っていると答える,可愛いおじさん,あまり読まない,これ以上は近づかない,その場に腰を下ろす,声をかけつづける |

The earlier `03_03_c-3` loop was the picker, not the port.

## Where things are in the executable

Addresses in `kimaten.exe` of the build above. The code itself does not name them.

| What | Address |
| --- | --- |
| `Game` dispatcher (vtable 0x53d328) | 0x496800 |
| Window: shared init, window init, colour fill | 0x470f00, 0x4755b0, 0x475830 |
| Window: text box reset, begin message and position, update | 0x475a00, 0x476680, 0x476be0 |
| Window: hide and close, typewriter, name draw, name parameters | 0x475ff0, 0x478f60, 0x477960, 0x541ec0 |
| Window: `Game.11`, button state (reads h69), draw a cell, hover | 0x496fa0, 0x472350, 0x472740, 0x471a30 |
| Window: area updates, skip toggles, scene skip | 0x477500, 0x478130, 0x471260 |
| Window: bar slide down and up, fold button handler, `Game.10` sub 15 blink | 0x4731a0, 0x472e30, 0x473500, 0x473bc0 |
| Window: open and close, tooltip balloon | 0x471bd0, 0x471cf0, 0x472950 |
| Window: open save, load, backlog, settings, notebook | 0x4c00d0, 0x4c0100, 0x4bffa0, 0x4c0130, 0x4c0350 |
| Message window vtables | 0x53af2c, 0x53af44 |
| Wait mark: vtable, draw frame, step | 0x53bea0, 0x4839e0, 0x483aa0 |
| Sound defaults: OK `ses_001`, cancel `ses_002` | 0x49d2e0, 0x49d310 |
| Action menu: `Game.42`, create, init, run | 0x49c1e0, 0x441e50, 0x442040, 0x442400 |
| Action menu: draw, click, hover, right click | 0x443390, 0x443520, 0x443fd0, 0x4429b0, 0x442940, 0x442e40 |
| Action menu: system button enabled | 0x443d30 |
| Investigation: `Game.41`, create, init, run | 0x49c0c0, 0x4484a0, 0x4486d0, 0x448a40 |
| Investigation: hover, tint, draw, pixel, help line, click, cancel | 0x448fe0, 0x44a150, 0x4495b0, 0x449060, 0x449f30, 0x4490f0, 0x4493d0 |
| Evidence choice: `Game.46`, create, init, run | 0x49c400, 0x46bef0, 0x46c110, 0x46c560 |
| Evidence choice: layout, draw, help line, click, tables | 0x46d520, 0x46d3d0, 0x46de60, 0x46cb90, 0x570110, 0x541f40 |
| Evidence cards: `Game.47`, setup, animation | 0x49c770, 0x46e0f0, 0x46e300 |
| Option list: `Game.45`, vtable, create, init, run | 0x49c4f0, 0x53a474, 0x4618f0, 0x461ae0, 0x461f10 |
| Option list: open (`areaselect.area`), hover, click, cancel | 0x462430, 0x462630, 0x4626f0, 0x462970 |
| Option list: draw by id, sprite layout, page layout | 0x462df0, 0x462ff0, 0x463190 |
| Option list: option cell draw by id (tests the on flag), flag base set in init (this+0x130) | 0x462df0, 0x462430 |
| Option list: bar state (id 5 grey by byte 899), help line, cell draw, up and down arrows | 0x463ff0, 0x464240, 0x463960, 0x463a30, 0x463b00 |
| Option list: up and down strings, back help string | 0x53a454, 0x53a458, 0x5380d8 |
| Help lines: investigation (「ここを調べる」), action menu strings, evidence strings | 0x5380c8, 0x53793c..0x537988, 0x53a77c..0x53a7c4 |
| Standard selection | 0x47c530, 0x47c970 |
| Map: help line by id, highlight by id, floor frames | 0x470b20, 0x470070, 0x470220 |
| Map: `Game.43`, vtable, create, load assets | 0x49c2f0, 0x53aba4, 0x46f210, 0x46f340 |
| Map: run, init, exit fade, show, hide | 0x46f690, 0x46f7e0, 0x46f7c0, 0x46f610, 0x46f650 |
| Map: hover, click, right click, keyboard | 0x46f8c0, 0x46f930, 0x46fc40, 0x46fe70..0x46ffd0 |
| Map: draw static, element, info line, info text, fade in and out | 0x470220, 0x470070, 0x470b20, 0x4709a0, 0x470580, 0x470790 |
| Map: place positions, room info strings, menu info strings | 0x570150, 0x53ab10, 0x5379a4 |
| Notices: `Game.44`, sub table | 0x49c600, 0x49c754 |
| Notices: create, init, add, frame, show, clear | 0x46b760, 0x46b8b0, 0x46b940, 0x46b9b0, 0x46bb20, 0x46be30 |
| Notices: build strip, draw text, strip step, created in the game object | 0x46b190, 0x46b680, 0x46b570, 0x4bed10 |
| Window: hover tooltip, balloon text, `Game.10` sub 15 balloon | 0x471790, 0x472870, 0x472950 |
| Notebook: vtable, create, exit, init, update, click | 0x53bca8, 0x47e140, 0x47e4d0, 0x47e5c0, 0x47e6c0, 0x47e7e0 |
| Notebook: draw element, static, list, page | 0x47f1c0, 0x47f740, 0x47f880, 0x480ed0 |
| Notebook: scroll bar draw, thumb draw, drag loop | 0x480490, 0x4805a0, 0x480640 |
| Notebook: select entry, info line, voice lines and next line, unlock all | 0x480a70, 0x47ffe0, 0x482100, 0x4821b0 |
| Notebook: fade in and out, wheel, thumb press | 0x47fb60, 0x47fda0, 0x47edb0, 0x47ee70 |
| Notebook: keyboard (up, down, left, right), entry variable table | 0x47eeb0, 0x47ef70, 0x47f040, 0x47f110, 0x5368f0..0x536980 |
| Notebook: menu button state (grey or current), help text draw, pointer to element, element lookup | 0x4904e0, 0x4908b0, 0x49cd50, 0x49ccc0 |
| Skip tutorial: vtable | 0x53cf34 |
| Skip tutorial: create, open, hover, press and close | 0x4928a0, 0x4929e0, 0x492ae0, 0x492bb0 |
| Skip tutorial: fade in, fade out | 0x492d80, 0x492f30 |
| Skip tutorial: modal run, run loop, opened from the skip press | 0x444660, 0x4b1510, 0x4429b0 |
| Confirm dialog: build, press, right click | 0x45c6d0, 0x45c9b0, 0x45ca50 |
| Selection screens (action menu, investigation, evidence, option list): 12-frame fade in and out, blocking, no input meanwhile | 0x4cb9e0 (arg 1), 0x4b1510 |
| Confirm dialog and tutorial: fade in 12 and 8 frames, no input meanwhile | 0x45c6d0, 0x492d80, 0x492f30 |
| Text strip wait (`Game.1000`): ends on Enter, Ctrl or left click | 0x4b1510 |
| Extras: CG cell sound check on g[16] (value at +0x204) | 0x49a1d0 |
| Message bar buttons 0 and 2 grey on h[69] (+0x8a4) | 0x472350, 0x443d30 |
| Bar state shared by action menu, area, item and map; callers | 0x443d30, 0x4429b0, 0x443390, 0x4490f0, 0x4495b0, 0x46cb90, 0x46d3d0, 0x46f930, 0x470070 |
| Bar state: history test (window flag), log line count | 0x42ac20, 0x443ce0 |
| Window flags default 0x57 | 0x4c1380 |
| Save flags: slot scan, set | 0x486e60, 0x4886c0, 0x488510 |
| Replay right-click confirm | 0x4bfa80 |
| Sprite animation wait (blocking flag +0x4d, key wait bit), per-cell effect speed | 0x4cb9e0, 0x4cdee0 |
| Snapshot bit: capture if needed | 0x4c0310 |
| `Mouse` class table, `Mouse.4`, `Mouse.2`, `Mouse.3` | 0x4b6090, 0x4b6310, 0x4b6180, 0x4b6240 |
| Input device: vtable, get and set (vtable +0x3c, +0x40) | 0x53fb94, 0x4c4da0, 0x4c4db0 |
| Cursor show and hide, wheel notch handler | 0x4c4fb0, 0x4c50c0 |
| Wait loops that read the wheel counter | 0x42ae60, 0x4b1510 |
| Title: start, create | 0x4912d0, 0x490e10 |
| Title: `Game.110`, tab lock check, button state | 0x497c90, 0x491470, 0x491a50 |
| Title: source cells (main, extras, widths), destination cells | 0x570180, 0x570198, 0x570240, 0x5701e0, 0x570210 |
| Title: extras buttons start, main start, fall-out, bounce | 0x491ff0, 0x492190, 0x4920a0, 0x492450 |
| Title: tick, face change and fade | 0x492380, 0x492530, 0x4926d0 |
| Title sparkles (prism): create sprites, update, spawn, step, random | 0x45d2b0, 0x45d480, 0x45d3d0, 0x45d400, 0x45d550, 0x45d690, 0x45d790 |
| Title sparkles: MT seed, MT draw | 0x45cff0, 0x45d040 |
| Title sparkles: sprite create (layer 30), sprite create base | 0x45d480, 0x4b3590 |
| Title buttons: create (layer 1), create call | 0x490e10, 0x4b1e90 |
| Sprite layer set and sort | 0x4cd820, 0x4cfae0 |
| Title sparkles: constants (alpha table 0x541e40) | 0x541e40, 0x541ee0, 0x541da4, 0x541d10, 0x541e08, 0x541df8, 0x541da0 |
| Extras: mode loop, `Game.30` to `Game.33` | 0x49a1d0 |
| CG mode: picture table, view and registration copies, grid entries | 0x56ad70, 0x56d250, 0x56ab60 |
| CG mode: page draw, element states, info strings, unlock and dialog, dialog draw | 0x450f80, 0x450b60, 0x451b20, 0x451d20, 0x45c6d0 |
| CG registration: by background name (reads h69), by id, `Game.12` | 0x452380, 0x4527c0, 0x4970b0 |
| CG view: create, draw, handlers | 0x452b70, 0x453a70, 0x454340, 0x454660 |
| Extras: CG mode press, right click; CG grid press, right click | 0x450220, 0x450690, 0x453180, 0x453370 |
| Extras: scene mode press | 0x469a40 |
| Extras: music mode press, right click | 0x479fd0, 0x47a340 |
| Scene mode: flags 3101 to 3108, percent table, frame counts | 0x56f730, 0x56f760, 0x5368c8 |
| Scene mode: draw, hover animation, percent | 0x46a4a0, 0x46aa40, 0x482c20 |
| Music mode: list draw, row state, scroll, volume, play | 0x47b3b0, 0x47a840, 0x47b530, 0x47b0c0, 0x47ae30, 0x47ab90 |
| Tabs: availability (0xbba and on), CG percent, digits | 0x482960, 0x4829d0, 0x482ce0 |
| Anne viewer: mode loop case, create, init, result, run start | 0x49a1d0, 0x444270, 0x4443f0, 0x444660, 0x4447e0 |
| Anne viewer: hover, press, right click, wheel, release, keyboard | 0x444880, 0x4448e0, 0x444c40, 0x444cc0, 0x444d90, 0x444dd0..0x445170 |
| Anne viewer: slider knob, draw element, draw all (unlock bytes 0xbc2 to 0xbcd), button fade in and out | 0x445310, 0x4453b0, 0x445850, 0x445ce0, 0x445ef0 |
| Anne viewer: slider drag, motion rows ("アクション%03d" at 0x537cd4), scroll | 0x446100, 0x446580, 0x446640, 0x446980, 0x446e90 |
| Anne viewer: scroll bar press and drag loop, bar map, knob redraw | 0x446980, 0x446e90, 0x446d30 |
| Anne viewer: help text rect table | 0x541fe0 |
| Anne viewer: model load (names 0x537ce4..0x537d14), face, outfit, face picture | 0x446f10, 0x447520, 0x447590, 0x447740 |
| Anne viewer: motion press with stop-first list, model swap, glyph box, pose cycle | 0x4475f0, 0x4476f0, 0x447810, 0x4479c0 |
| Anne viewer: glyph draw with edge flags, font size, font create, glyph blit | 0x4adfc0, 0x4adef0, 0x4ae250, 0x4ae2e0 |
| Edged text fonts: positive height (cell height) and average width, normal (cell, cell / 2, 400) and bold (cell - 2, cell / 2 - 2, 700) | 0x4adef0, 0x4ae250 |
| Replay question: dialog vtable (Return and keypad Enter press, Escape, keypad 0 and Delete cancel, Space empty), its key loop | 0x53a060, 0x4b1510 |
| Edged text: font face config key, glyph box and baseline (grey bitmap, ascent), text callers with their cells | 0x4d97a0, 0x4adfc0, 0x4ae2e0, 0x447810, 0x46b680 |
| Sounds: OK, cancel | 0x4b2010, 0x4b2110 |
| Anne viewer: help text (table 0x537d38..0x538014), unlock | 0x447b00, 0x447f30 |
| E-mote: `Game.10`, scene skip check | 0x496c10, 0x471430, 0x4713e0 |
| E-mote: `Game.10` sub 6 load (x -542, y 400, 0.35, fade 16) | 0x43fc20, 0x43fcc0 |
| E-mote: `Game.10` subs 7, 8, 9, 11, 12, 13, 16, 17 | 0x43dd60, 0x43fef0, 0x43ff50, 0x4401f0, 0x43fbe0, 0x43db10, 0x43da70, 0x43de30 |
| E-mote: `Game.10` subs 10, 14 (message window) | 0x475b60, 0x4763a0 |
| E-mote: companion, fade wait | 0x4402b0, 0x440100, 0x440250 |
| E-mote: `Game.40`, subs 0 and 12 load, slot x table, costume name to id | 0x49b3b0, 0x43b5c0, 0x43c6f0, 0x43c770 |
| E-mote: `Game.40` y formula constants | 0x541da4, 0x541de0, 0x541d28, 0x541e10 |
| E-mote: `Game.40` subs 1, 2, 3, 4, 8, 9 | 0x43c1a0, 0x43bd70, 0x43be90, 0x43bda0, 0x43bf60, 0x43c290 |
| E-mote: `Game.40` subs 13 to 18 | 0x43b9f0, 0x43b930, 0x43b990, 0x49bd40, 0x43c1f0, 0x43c9c0 |
| E-mote: `Game.40` subs 21 and 31 | 0x43c170, 0x4403f0, 0x439cd0, 0x43ef20, 0x43f3a0 |
| E-mote: `Game.40` sub 100 white flash, white-out vtable | 0x43b210, 0x5378b4 |
| E-mote: standing model manager | 0x43ba40 |
| E-mote: main timeline, face, extra timeline | 0x4361a0, 0x4362f0, 0x436510 |
| E-mote: `Game.48`, load, face, remove, fade out, main timeline | 0x49bea0, 0x439a00, 0x43a4b0, 0x439d10, 0x439b60, 0x439be0, 0x43a6e0 |
| E-mote: CG model vtables, fade in and out | 0x537148, 0x537160, 0x537250, 0x440a20, 0x440b40 |
| Voice-timed models: `Game.1007`, `.vo` parser, record start, reset | 0x499990, 0x464a10, 0x464cc0, 0x464c70 |
| Voice-timed models: kinds 0 to 4 | 0x465200, 0x465900, 0x4663e0, 0x466c90, 0x467fb0 |
| Strip wipe: `Game.1000`, setup, start | 0x498310, 0x46e6d0, 0x46e800 |
| E-mote colour (`Game.48`, `Game.40`) | 0x43b210, 0x441d50, 0x441d70, 0x441d90, 0x43ce40 |
| E-mote colour: `emotedriver.dll` SetColor | 0x10002790 -> 0x10014690 |
| E-mote colour: model colour set (vtable +0x124) | 0x43ce40 |
| E-mote colour: pixel shader with the (2,2,2,1) multiply (`emotedriver.dll`) | 0x1009fab0 |
| `Game.35`: handler and subs | 0x49aeb0, 0x46eb60, 0x46edd0, 0x46f010 |
| `Game.993`, `999`, `14`, `961`, `13` | 0x497db0, 0x4981f0, 0x497b40, 0x49b1d0, 0x4974a0 |
| `Game.1001`, `1002`, `1006`, `1009`, `1010`, `1011` | 0x4985b0, 0x498000, 0x4993f0, 0x499a60, 0x499b50, 0x499d20 |
| `Game.10008`, `10009`, `989` | 0x49ca40, 0x49c990, 0x499df0 |
| `Game.1003`, its callee | 0x496a34, 0x4bec70 |
| Effect classes: soot vtable, create, setup, update, spawner | 0x53a3ec, 0x45ff50, 0x460060, 0x460370, 0x4603e0 |
| Effect classes: soot speck setup, update, cleanup of dead specks | 0x45fc40, 0x45fe70, 0x4607b0 |
| Effect classes: film (type 8) vtable, create, start, update, picture start | 0x53a3b0, 0x45f650, 0x45f770, 0x45f8a0, 0x45f8d0 |
| Effects: wait on a `1002` sub (blocking, no key ends it) | 0x4cb9c0 |
| Wheel counter: getter and setter (input vtable), accumulation in the window procedure | 0x4c4da0, 0x4c4db0, 0x53fb94, 0x4c50c0 |
| Strip wait (`Game.1000`): key list, timer after the wipe, start | 0x46ea90, 0x46ea00, 0x46e8e0 |
| Message wait loop: skip delay, scene-skip sleep check | 0x42ae60, 0x42ac20 |
| Input ids (Shift 0x102, Ctrl 0x103, held flag 0x108) | 0x4a02a0 |
| Ctrl at a message start: no voice (two copies) | 0x47711a, 0x478d8b |
| Quick save (stack of ten, writes 100), auto save (stack, writes 110), slot move (renames the three files) | 0x488510, 0x4886c0, 0x488f40 |
| Slot file names (`SaveData%03u.dat`, `FLAG%03u`, `sel%03u`) | 0x4d90f0, 0x4d8ef0, 0x4d92f0 |
| Replay question: build (title or scene list), build of the box, element states, press, dialog text table | 0x4bfa80, 0x45baf0, 0x45c130, 0x45bea0, 0x5368a4 |
| Replay question: argument table (dialog 6 title, dialog 7 scene list; script names) | 0x53f83c |
| Snapshot: capture, gate (bit 0 allowed, bit 1 taken) | 0x4a18e0, 0x4c0310 |
| Snapshot: selection screen start sets bit 0 (when h69 is 0), run clears bit 1 then bit 0; action menu bar (save, load, quick save, quick load) | 0x442400, 0x442580, 0x4429b0 |
| Save thumbnail: write (192 x 108 halftone, rows bottom up), read, file name | 0x487780, 0x487930, 0x4d91f0 |
| Voice at a line start: skip flag check, set and play (Ctrl check, play) | 0x4768df, 0x478d10, 0x478d98, 0x478dac |
| Message right click and Escape (modes off, show window, question or hide) | 0x478130 |
| Replay question: fade in (12 frames), close, cancel, OK and cancel sounds | 0x45c3c0, 0x45bd80, 0x45bfb0, 0x4b2010, 0x4b2110 |
| Edged text flags (global 29: bold, edge, draw mode, shadow); script globals get and set | 0x4adfc0, 0x4a9060, 0x4a9fe0 |
| Effect classes: random numbers (rejection sampling) | 0x45d040 |
| Effect classes: S0402 vtable, setup, init (depth pick, called each lap), update, per-row wave | 0x53a2bc, 0x45d950, 0x45da50, 0x45dad0, 0x45dc00 |
| Effect classes: S04022 constructor, setup, init, update | 0x45de90, 0x45dfc0, 0x45e190, 0x45e590 |
| Effect classes: S04022 piece placement, key, random | 0x45e5f0, 0x45e8a0, 0x45e9b0 |
| Effect classes: S04022 end (clears its layer to black) | 0x45e560 |
| Effects: standing model depth sort | 0x43c2e0 |
| Effects: sprite depth sort (lower first, stable), set-depth with -1 leaving the list; strip wipe end copying into the background layer | 0x4cee80, 0x4cf260, 0x4cd820, 0x461330 |
| Effects: `1002` sub 1 and sub 6 handlers, picture loader with depth argument | 0x493340, 0x493d50, 0x4b3590 |
| Effects: sprite default depth, layer constructors, script layer create and set-depth calls | 0x4cd6e0, 0x4cc240, 0x4b9a30, 0x4ba800 |
| E-mote: companion depth argument (37, the leaving copy 36) | 0x43fc20, 0x43fcc0 |
| E-mote: per-mesh colour (mesh draw with the colour multiply) | 0x1009fab0 |
| Effects: key start (calls the effect's init each lap), key end, per-frame step | 0x4cdbf0, 0x4cdc60, 0x4cdb20 |
| Effect classes: S0405 constructor, setup, mover update, mover setup, mover init | 0x45ea80, 0x45ebb0, 0x45eec0, 0x45f0f0, 0x45e9f0 |
| Effect classes: S0501 vtable, setup | 0x53a37c, 0x45f400 |
| Effect classes: S0501202 constructor, init, update, next picture | 0x45f650, 0x45f770, 0x45f8a0, 0x45f8d0 |
| Effect classes: prism, spiral, string animation vtables | 0x53a28c, 0x53a410, 0x53a440 |
| String animation (unused), key constructor, copy, add | 0x493160, 0x4ce390, 0x4ce410, 0x4cd8b0 |
| Timeline: push, blocking run, graceful stop; key stepper, finish all | 0x4cbec0, 0x4cb9e0, 0x4cbd40, 0x4cdce0, 0x4cd950 |
| Sprites: SetZ, z-list, manager draw; texture draw (additive), transform | 0x4cd820, 0x4ce700, 0x4ce940, 0x4d04c0, 0x4d06a0 |
| Sprite factory, character z table, background loader | 0x4b3470, 0x43c6f0, 0x490b60 |
| Sprite animation task class vtable, blocking wait, non-blocking registration | 0x53ffa4, 0x4cb9e0, 0x4cbec0 |
| Companion model class constructor, model part class constructor | 0x43d270, 0x435e60 |
| E-mote driver Skip, Pass, Step (vtable slots) | 0x10c, 0x110, 0x114 |
| `Game.1002` subs 1 to 6 | 0x493340, 0x4948c0, 0x4945a0, 0x493510, 0x494160, 0x493d50 |
| Staff roll: `Game.990`, vtable, create, start, skip, update | 0x49a0b0, 0x53cb5c, 0x48eec0, 0x48f290, 0x48f430, 0x48f530, 0x48f5e0, 0x48f580 |
| Staff roll: timing tables (roll 106999 ms, strip 1280 x 3080) | 0x56f728, 0x56f784 |
| Message bar: press, actions (message, selection), redraws | 0x473500, 0x477500, 0x47c970, 0x471220, 0x471e00, 0x471e60 |
| Message bar: tooltip strings | 0x53acc4, 0x53ace4, 0x53ad00, 0x53ad14, 0x53ad4c, 0x53ad68, 0x53ad7c, 0x53ad94, 0x5385b0 |
| Jump: start, end, stop; checked at a message start, ended at a selection | 0x471260, 0x471430, 0x4713e0, 0x476680, 0x47c530 |
| Read line check, `OneMes`, `AutoRead`, `Voice/Loop` | 0x42b200, 0x49da10, 0x49da30, 0x49d5e0 |
| Window sound methods (vtable 0x53af44 +0x84 OK, +0x88 cancel) | 0x4b2010, 0x4b2110 |
| Selection bar presses: action menu, investigation, evidence, map, option list | 0x4429b0, 0x4490f0, 0x46cb90, 0x46f930, 0x4626f0 |
| Help lines: action menu, option list, map, evidence, notebook; system button strings | 0x443fd0, 0x464240, 0x470b20, 0x46de60, 0x47ffe0, 0x5379a4..0x537a48 |
| System screens by tab (jump table 0x4c065c), settings by `TopPage`, `TopPage` writes (system, sound) | 0x4c0350, 0x4c0130, 0x459950, 0x4592e0, 0x48d4e0, 0x48d1c0 |
| Title: vtable, press, keys (up, down, left, right), pointer to element | 0x53cdcc, 0x491470, 0x491950, 0x491980, 0x4919b0, 0x491a00, 0x49cd50 |
| Latest-save record: set, cleared by delete and clear all | 0x488ac0, 0x486e60, 0x487210 |
| Menu bar: load (menu 105), command handler, window procedure, accelerators (table 108), close item | 0x4c4350, 0x4ddc10, 0x4c3a10, 0x4c4950, 0x4d7d50, 0x4bf660 |
| Read skip: on-press flag set and cleared, message start sync, cleared at a selection screen unless `/Config/SkipContinue/Enable` | 0x473760, 0x4737b7, 0x476778, 0x4424c0, 0x49e700 |
| Display mode: start-up (`/Screen/Status` 2 posts full screen), `Status` writes (3, 2, 1), full and window switch | 0x4dd1e0, 0x4dd3f0, 0x4dd480, 0x4dd570, 0x4c4820, 0x4c4850 |
| Menu rule table init (table 0x5703b0), pending-request consumer | 0x425cf0, 0x49f4d0 |
| `/Config/OneMes` watcher (unfolds and writes `WndOpen`), load turning read skip off | 0x471e60, 0x47c7f0, 0x4ac9c0 |
| Quick save (slot 100), auto save (slot 110), `onemes.dat` bit set and test, sprite create | 0x488510, 0x4886c0, 0x4af520, 0x4af5c0, 0x4b1ec0 |

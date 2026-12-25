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

Headless, `silky-run snap` plays the title screen, the opening movie and the story from chapter 1 through chapter 4 (to `S04-35.MES`; the default choices skip `S04-22` and `S04-31` to `S04-34`, and the story then starts over from the title). It gets through every search select screen and the four fill-in-the-blank puzzles on that path (puzzles 0, 1, 6 and 7, in `S01-19`, `S01-28`, `S04-14` and `S04-25`). On a search select screen `snap` answers as a player who knows the answer: it picks the options the script's answer key marks and presses OK, and saves the screen as `searchNa.png` (as it comes up) and `searchNb.png` (with the answer picked) for the first three. On a puzzle it drops the right keyword into each blank (or fills the blanks from the script's key, or drags out the condition the script marks) and saves `fillblankNa.png` and `fillblankNb.png` the same way. On the first three ordinary choices it saves `selectNa.png` (as it comes up) and `selectNb.png` (first bar hovered), and `blink0.png` and `blink1.png` at the first 10.15 blink.

Carried out:

- Portrait (`Game.10` subs 6, 7, 9, 11, 14), speaker name by name (11), pictures (12 subs 0, 1, 2, 3, 11), characters (13: 0 loads through `LIBLARY.LIB`, 1 face, 2 apply, 3 remove, 4 remove all), title menu (110), through the common set.
- 10.4 and 10.5 (scene skip point, setting off): nothing to do.
- 12.10 and 12.12: picture names for the CG mode only. They are counted as seen and nothing is drawn.
- 14: auto save point.
- 993.1: stops the shake.
- 1001: reads a value and drops it.
- 1005: zoom and white flash, as in 景の海のアペイリア.
- 12.13 (CG seen bit) and 12.14 (difference picture; the two extra ints are read and not used).
- 16 (animated background overlay): a scrolling web (`bg30.akb`) with up to 30 butterflies (`bg30_1.akb`). Modes 0 to 2 differ in how the scroll starts (mode 1 slides the old picture of the layer down under the web; mode 2 started during the slide freezes it and fades it out). The butterflies fly a straight line from the lower middle to a spot above the screen, shrinking as they go, then drift down. It runs on its own, 60 steps a second, and the script does not wait.
- 17 (search view): a 640 x 360 picture at 4x, panned slowly along a fixed curve, with a short horizontal glitch now and then and the `search_eye.akb` vignette. 17.3 blends the next picture in. No wait.
- 18 (monitor overlay): the picture in a framed 640 x 360 layer under rolling scan lines (`monitor_line.akb`; the lines dim the picture inside the border, which stays opaque). 18.3 and 18.5 open and close it in 4 frames and wait.
- 19 (picture in the 1280 x 480 band): centred; zoom in and out take 4 frames, the crossfade to a second picture 32, and the script waits for each. The picture stays hidden until `19.2` opens it; under Wine (`S04-26`) the original shows no frame of it before the zoom, and the zoom steps and the settled picture match.
- 24 (picture on layer 6): wiped in and out with rule 19 over 12 frames, and the script waits.
- 25 (tutorial screen n): `tutorial01.akb` to `tutorial04.akb` with the OK button, `ses_009.wav` on effect channel 4, 8 frames fade each way. The script waits for a click on OK or Enter on it; a click elsewhere does nothing, and Esc, the right button, keypad 0 and Delete close it without the button's press. Headless, `snap` closes it at once and saves `tutorial1.png` and `tutorial2.png`.
- 1002 (screen effect): 1002.1 is a mosaic transition (the script's three ints are the frames, the end block size and the start block size; "out" ends black, the scripts follow it with "in"); 1002.2 wipes `slush.akb` in and out through rule 0 over 4 frames each. Both wait. All of these skip their drawing and waiting when scene skip is on.
- Provisional: which layers the mosaic covers (the scene under the message window here), and what the screen shows between a mosaic out and the next in when the script waits in between (black here).
- 1006.11: clears a list.
- 30 to 33 (the extras): four modes on one screen, switched by the tabs on the left; each tab works once the story has unlocked it (bytes 3002 to 3005). The back button, Esc and the right button leave (the script gets -1); the scene mode and the ending list return the entry picked (scene 0 to 7, ending 0 to 8) and the script plays it. Music starts with `bata_01.wav` whenever a mode begins with no music playing.
  - CG mode (30): 83 entries, twelve to a page on seven pages, 675 pictures in all (a background and up to four layers over it). Each entry shows the first picture seen and how many of its pictures are seen. A press on an entry opens a grid of its pictures over the dimmed pages; a press on a picture seen shows it full screen, and every press after that shows the next picture seen, on through the entries after it, until none is left and the grid comes back. Esc and the right button do nothing in the grid and the picture, and the back button of the grid returns to the pages. The picture is registered as seen when it is shown in the story (not while scene skip is on): the background and every layer must be the ones of one of the 675 rows.
  - Scene mode (31): eight scenes, four to a page on two pages, with a thumbnail each and a short moving thumbnail under the pointer.
  - Music mode (32): 26 tracks, eight rows with a scroll bar, and a volume bar. A press plays a track heard, a second press or the right button stops it, and the right button when none plays leaves.
  - Ending list (33): nine endings.
  - The tables (pictures, entries, track files) are kept in code, from the executable.
- 990 (staff roll, `CStaff`): played when `/Config/Movie/Play` is not 1 (else the script plays the movie `end0N.vsd`). `ed_short.wav` plays from the start; three pictures (`staff00.akb`, `staff01.akb`, `staff_07.akb`) fade in and out in turn and a 1280 x 3850 strip of credits (cut from `staff_00.akb` to `staff_06.akb`; `staff_02_*.akb` by the number the script gives) rises from 14.7 s to 130.4 s. It ends at 136 s and returns 0. Esc, Delete, keypad 0 and the right button end it early (returns 1), only while bit 11 of global 55 is set.
- 10.15: five blinks, 0.4 s each, so a 2 s wait, of the notebook icon in the button bar (pressed look first, then normal, five steps in all); a click does not cut it short. 1003: calls an object whose effect nothing shows; the scripts pass it four values it does not read, and nothing is done.
- `Save.2`, `Save.4`, `Save.5`, `Save.6`: records of the script's string variables (`H`), kept by table and key: 4 (table, key, count, from) stores `count` values of `H` from `from`, 2 (table, key, to) copies them back into `H` from `to` and returns 1 (0 if there is none), 5 (table, key) deletes one record, 6 (key) deletes every record with that key. The other games keep one number per entry.
- `BackLog.0` to `BackLog.2`, `MesWnd.1`, `Font.0`, `Font.1`, `OneMes.0`, `OneMes.2`, `Ui.2` to `Ui.4`: nothing to do, as in 景の海のアペイリア; `MesWnd.3` too when no line is waiting. When a script stops the music (`Music.2`) with a line of text still on the stack, the text stays for the next `MesWnd.3`.
- 20 (search select screens, `CSerchSelect` and `CSerchSelect2` alike): `20.1` and `20.4` show the question in its black bar and the options the script registered itself (`Select.0(-1)` clears the list first), as bubbles from `reasonA_p.akb`, with the buttons 確定, 解決 and skip, over the scene. The player picks as many options as the answer key in bytes 0 to 5 holds (picks already made are kept from bytes 10 to 15), and 確定 works only with exactly that many. The call returns 1 for the right picks, 0 for wrong ones (bytes 10 to 15 mark the right picks, bytes 20 to 25 the wrong ones, and G[3] keeps the option count of the first try), 1 for 解決 at once, 2 for skip. Sounds `ses_007.wav` and `ses_008.wav` on effect channel 4. Mouse hover and click and Enter work; Esc and the right button do nothing. Skip works only when the raw byte 7600 of the script variables is not zero (see below); otherwise its button is drawn gray. The bubbles sit at fixed places from tables by option count (3 to 6; the executable has no table for other counts), in three sizes picked by the option's length; everything fades in over 15 frames, and input waits for it. The scene is dimmed by half under it, the question sits in the same glowing bar as the fill-in prompt (32 px cell per character, 71 px caps), the option text is a 14 px glyph in an 18 px cell, and the tip line shows only while the pointer is over something. Clicking an option or a system button plays `ses_001.wav`. The six system buttons are drawn (the notebook one gray until byte 800 is set) but do nothing here, and the gray rules of the backlog, save and load buttons and the bubbles' slow size pulse are not done. Checked against the original under Wine for the first question: the dimming, the bar, the question and option text and the bubbles agree to about a pixel; the hover and picked looks come from the sheet.
- 21 (fill-in-the-blank puzzle, `CFillBlank`): `21.0(a, b, c)` sets puzzle c (0 to 20) up and `21.1` runs it, over the scene dimmed: a bar with the prompt, the sentence with its blanks, a cloud for each keyword (`cloud_p.akb`) and the buttons. The content of all 21 puzzles (sentence, prompts, keywords and which are right) is kept in code, from the executable's table. The first argument picks one of three ways to play. 0 and 3 (puzzles 0 to 7, 11, 12, 14, 16 to 18 and 20; in 16 to 18 the blanks are the letters A to D): one blank after the other; a keyword cloud is dragged onto a blank and judged at once against the table. A right one is kept in bytes 10 and up (keyword number plus one) and the next blank comes; the last right one returns 1 (and sets byte 60). A wrong one hides its cloud (byte 70 plus the keyword number) and returns 0 at once; the script runs the puzzle again and the blanks already right stay filled. 1 (puzzles 9, 10, 13, 15 and 19): all blanks are filled by dragging, 確定 works once every blank holds a keyword, and checks each blank against the key the script put in bytes 0 to 5 (a wrong keyword is cleared, and its cloud goes if the table marks it wrong). It returns 1 when all are right (bytes 40 and up keep the right ones), else 0. 2 (puzzle 8): the five conditions sit in the sentence and the one dragged out and let go away from the blanks is judged by bytes 10 and up (1 marks the unneeded one). 解決 returns 1 at once, writing nothing. Skip works when the raw byte 7600 is not zero, as in 20. Sounds `ses_007.wav` and `ses_008.wav` on effect channel 4. Mouse press, drag, release and hover and Enter work; Esc and the right button do nothing. The three numbers of a puzzle's text row are the glyph size, the width of a full-width cell (the letter pitch; half for ASCII) and the line height. A line breaks once it has reached x 980, so a blank may stick out past it; the block is centred from a line count taken over the raw template. A blank is drawn centred on its line's glyph cell; in the one-after-the-other mode the blanks after the current one are drawn greyed, and the current one red while the pointer is over it. A rounded frame under the six system buttons and an "Information" label with its line (the tip text is written over it) are drawn on the dimmed scene; the search select and the case allocation draw the same two. Checked against the original under Wine for the first puzzle: the sentence, its line pitch, the holes, the frame, the label and the two buttons agree to the pixel or a glyph shape; the six system buttons do nothing. All text here is bold white with a black edge, its glyphs 4 px smaller than the size in the table. A placed keyword is red: part of the sentence when each drop is judged at once, else in brackets with half a cell on both sides, and the brackets go once 確定 has found it right. A phrase that is to be replaced (`#`) is yellow. The sentence is centred in its box from the executable's formula, the clouds take random free points of a 20-point table (the game seeds from the clock; here the seed is fixed per puzzle), a held cloud is half opaque and smaller, and a right drop plays `ses_007.wav` with a white flash (the finished sentence stays 2 s after the last blank). Wine should check the held look and the flash length.
- 22 (the notebook 捜査手帳, `CNoteBook`): `22(a, b, c)` opens it over the scene and waits until the player closes it; it returns nothing. c is the chapter (0 to 4; the big value reads the chapter from byte 899), b the tab (0 overview, 1 victims, 2 notes) and a the page. The pages are pictures from `case*.akb` and `memo_*.akb`; the runtime lays them out from tables kept in code, and the story flags in bytes 800 and up decide which chapters, pages, extra text blocks, 画像 chips and picture boxes show. Tabs, the page arrows, the chapter list, 戻る, the chips and the picture boxes work with the mouse; a picture opens in a viewer. Esc or the right button closes the viewer, then the book. Sounds `ses_005.wav` (open) and `ses_006.wav` (close, assumed); a click on a tab, arrow, chapter or picture plays `ses_001.wav`, and closing the opened picture plays `ses_002.wav`. Provisional: the fades, the look of hover, the layout of the last victim page of chapters 3 and 4, and the unlock flags of a few extra blocks are not checked against the original.
- 23 (case allocation, `CCaseAllocation`): `23.0` or `23.2` sets up, `23.1` runs. Eight crime scene pictures are dragged to the left (日下部) or right (透子) side, by the answer key in bytes 0 to 7 (0 left, 1 right). Placed pictures stack as thumbnails; 確定 works once all eight are placed. Wrong ones go back to be placed again (`ses_008.wav`); when all are right it returns 1 (`ses_007.wav`), else 0. 解決 returns 1 at once. Skip works when the raw byte 7600 is not zero, as in 20. Mouse and Enter work. The card up next (the first not placed) lies large in the middle (512 x 360, top left (384, 180)) and is the only table card the pointer can take; the other unplaced ones wait as small copies (a quarter of full size) at random ones of eight places at the top and middle, for show (the game seeds the draw from the clock; here the seed is fixed). When a card is placed the next one grows from its place to the middle. Cards have a white frame, red while the pointer is over them (a placed thumbnail grows to the small table size while hovered). A held card is half opaque at full size with the hover frame; one taken from a stack grows to full size with the pointer in its middle, and the side is judged by the middle of that 512 wide card against x 639. Held, it lies over the small cards. Provisional: whether a hover frame clears when the pointer leaves, the grow animation, and the system buttons.
- 1007.0, 1007.1: pictures timed by the voice line (`.vo` files, laid out as in 景の海のアペイリア).
- 10008: redraw. Nothing to do, the runtime draws every frame.

Headless, `snap` plays the staff roll through when movies are off (`--xml /Config/Movie/Play=0`; the roll comes at the end of the chapter 3 route) and saves `staff-*.png` at six times. With the long `--path` of the next section, after the last play it opens the extras once more with what the plays unlocked: it shows each mode, opens the first entry's grid and a full-screen picture, lets a player click on until the grid comes back, and saves `extras*.png`. With `--title 257` the extras open at once, with nothing unlocked.

Headless, the notebook is opened and closed at once, as a player might, and `snap` saves `notebook1.png` and `notebook2.png`. The case allocation is used only in `S06_14_B`, in chapter 6, which `snap` reaches with the long `--path` given under "Skip and chapter 6".

The message window, text, portrait, button bar, click-wait icon and title menu are laid out from the executable's own set-up code, not from the shared layout of other games: the window is the 253-row band of `message_p.akb` at y 467 (one picture: the faint texture over the window colour, its opacity from the mask at 50 percent, which matches the original under Wine), the text box is 27 cells of 28 px by 4 lines of 40 px starting at x 265, bold with a black ring, and a closing mark may hang past the right edge (two at most). The speaker's name (`Game.11`) is a row of its own above the speech: the same bold white text with the black ring, pen at (263, 29) below the window top, one 28 px line, drawn when the line starts and kept until the next line; lines without a speaker have no row. This matches the original under Wine. The portrait also shows who speaks, at (-144, 360) at half scale. 10.15 blinks the notebook icon of the bar, not a separate picture. The first line's baseline (y 539) assumes the ascent of the game's font and the normal choice screen (`CNormalSelect`) is its own: up to four bars of `message_p.akb` (720 x 76, 84 apart, centred vertically), hover look, `ses_001.wav` on click, a 15 frame fade-in, the label centred in the bar. Five or more options, which no script of this game has, are shown four to a page with ▲ and ▼ bars. The title menu, message window, name row, text pitch, normal choices, the 10.15 blink and the chapter 1 effects were compared with the original under Wine; `wine-predictions.md` in the notes lists the results and what is still unchecked.

Standing characters have their own placement: the 2048 px wide picture scales about the middle of its top edge, which sits on the screen's middle line shifted by the slot (slot 0: 0, slot 1: -400, slots 2 and 3: +400). The top edge is -1.84 x size (truncated; size 55 gives -101, 70 gives -128) for names starting with a to i, and -120 for other names. Size is the second argument of 13.0. At size 70 the outline matches the original under Wine to a pixel, and so does a scene of `S04-25` with characters in slots 0, 1 and 2 at size 55. The 48 px slide of slots 1 and 2 when they fade in or out is not drawn.

## System screens

Settings, sound, save, load and both backlogs work as in the original. They do what the screens of 景の海のアペイリア do and share its code; the look is this game's own (`games/butterflyseeker/system/`).

- **Frame**: a dark band along the bottom with every button in it and an "Information" line that tells what the pointer is on. It slides in as a screen opens and stays while the pages change. The same buttons work on the backlogs.
- **Settings and sound**: two pages without scrolling. The sample window shows the game picture and types its line at the chosen speed.
- **Save and load**: eight saves to a page in two columns, 100 in all, then ten quick and ten auto saves. The newest quick and auto save have a box of their own at the top. A memo takes up to 24 bytes.
- **Backlog**: four messages to a page, or one in a small window over the picture. Both scroll 68 messages back, also when there are fewer.
- **Notebook button**, in the band and in the message window: opens the notebook at the current chapter once the story has handed it over (byte 800). Closing it leads back to the message.
- **Message window buttons**: skip read text, skip everything and jump to the next choice are three buttons, and all of them have tooltips, which the settings can turn off.

Put side by side with the original under Wine, the pages match but for the edges of the letters. Two small things differ: the small pictures of the saves are smoother here, and the way from the full backlog to a settings page is not animated. The place of the memo's letters in the save box is taken from the program and was not compared.

## Skip and chapter 6

The skip button of the three deduction screens (20, 21 and 23) works when the raw byte 7600 of the script variables (the area `st.r8` and `ld.r8` address, not the byte memory) is not zero. Nothing in the executable writes it; the scripts do. Before each deduction a script copies a "cleared before" byte into it (`ld.b` of byte 1100 plus the deduction's number, then `st.r8` to 7600; 17 places, bytes 1100 to 1116). The same script sets that byte to 1 once the deduction is solved. Bytes from 1000 up are the ones the game keeps in its system flag file across games (`Flag.11` at the start of `MAIN.MES` merges them into the file, `Flag.3` reads them back, `Flag.14` clears the lower ones), so skip is off the first time a deduction comes up and on in later playthroughs. The runtime reads the byte when a screen opens and keeps the flag bytes in `system.json` as it does for other games. The raw byte itself is not kept in the file; the scripts set it again each time.

Skip returns 2 and the script jumps to the end of the deduction part. It does not set byte 998: that byte is set in `S01-33` when the second option of the choice shown there (only after `S01-25` set byte 999) is taken, and byte 999 comes from the second option of the choice in `S01-25`. Both choices exist only when byte 1000 is 1, which `S03-35`, `S04-34` and `S05-33` set once the chapter 3, 4 and 5 endings (bytes 1012, 1014 and 1016) have all been reached. With byte 998 set, `S02-03` offers a third option. Taking it, then the second option at `S02-05` and `S02-06` (so that bytes 200 to 202 stay clear and `S02-07` has nothing to ask) and the second option at the next choice (`S02-08`: visit first) leads on to `S02-16` and chapter 6 (`S06_01` to `S06_21`, with the case allocation in `S06_14_B`).

The case choice in `S02-07` is a normal choice whose options carry numbers the script gives (0 to 3: 優衣's case, 千歳's, 羽矢's, none), and a case is offered only when its byte is set (`S02-03`'s second option sets byte 200, the first option of `S02-05` byte 201, the first option of `S02-06` byte 202). A normal choice returns the picked option's own number plus one, not its place in the list, so with 優衣's case hidden the second bar (羽矢) returns 3 and starts chapter 5. The route to chapter 3 is the second option at `S02-03` and then the first bar (優衣) at `S02-07`; to chapter 4 the first options at `S02-05` and `S02-06` and then 千歳 at `S02-07`; to chapter 5 the same with 羽矢. Bytes 1000 to 1016 do not change this choice; they only decide whether the hidden-route choices of `S01-25`, `S01-33` and `S02-03` appear.

Headless this takes four plays in one run (`--plays 3` is enough, the fourth begins inside the third). Without `--path`, `snap` plays the same default story over and over, so give the choices. This path goes through the chapter 3, 4 and 5 endings and then the hidden route, and saves the case allocation as `casealloc1a.png` and `casealloc1b.png`:

```
silky-run snap <game folder> --lines 99999999 --plays 3 --path 1,0,0,0,1,0,0,0,0,1,0,0,0,1,0,1,1,2,1,1,1
```

`--skip-deductions` makes `snap` press skip instead of answering whenever skip is enabled; the same path then reaches chapter 6 as well.

## Not done yet

- 1010 (writes a zero-filled file).
- Moving the message window: its handle does nothing.
- The extras: the mouse wheel and the arrow keys, which the original uses to turn pages and pictures; the click sounds, the colours of hover and the thumbnail animation of the scene mode are not checked against the original.
- The staff roll has not been compared with the original's timing under Wine.
- The runtime reports no engine call as undone on the long path above.
- Build 1.0.2.0 has not been run.

## Engine

The engine calls match [engine-2017](../builds/engine-2017.md) call by call, with the four differences listed there: the `Save` records, `Save.8`, `Sprite.12` and the size of layer 5. A trace probe for 1.0.1.0 is on that page. Run under Wine with the agent ([trace.md](../trace.md)), from the start with Ctrl held and movies off, the original and `snap --xml /Config/Movie/Play=0` agree on 6,000 calls up to the first notebook, apart from the logo's wait loop and three things still open: the original runs the previous line's `Voice.5` and `Game.11` again itself (the spec has no `only` filter for this build yet), and three `MesWnd.3` calls carry the line's text in the runtime's trace only.

## Where things are in the executable

Addresses in `ButterflySeeker.exe` 1.0.1.0 as linked (image base 0x400000). The code itself does not name them.

| What | Address |
| --- | --- |
| `Game` dispatcher (class 29; the command is in `edi` at 0x48b29d) | 0x48b270 |
| `Game.10`, portrait | 0x48b640 |
| `Game.11`, speaker name (kept with the line and the backlog) | 0x48b880 |
| `Game.13` dispatcher; character create, apply sprite, slot table (jump table), name class, apply (13.2), fade slides | 0x48bd70; 0x44a0a0, 0x448d40, 0x44b7f0 (0x44b860), 0x44b870, 0x44ac20, 0x449500 and 0x449630 |
| Name row drawn at the start of a line (message window method, box 262, 6) | 0x465f00 |
| `Game.12`, background and difference pictures | 0x48b990 |
| `Game.13`, standing characters | 0x48bd70 |
| `Game.14`, auto save point | 0x48c410 |
| `Game.16`, animated background overlay | 0x48c570 |
| `Game.17`, search view | 0x48c8d0 |
| `Game.18`, monitor overlay | 0x48cc20 |
| `Game.19`, centred picture with zoom | 0x48cf70 |
| `Game.20`, search select screens | 0x48f470 |
| `Game.21`, fill-in-the-blank puzzle | 0x48f680 |
| `Game.22`, notebook | 0x48fa00 |
| `Game.23`, case allocation puzzle | 0x48f8c0 |
| Fill-in-the-blank: setup and the sentence layout | 0x453480, 0x45a180 |
| Fill-in-the-blank: top of the sentence and its line count, the blank pictures by their looks, the frame and the "Information" label | 0x458ae0, 0x45b9a0, 0x455800, 0x455c60 |
| Fill-in-the-blank: drop judged in the sequential mode, check of 確定 | 0x457830, 0x457f10 |
| Fill-in-the-blank: judging the dragged-out condition, click handler | 0x457d50, 0x455320 |
| Fill-in-the-blank: table of the 21 puzzles (0xb4c0 bytes each) | 0x525860 |
| `Game.24`, picture on layer 6 | 0x48d430 |
| `Game.25`, tutorial screen | 0x48fae0 |
| `Game.1002`, mosaic and slush flash | 0x48a100, 0x48a870 |
| `Game.30` to `Game.33`, extras | 0x48e7f0 |
| `Game.110`, title menu | 0x48d7e0 |
| `Game.990`, staff roll | 0x48e6d0 |
| Staff roll: pictures and strip set up, clock, fades and strip, cancel | 0x485f70, 0x486780, 0x486820, 0x486680 |
| Staff roll: fade times table, strip times | 0x64ff80, 0x64ff18 |
| `Game.10.15`, click-wait icon blink | 0x461af0 |
| Normal choice screen (`CNormalSelect`): hover, click | 0x46b090, 0x46b210 |
| Case allocation: card set-up with slot draw, pick-up, look redraw, click, card up next grown to the middle | 0x43fe80, 0x43edd0, 0x43f5a0, 0x43f0d0, 0x440c90 |
| Notebook: click handler, cancel | 0x46d4c0, 0x46d9c0 |
| Message window, text box, line break, portrait (region of the set-up and draw code) | 0x4638f0 to 0x466f30, 0x4623a0 to 0x462a00 |
| Message window tooltips: texts, balloon | 0x45f130, 0x4604a0 |
| Settings page, sound page (regions) | 0x44bea0 to 0x44d030, 0x482340 to 0x484060 |
| Sound page: voice letter to slider, names | 0x491290, 0x491170 |
| Save and load pages (region), save note, question box | 0x474e00 to 0x479d00, 0x47b1c0, 0x44f520 |
| Backlog, full screen and window (regions) | 0x436860 to 0x438e10, 0x4392c0 to 0x43bf90 |
| Frame of the system screens: open, close, button looks, help line | 0x486f80, 0x4876f0, 0x487d10, 0x4880a0 |
| Notebook opened by its button | 0x4b2870 |
| Glyph drawing | 0x4a0aa0, 0x4a0f40 |
| Title menu (`CTitle`, region) | 0x487d10 to 0x489500 |
| CG mode (`CCGMode`): page, click handler, cancel | 0x443de0, 0x4431a0, 0x4435d0 |
| CG mode: picture registration, picture table (675 rows of 0x24 bytes), entry table (83 rows of 0x10 bytes) | 0x444c20, 0x649fa0, 0x643b50 |
| CG view (`CCGView`): grid, full screen, next and previous picture | 0x4471d0, 0x447a30, 0x447f40, 0x4482f0 |
| Scene mode (`CHScMode`), music mode (`CMusicMode`), ending list (`CEndMode`): click handlers | 0x45d350, 0x468a60, 0x450300 |
| Music mode cancel | 0x468df0 |
| `Game.993`, screen shake | 0x48d920 |
| `Game.1002`, screen effect | 0x48db70 |
| `Game.1005`, zoom and white flash | 0x48de70 |
| `Game.1006`, animation list | 0x48dc80 |
| `Game.1007`, voice-timed pictures | 0x48e260 |
| `Game.1009` | 0x48e350 |
| `Game.1010` | 0x48e440 |
| Skip flag read by the search select, the puzzle and the case allocation (cached when each is set up) | 0x47d41b, 0x43e750, 0x453835 |
| `st.r8` (raw area store) | 0x49cc80 |
| `Flag.11` (merge bytes from 1000 on into the flag file) | 0x45cd60 |

# 景の海のアペイリア

English | [简体中文](apeiria.zh-CN.md)

Japanese build (SILKY'S PLUS WASABI, 2017) with the official update. The runtime knows the game by `apeiria.exe` in its folder; the build described here has SHA-256 `dba4857ac6adb02b453a73694737124725bd4c91a9a7ecd60816fa7266e6317e`. Program version 1.0.3.0, linked 2017-11-09. Engine profile: [engine-2017](../builds/engine-2017.md).

All 171 scripts decode; the story text is in the scripts (no MAP tables). Headless, `silky-run snap` runs the whole story to its end with every engine and `Game` call carried out.

## What works

### Text, window and menus

- Ruby: `text 1` opens a ruby; its string is drawn at half size above the text that follows.
- Selections are `Select.2`, which returns the option picked, from 1. The options are bars of `message_p.akb`, 537 x 49 and 8 pixels apart, centred above the message window, with white 24-pixel labels. They fade in over 12 frames; more than four are shown four to a page with a ▲ and a ▼ bar.
- Title menu: six entries from `title.area`, the extras page (CG, scene, music) from `title2.area`, cells of `title_p.akb` in four 42-pixel state rows. Continue and load are grey without saves; CG, scene and music need bytes 3002, 3003, 3004.
- Message window: a band at y = 508 (rows 212..424 of `message_p.akb`, an alpha mask filled with the window colour) under faint lines (rows 0..212). Defaults: red 0, green 25, blue 46 of 100, 30 % transparent.
- Message text: 24-pixel letters in 28-pixel cells from x = 152, lines 42 apart, 30 cells to a line; one or two closing marks may hang past the end. The scripts keep the cell and the line distance in globals 30 and 31 (and call `Font.0` with the cell): a message of four lines uses 26 and 37. Checked under Wine letter by letter. One message in S0501 gives its text to `BackLog.2` instead of `BackLog.3`; it is shown all the same.
- Window buttons: a ring around the `MENU` ball (the ball folds the ring away). Ball and ring backdrop are 302-pixel cells of `menu_p00.akb`; the eleven buttons and the hide button are 40-pixel cells of `message_p.akb`. `mes_o.area` ids 1..11: save, load, quick save, quick load, loop voice, jump, backlog, auto, skip, skip-all, settings. The hide button and window are relative to the window top. Loop voice repeats the line's voice. The jump runs to the next scene, choice or unread text under the skip picture (`skip.akb`) and is grey on unread text; skip-all passes unread text too. Resting the pointer on a button shows its tooltip in a balloon from `message_p.akb` (can be turned off in the settings). With the same clicks the jump stops on the same line as the original under Wine.
- `MesWnd.2(0)` (before scene changes and the clothes-change movies): the band with its text, the name plate, the portrait and the hide button fade out over 12 frames while the script waits (a click does not cut it); then they are hidden. Over the same 12 frames the ring folds into the ball: the eleven buttons slide in a straight line from their places to (1088, 596), the ball's middle less half a button, staying opaque; the backdrop shrinks to nothing about its middle while it fades out; the ball shrinks the same way without fading; at the end they are hidden. With the ring folded only the ball shrinks. With no window up or with the scene skip on it goes at once. Under Wine (S0008 message 840, S0405 message 100) the window and its text faded out after the click before the screen changed, and the ring folded as described, the buttons meeting over the ball.
- The window comes back the other way at the next message after it (or at `MesWnd.2(1)`, which the scripts call a few times): the band, name plate, portrait and hide button fade in over 12 frames, empty, while the script waits (no click cuts it); the backdrop and the ball grow from nothing about their middle, the backdrop fading in, and the buttons slide out from the middle to their places, fading in. Then the text starts. With the scene skip on it is there at once. Under Wine (S0008, before 「装備しました」) the window and the ring came in this way and the text started after.
- Under Wine both took 12 steps about 33 ms apart (0.4 s), as often as the program drew there while it waited; here they take 12 ticks.
- Click wait: hourglass of `message_p.akb` (ten 76 x 80 frames down from (1280, 0)) at (1204, 640), a frame every tenth tick, 200 ms.
- Window parts are placed relative to `/Config/MesWnd/Pos` (hourglass at Pos + 132), which the program only reads; the config screen has no control for it.
- Name plate: left cap, 14-pixel middle pieces for the name's width, right end with flourish, from row 584 of `message_p.akb`, each over the same piece of row 643 filled with the window colour. Plate at (47, 498); the name 69 in and 17 down.
- Text: glyphs about 24 pixels tall every 28.3 pixels from x = 152, lines 41 apart, bold with a one-pixel black edge.
- Window portrait (`Game.10` subs 6, 8, 11 to 13): the face of the body picture, cut by a window per character, drawn at 45 % at (-144, 440), cheeks over it; the name plate moves to x = 210 while it is up.
- Standing characters: the slot gives the centre (slot 1 at -400, 2 and 3 at +400 from the middle); top edge = (1 - size) · a - size · k, with a and k by character (`chNN`). `Game.13.6` takes cheeks, 13.8 moves at once, 13.13 lets one vanish. A character put into slot 1 slides in from 48 pixels to the left while it fades in, one put into slot 2 from 48 pixels to the right, and one that leaves slides back out the same way; a new picture for a character already in the slot does not slide. White pictures (`chNN_05` to `chNN_07`) are a flash: sub 0 with one puts up the character's own picture under it, sub 13 (slot, picture) takes the character away under it. Either way the white picture starts whole, is added to the screen and fades out over the change; only the last one of a change is shown. Event pictures are copied without their opacity.
- `Game.961`: a voice the next message does not cut. `Game.14`: auto save.

### Settings, sound, save, load and backlog

Drawn from the game's own layout (`games/apeiria/system/`, shared with [言の葉舞い散る夏の風鈴](kotonatsu.md)).

- A column of buttons at the left switches between settings, sound, save and load, resets the settings page shown (without asking), goes to the title, opens the backlog and leaves.
- Settings and sound are long pages that scroll. The sound page has the main volumes (H-scene sound effects have their own), a slider per character voice with samples, and the switch that lets the next line cut a voice.
- Save and load: 100 manual, 10 quick and 10 auto slots in one list, with thumbnails, jump buttons, the latest quick and auto save at the top, and a delete mode.
- A manual save opens a note box for up to 32 bytes of Shift-JIS.
- Backlog: full screen with three messages, or a window over the game with one; voices can be replayed, looped and played one after another. Its lines break where the message window's do.
- A notch of the wheel moves a page half as far as a click on the scroll arrow. The balloons of help are drawn in the engine's own bold letters.
- The newest manual save is marked in orange. A save made from the game keeps the whole screen as its picture; one made after passing another of these pages keeps the picture without the message window.

These screens were compared with the original by screenshots in [言の葉舞い散る夏の風鈴](kotonatsu.md#compared-with-the-original), which shares the code, but not in this game. The arrow keys, Escape and the decide and cancel sounds on them are not checked or not done; the screen effect speed is stored but changes no transition; the look of the disabled auto-save box and the meaning of the stored right-click value are assumed.

### Voice-timed picture changes (`Game.1007`, `.vo` files)

A set time after the line starts in the message window (the time counts from that tick, not from the voice), the window portrait (0), a standing character (1), the event picture and its difference picture (2) or Apeiria on the hologram (3) change to the face the file names, with cheeks if its flag is set. Kinds 2 and 3 fade. The script never waits for it. `.vo` layout (older than ふゆから、くるる。's): head of three u32 (count, what changes, milliseconds), then 792-byte records (slot, size, flag, three 260-byte names).

- Window portrait (0): changes at once when the time comes. The set-up only stores the picture; the step at the time builds the portrait's cross-fade on a temporary animation and runs it to its end in the same step, so nothing fades. Under Wine (S0002 message 398, `ap_b0121.vo`: portrait at 3587 ms) the portrait changed in a single video frame at 3.60 s after the line started, as the file says.
- Standing character (1): changes at once when the time comes, no fade. Under Wine (S0002 message 100, `ap_b0033.vo`: one record, 4992 ms) the character changed in one video frame at +5.03 s, none before it; the later small changes are mouth movement. In the code, kinds 1 and 3 are set up and stepped the same way: the set-up makes the new picture (for kind 1, the character's current picture with the new face pasted in), queues a 12-frame cross-fade key on the sprite and starts it, which keeps the sprite's current picture as the old one; the step at the time steps it once a frame. The face goes on at once at set-up only when the character has a second picture or the screen query of the face call says so, and that would have shown at the start of the line, not at the time. Why Wine swaps kind 1 in one step and fades kind 3 is still not known, so the runtime keeps the swap. A character whose size changes is changed at once too.
- Apeiria on the hologram (3): the old picture crosses over to the new one in 12 ticks. A tick of `n` of 12 is level `255 n / 12`, and each channel, alpha included, is `old * (255 - level) / 255 + new * level / 255` (each product rounded down). Under Wine (S0005 message 96, `ap_a0200.vo`) her face cross-fades in about 12 steps (both mouths show half way), not in one frame. A picture that is not up, or that the change moves or resizes, comes at once.
- Event picture (2): the new picture (with its difference pictures) comes in over the old one at 22 of 255 opacity a tick, whole on the 12th tick, above the characters. Under Wine (S0001 message 333, `ap_b0006.vo`: 1184 ms) it started 1.2 s after the line started and went in 12 steps over about 0.42 s (the game ran about 2.5 times slower than native there; the delay is in milliseconds and was not slowed).
- The next message ends a fade that is under way at once. A change whose time has not come yet is made at once, except the window portrait, which is dropped (the engine only updates the saved keys). Sub 1 cancels a change that has not come, nothing is applied; the scripts never call it, and what it does to a fade under way is not known (the engine stops it where it is).

### Movies

With movies on (the starting setting), scripts ask for clothes-change movies (`Game.999`, `chNN_chg.vsd`) and move the screen copy a shake uses (`Sprite.13`). The movie is played: `Game.999` sub 0 (file) starts it on a layer of the screen's size (1280 x 720, at the corner, over the scene) unless `/Config/SceneSkip` is 1, and `Movie.3` waits for its end and answers 0 (with no movie playing it answers 0 at once). Global 55 bit 13 is set while a movie plays. When it ends its last picture stays on the layer, and the script then sets up the new standing pictures behind it. Sub 1 fades the layer out over 32 frames, the script waiting (a click does not cut it), and stops the movie. The runtime plays the movie full screen while `Movie.3` waits, which looks the same as the layer because the movie fills the screen, and keeps the last picture over the scene until sub 1.

- Cutting short: `Movie.3` reads the input while it waits. When global 55 bit 11 is set (the scripts set it at game start and clear it on the title screen), Escape, Delete or the secondary click cuts the movie short, and so does Ctrl held down unless bit 14 is set too (S0513 sets it for a while). `Movie.3` then answers 1. The primary click and keypad 0 do nothing. This holds for the full-screen movies of `Movie.0` too (the opening, ev0400 and others): the scripts keep the answer in global 18 and on 1 put up the picture the movie would have ended on. A clothes-change movie cut short is not stopped: it goes on playing on its layer while the script sets up the new standing pictures, and sub 1's 32-frame fade runs over it still moving; then it stops. The scripts ignore the answer for these. The runtime does the same; a full-screen movie cut short is closed.
- Moving backgrounds, with movies on: `Movie.1` (snow, the event pictures that move) plays a film in the scene layer, under the characters. Its `.mov` file says whether it repeats (the `bcg` films do); the others stop on their last picture. `Movie.0` starts at once in the same place, and some scenes go on over it without `Movie.3` (`matrix.vsd`). `Game.12` sub 10 then only names the still. A new film over a running one fades in over 4 or 8 pictures in the original; here it cuts.
- Draw order: everything on the screen is one list of sprites sorted by priority. The scene layer is 0; Apeiria on the hologram 0 to 2 by her place (2 at the left, 0 at the right) and the hologram panel 1; standing characters 5 plus their depth (5 to 8); the movie's layer (layer 6, made by `start.mes` with `Sprite.0`) 12, as are the attacks; the message window from 36 (band 36 to 38, hourglass and ring 40 and 41). So the movie lies over the scene, the hologram and every standing picture, and under the message window. The runtime draws the movie's last picture in the same place, after the characters and the panels and before the window.
- How it plays: through DirectShow, made with `CoCreateInstance`. The program imports no DirectShow DLL itself (its imports are KERNEL32, USER32, GDI32, ADVAPI32, SHELL32, ole32, OLEAUT32, WINMM, d3d9, d3dx9_43, SHLWAPI and IMM32). It makes a filter graph (CLSID_FilterGraph) and asks it for IGraphBuilder, IMediaControl, IMediaEventEx (events come as window message 0x8001), IBasicAudio (volume) and IMediaSeeking (in frames if the graph can, else in time). Through the filter mapper (CLSID_FilterMapper2) it lowers the merit of every other filter so that Microsoft's MPEG-1 splitter (CLSID_MPEG1Splitter), video decoder (CLSID_CMpegVideoCodec) and audio decoder (CLSID_CMpegAudioCodec) are picked, and puts the merits back afterwards. It adds two filters of its own: a source that reads the movie out of `movie.arc`, skipping the `VSD1` head, and offers it as an MPEG-1 system stream (MEDIATYPE_Stream, MEDIASUBTYPE_MPEG1System); and a renderer that takes only uncompressed 32-bit RGB video (MEDIASUBTYPE_RGB32) and draws it into the movie's layer. Then the graph renders the source's pin. On Windows all of these classes are in quartz.dll.
- A `.vsd` is a plain MPEG-1 system stream behind a head: `VSD1`, a u32 that gives the length of the padding (0x4b400), and that many zero bytes. The clothes-change movies hold video only: MPEG-1 video, 1280 x 720, 250 pictures, 30 a second (8.33 s). The sequence header gives picture rate code 5 (30 a second) and the time stamps step by 1/30 s; there is no pulldown. FFmpeg reports 60 as r_frame_rate only because it counts MPEG-1 video in field ticks; the picture rate is 30. The runtime's decoder takes the rate from the sequence header, so it plays them at 30 in real time. The clip has its own 19-picture fade to black, and its last picture is black. The other movies also carry MPEG-1 layer II sound.
- What Wine needs to play them: Wine's quartz builds the graph, and the three Microsoft classes are served by winegstreamer (MPEG-I Stream Splitter, MPEG Video Decoder, MPEG Audio Decoder), which hands the work to GStreamer of the game's architecture, 32-bit. That GStreamer needs mpegpsdemux and mpegvideoparse (gst-plugins-bad), an MPEG-1 video decoder (avdec_mpeg1video from gstreamer1.0-libav, or mpeg2dec from gst-plugins-ugly), and for sound mpegaudioparse and mpg123audiodec (gst-plugins-good); the decoded pictures must reach the game's renderer as RGB32. Earlier Wine checks had only the base and good plugins for 32-bit, so no movie played there; with the 32-bit plugins above (Wine 9.0) the movies play.

Checked under Wine (S0008, leaving message 840, movies on, `/Config/Movie/Play` 1):

- Before the movie: Apeiria in her old clothes fades in (the standing character's 12-frame cross-fade, `Game.13` sub 2), then the message window fades out (`MesWnd.2(0)`), then the movie starts. Wine's first start of the decoder added a pause before the first picture (4.5 s in one pass, 0.2 s in another); that is Wine, not the game.
- The movie fills the screen and nothing is drawn over it: no window, no character, no hologram, no ring. It played in real time at 30 pictures a second. A primary click while it plays does nothing.
- Natural end: the last picture (black) stays, then the scene with her new clothes fades in linearly over 32 equal steps (sub 1), then the window fades in and 「装備しました」 is typed. Between the movie's end and the fade there is about 0.5 s of black. That is not a wait of its own: after `Movie.3` the script hides some layers, puts up the new standing pictures and applies them with `Game.13` sub 2 (a 12-frame cross-fade, the same as before the movie), which runs under the black layer; Wine ran the game at about 30 frames a second here, so 12 frames took about 0.4 s.
- Escape while it plays (global 55 bit 11 set): the wait ends, and about 0.5 s later (the same 12-frame apply) the 32-step fade to the scene starts while the movie goes on playing under it; then the window fade-in and the text.
- Without the movie (`/Config/Movie/Play` 0) the script takes another way: the screen goes to white over about 16 steps, stays white for 0.3 to 1.0 s, and fades from white to the new scene over about 16 steps.

The runtime does the same in the same order, with these frame counts: her 12-frame fade-in, the window's 12-frame fade-out, the movie (8.3 s), about 12 frames of black, the 32-step fade, the window's 12-frame fade-in, then the line.

Not known: whether sub 1 waits when the scene skip is on (here it does not).

### Screen effects

- Shake (`Game.993`): sub 0 sets up, 2 picks one of two tables of eight offsets (sideways only, or both ways, up to 16 pixels), 3 starts, 1 stops. One offset per step (a sixtieth of a second). What moves is not the screen but a half-transparent copy (128 / 255) of the background and its difference pictures, laid over the still picture under the characters.
- Zoom flash (`Game.1005`): zoom to 120 %, turn white, fade back over 16 frames (as in ふゆから、くるる。). With the scene-skip setting on the original does nothing here; the setting is not offered, so it reads as off.
- Attacks and spells play as the executable's keyframe animations (16 ms steps); the script waits while an effect blocks.
  - `Game.998` attacks: kinds 0 to 17 (sub 0) build sprites from the attack sheets with moves, fades, turns, scales and wipes. Bullet streaks, fireball, sword rain, slashes and white flashes use the executable's per-frame code, ported with its random numbers. Sub 1 keeps an attack up until sub 4 takes it down. Kind 14 shows the ev1701 pictures in turn, each drawn into the background as its fade ends, so they stay.
  - `Game.1000`: specks at the top of the screen (subs 0 to 2).
  - `Game.1001`: screen effects (subs 0 to 21, 255), including the random slashes of sub 6.
  - `Game.1002` spells: mosaic in/out (0, 1; block size to another over a number of frames), cross fade with a rule (2, 3), dark red screen (4), flash (5), cut between two event pictures (6; the second goes into the background), glitch bars (9), rule reveal (10).
- Around each attack the scripts copy the screen to sprite 7 (`Sprite.3`), fill it with black (`Sprite.6`, sprite 0) and afterwards copy it back. Where they do not copy it back, the background and event picture stay black, under the characters, until a new background.
- What effects draw into the background (`Game.998` kind 14; spells 4 and 6) is kept with the scene like the conclusions list: under the characters, saved with the scene, gone when the script sets a new background. A screen left covered by spell 0 or an increasing spell 1 is a sprite over everything and likewise stays until the background changes.

### αMAIL (`Game.1012`)

Phone frame (`SLD.akb`); mail list of `mail01_p.akb` with tray label (sub 0, list A or B); newest mail row (byte 1200 or 1400, set by sub 11); "new mail" notice with count (subs 5, 6); selected row (8, 9); open mail on `mail02_p.akb` with body text (3, 4), scrolled by pages of 381 pixels (10).

- Sub 7 puts the Apeiria system window in the panel instead of the list, at (309, 36). Sub 14 puts a mail in the first free byte of 1400 to 1499.
- That window has no phone frame behind it. Its emblem turns through four cells, one each 100 ms (so does the DNA PC's, `Game.1014`). In mode 1 "Deep Learning mode" is written in it, a letter each 100 ms, then none to three dots, changing each second. The wing on the new mail notice beats every 500 ms.
- Sub 0 while the panel is up only draws the list again: the panel, its notice and the open mail stay.
- Mail text: cells of 14 pixels, half that for a half-width character, on 16-pixel lines, 30 cells to a line. The program leaves out half-width colons.
- The white list shows 447 pixels below its top; its last 42 rows fade linearly into the glass.
- Open (sub 1): wipe in from the middle through rule 46 over 64 frames while 50 specks of `light.akb` rise into it. Close (sub 2): shrink to a tenth of its height about its middle over 16 frames. The script waits for both.
- The open is the same code as Casablanca's (checked in `apeiria.exe`: sub 1 at 0x477db0 is instruction for instruction the same as Casablanca's 0x479720 apart from addresses). It starts one sprite wipe of the panel through rule 46 (0x2e) over 64 frames (0x40) with flags 0x2000102 (0x477f2c..0x477f34, start 0x4c2200) and waits for it. The set-up (0x4c1370) steps a level from one step up to 512 in `512 / (frames - 1)` units (the first frame already draws with one step: the set-up stores the step as the level and the draw adds it after drawing) (the float constants at 0x534654 = 512.0 and 0x53460c = 255.0 are as in Casablanca), and the rule-mask step (0x4c1a60, in the vtables at 0x5317e0, 0x532c48, 0x532f4c) gives a pixel of rule value r the opacity `min(its own opacity, level - r)`, nothing below r and no change once it is its own: a soft edge 255 levels wide. The panel is whole on the 62nd frame (63 steps), before the 64 the animation lasts (confidence high: both functions match Casablanca's 0x4c3190 and 0x4c3880 byte for byte but for data addresses).
- The same mask step serves every rule wipe of a sprite (flag 0x100): the hologram's rule 47 wipe over 12 frames (flags 0x2000102, 0x467fba), the wipes at 0x45b854 (flags 0x102, 16 frames, rule 35) and 0x48217e (flags 0x102, rule 60, the black wipe of the random slashes), so all of them have the soft edge 255 and the level stepping above, not a narrow edge. The runtime draws the hologram's wipe (her own opacity capped by `level - r`, 12 frames, whole on the 12th), the effect sprite wipes of `effects.rs` (their level is `(frame + 1) * 512 / (frames - 1)`) and Casablanca's board change (rule 1, 24 frames, flags 0x102 at 0x455e47) this way.

### Apeiria on the hologram (`Game.1013`)

Top or bottom half of `sld_mini.akb` under the characters; over it a window of her picture at half size with expressions drawn over it; at 230 / 255 opacity on the top half.

- Sub 2 way 0 on the top half: wipe in from the middle through rule 47 (`47.bin`, laid over the panel) over 12 frames while 50 specks of `light.akb` rise from the bottom of the screen into the panel (`CMiniLightAnime`).
- Way 0 on the bottom half, and way 2 on either: fade in from nothing over 12 frames.
- The script waits for both (the 12 frames, about 0.2 s at the engine's 15 ms tick), and while sub 3 fades her and the panel out over the given frames. Shown again while up, she comes again the same way; shown while still coming, the script waits.

### Pictures over the scene

- Copies of one picture at fixed spots (`Game.995`, the virus swarms; tables for 1, 2, 4, 8, 16, 32 copies, scaled about their centres). Subs 1 and 2 (time, wave, to, from) fade them in from nothing to their opacity, or out, over `time` frames while the script waits. Wave 1 wavers the first copy row by row (from 256 pixels and 20 degrees a row to nothing, or back); scripts never use it. Sub 4 (copy, only 0 does anything): black smoke (`ch08_02_03.akb` at (384, 104), wavering 64 pixels, 1 degree a row) comes to opacity 128 over 128 frames and goes over 128 more, while the first copy, from the 32nd frame, fades in to 255 over 256; the script waits 288 frames. Sub 5 (copy): a shown copy swells to double size over 12 frames, holds 2 and shrinks back over 12. Sub 6: the shown copies hop one after another, 10 frames apart: 224 pixels up in 4 frames, growing to 1.2 (which they keep), and after 2 down in 4. Sub 7 gives every copy size 1.2 at once. Sub 8: every copy, 10 frames apart, fades in from nothing while swelling to double size over 8 frames, and after 2 fades out while swelling to triple over 4. The script waits for subs 5, 6 and 8; cut short, each leaves its end state. The copies and the smoke are part of the scene: over the background and event picture, under the standing characters, the smoke (priorities 0 and 1) over the copies.
- Deduction board, 1016 x 424 at (132, 15) (`Game.994`). Sub 0 sets it up empty and sub 1 drops it, both at once. The others take 24 frames (12 for sub 5) and the script waits for each; a click does not cut them short.
  - Sub 2 (file) opens it: the picture grows from a line in the middle to its full height. Sub 3 closes it the other way.
  - Sub 4 (file) puts a new picture over the old one: in Apeiria it fades in, in Casablanca it wipes in through rule 1 (`01.bin`, over the whole screen).
  - Sub 5 (y, x, file) shows the new picture at once and a marker, `d00_00.akb`, zooms from double size to its own over 12 frames at (x, y) of the screen, then goes.
  - With `/Config/SceneSkip` at 1 the engine skips subs 0, 2, 3, 4 and 5 (no board change, no animation, no wait) and the runtime does the same; sub 1 always runs; the setting is not offered here, so it reads as off.
- Notes panel `k01_0N.akb` at (145, 0) and explanation screen over `kbg.akb` (`Game.996`), the scene with the frame and picture drawn in:
  - Subs 13, 14: a new one fades in over the old over `time` frames while the script waits (sub 13's rule is unused).
  - Sub 15: the new one blinks over the old (after 42 frames fades out over 8, after 128 more back in over 8).
  - Sub 19: fades in again and again over `time` frames until sub 16 stops it where it is.
  - Sub 17: fades the screen out over 12 frames, script waits. Sub 18: draws it into the background or picture layer, staying until the background changes.
- Item panel at the left, bottom at y = 495 (`Game.997`): opens like a screen switched on, a line 1 % high growing to full width over 8 frames, then to full height over 4; closes by height to nothing over 12. The script waits for both.

### Explanation slides (`Game.991`)

Lecture slides: a background (`tbg.akb`, kind 0, or `wbg.akb`, kind 1) with a 1280 x 3880 layer over it, which the script moves up and down so the screen shows a 720-line window. The pictures (`tNN_NN_NN.akb`, `wNN_NN_NN.akb`) are 1280 x 720 or taller, mostly transparent, and drawn over the screen's scene (the backgrounds are translucent at the edges). The slide sprites are under the standing characters (background picture priority 0, layer 1, second picture 2; characters 5 to 8) and so under the message window too, so a character left on screen would be drawn over the slides. The scripts never show both: on the four choice paths run headless, no line or wait has the slides up together with a standing character or Apeiria on the hologram (under Wine at S0405 the script cleared the room's character and the hologram before the first slide), so this order never shows on screen. The window portrait is drawn with the message window, over both; under Wine at S0405 message 104 a portrait appeared over the slide and the window.

- Sub 0 (kind) makes it, sub 1 drops it (both at once; sub 0 does nothing when it is there). Sub 2 (file) copies a picture into the layer's top left corner at once and shows the panel. A copy replaces what was there, so a slide drops the bubbles of the one before; a shorter picture leaves the lower lines of a taller one.
- Sub 4 (frames, file): the picture fades in over `frames` frames while the script waits. Each channel, alpha included, goes linearly from the old line of the layer to the new one (a plain blend of the two, not the old picture drawn under a fading new one). Sub 3 (frames, rule, file) also makes the script wait `frames` frames, but shows nothing until the end (see below). Scripts use 12 or 24 frames. Under Wine (S0405, `t02_00_01` and `t02_01_00` on leaving messages 103 and 104, 24 frames) the fade took 24 steps, what the old and new pictures share stayed constant, and the next line's text came only after it. It does not look linear (about 0.09, 0.30 and 0.58 of the way at a quarter, half and three quarters of the time) because the layer's alpha is blended too: where the old line is transparent black, the new colour and its opacity both grow with the level, so what shows grows about as its square. The runtime's frames of the same fade give 0.07, 0.26 and 0.57, step for step within 0.003 of the Wine capture.
- Subs 3, 4, 7 and 10 take no click: the wait runs its whole length and the click is not kept for the next line. Under Wine (S0502, sub 10 on leaving message 126: 12 steps of 8 or 9 pixels, 100 pixels up, linear) clicks at the start and in the middle of the scroll changed nothing, and the next line's text came 0.1 s after the scroll, as without clicks.
- Sub 10 (frames, y, x) moves the layer in a straight line from where it is, and the script waits. Sub 12 does the same while the script goes on (a slow scroll through several messages). Sub 11 (y, x) puts it there at once; a running scroll is not stopped and puts the layer back on its way at its next frame (the scripts never call sub 11 during a scroll). A move is a key added to the layer's key list, from where the layer is at the call to the destination, and the list is started over from its first key; a finished list is emptied. So a sub 12 while another sub 12 still runs plays the first scroll again from its own start to its end, then the second from where the layer was when it was asked for. Under Wine (S0509, scroll from -100 to -500 on leaving message 268, the next sub 12 to -1000 on leaving 271): with quick clicks the layer jumped back to -100 at the second call (it was at -401), replayed the first scroll to -500, jumped to about -406 and scrolled to -1000; when the first had already ended the second ran from -500 to -1000 with no jump. Only this script does a sub 12 after a sub 12, and sub 10 is never called during a sub 12 (here sub 10 replaces a running scroll). Sub 6 runs the animation to its end: a running scroll jumps to its destination (it does not stop where it is) and a blinking picture is left shown. Under Wine (S0505: sub 12 to -240 on leaving message 409, sub 6 on leaving 410) a quick click snapped the layer from about -50 to -240 in one frame, and the next scroll started from -240.
- Sub 7 flushes it the same way and fades the layer out over 12 frames while the script waits; the background stays until sub 1. Sub 8 flushes it first, so it leaves the end position, and leaves the background and the 720 lines that show in the scene's background, which stay until the background changes; the lecture scripts do this before they drop the panel, so the new background wipes in from the slide.
- Subs 5 and 9 are only called by the library script when it rebuilds the panel after a load, from the values it saved under Save key 65 (0: kind and picture, 3: position; scripts never write 1 and 2). Sub 5 (file) puts a second picture over the screen that blinks (shown, after 42 frames out over 8, after 128 more back in over 8) and sub 9 (frames, _, file) one that fades in over `frames` frames again and again, until sub 6. They draw at the screen's corner, not in the layer.
- The panel is kept with the scene in saves, so a load brings it back at once; the library script's rebuild then does the same again with no effect.
- With `/Config/SceneSkip` at 1 the engine skips every sub but 1 (no picture, no scroll, no wait) and the runtime does the same; the setting is not offered here, so it reads as off. Casablanca has the code but no slides and never calls more than sub 1, which does nothing there.
- Sub 3 (frames, rule, file; scripts call it 32 times, always after a sub 2): the rule is not used. It loads the picture as a sprite of its own and fades that sprite from 0 to 255 over `frames` frames (255 * n / frames at step n), and the script waits for it. But the sprite gets priority -1, which keeps it off the screen's sprite list, so the fade is never drawn: nothing changes on the screen while the script waits (a running scroll goes on). At the end the picture is copied into the layer's top left corner just as sub 2 does (a plain copy of every pixel, alpha included: no blend with the layer's lines; a shorter picture leaves the lower lines of a taller one), so it appears at once, wherever the layer is scrolled. Unlike sub 2 it does not show a hidden panel. The runtime does the same.

### DNA PC (`Game.1014`)

Its screen goes into the background, the monitor over it; the system window at (305, 37) is pieced from `apeirasystem.akb`.

- Sub 1 opens the window (height grows from nothing about its middle over 16 frames); sub 2 closes it the other way; the script waits. Sub 3 hides the strand with the window.
- Sub 4 brings in a DNA strand: `RedLine.akb` and `BlueLine.akb`, 16 x 430 each at (330, 15) in the window, rows shifted sideways along a sine wave 85 pixels wide, half a degree a row, the wave advancing 2 degrees a frame with blue half a turn behind. Blue over red in the top 200 rows, red over blue in the next 200.
- It fades in over 16 frames; sub 5 fades it out over 16; the script waits. Meanwhile the window shows only its background, without emblem and bar.

### HP gauges (`Game.1015`)

- Five gauges cut from `hp.akb`: green from half, orange from a tenth, red below, a skull at 0. Sub 4 queues steps (slide in or out over 12 frames, move HP, wait), each starting once the gauge is free; sub 9 ends them all at once. Sub 11 queues the top gauge going empty and full 50 times.
- Slide in to x = 8 (sub 1) or out to x = -424 (sub 2) over 16 frames; sub 3 moves HP over 128 frames; the script goes on meanwhile.
- A gauge whose HP drops shakes for 16 frames, going right, down, left, up by 2 pixels (drop up to 20), 8 (up to 40) or 16.
- Sub 6 (id, interval, count, delta, gauge) moves a gauge's HP by delta every interval ms, count times, kept between 1 and 100, ending at 1; sub 7 (id, gauge) stops it.
- The original also writes HP to word variables 100 to 104; scripts do not read them.

### Conclusions list and mail screens

- Conclusions list (`Game.992`): 250 x 51 cells of `dnapcA_mailparts.akb` (column v / 100, row v % 100) for the bytes from 1300, as many as byte 1320 says, the last seven, last first, drawn into the background from (356, 103) down; a value under 100 gets 100 added once drawn. Sub 1 (text, page, cell) draws a mail into the background the same way: header cell of the same sheet at (655, 73), black text, 20 characters a line (a line break right after a full line leaves an empty one), in a 300 x 272 view at (641, 161), scrolled by page.
- Mail forward screen (`Game.1016` sub 0, with the mode): a modal selection over the DNA PC background.
  - Lists the mails whose byte is set (1001, 1002, 1003, 1100 twice, 1101 twice, 1102 four times; mode 1 only the first three), packed from (353, 95) down in 32-pixel rows of `dnapc_mailparts.akb`, each with a check box at (860, 100); forward button (メール転送) at (929, 389). Hit areas in `mailselect.area` (ids 0 to 10 for rows, 20 for the button).
  - The checked row starts as byte 0 (255 for none). Clicking a row checks it and wakes the button when its number is byte 1 or 2 (or in mode 1); otherwise the screen ends at once with that number. The button ends it with the checked row's number; clicking the checked row unchecks it.
  - Opening fades the screen in over 12 frames, lifting the script's cover; input waits for the fade. Story scripts use mode 1. Frontends answer it as a selection over the listed rows. No close button.
  - Sub 1 draws the list into the background, with no selection: the rows listed by the bytes and the mode of the last sub 0, and the forward button off, until the background changes. The program keeps the place in the list of the row last clicked and checks the mail of that number here.
  - Looks: a row under the pointer comes from x 501 of the sheet; the check box shows the check (y 19). The active button under the pointer is y 60 (y 0 normal, y 180 off).
  - Right click, Escape and Delete do what the settings say for a right click: hiding the message window (the rows stay; a click brings it back), skip or auto mode, the settings or loading.

### Extras (`Game.30` to `Game.32`)

Seen state is kept across games in byte variables from 3000. A CG bit (one per picture, from byte 3300) is set when the background and layers put up by `Game.12` (subs 0, 1, 10, 12) match a row of the executable's table once the screen is shown (subs 2, 3, 4, 6, 11), or directly (sub 13). Scenes from byte 3101 and music from byte 3050 are set by scripts; bytes 3002 to 3004 open the three modes.

- CG mode: eight pages of twelve entries (`cgmode_thmNN.akb`), seen count on each, completion of all three modes at the bottom. An entry opens a grid of its pictures (from its `cg_evNNNN.akb` strip, twelve a page) over the dimmed page; a picture shows full screen, clicks walk through every seen picture to the last, then back to the grid. The wheel walks back and forth.
- Scene mode: six pages of twelve scenes; under the pointer a scene shows a slide show of `scene_thumbNN.akb` (a second each, a second's fade). Click plays the scene.
- While a scene plays (variable H 69 is 1), a right click, Escape or Delete on its text asks 「シーン回想選択に戻りますか？」 instead of the right-click setting. Yes ends the text with result 1, which the scene script takes as the sign to return to the scene list.
- Yes/no dialogs: the plain box of `dialog_p.akb` at (391, 254) over black at 127 / 255, the question's strip at (460, 301), the yes and no buttons and the "don't show again" box at their `dialog.area` corners.
- Music mode: 41 tracks in eight slanted rows of `music_title.akb`, scroll bar, music volume. CG and scene modes play `ape_27.ogg` when nothing plays; music mode stops the music it finds. Scroll bar arrows scroll one row on press, not again while held.
- Nothing is remembered between openings: each time a mode opens (also when switching between modes) it starts on its first page or the top of the list.
- Modes fade in from black and out to black: 12 steps of the 20 ms tick (240 ms); input waits for the fade. The title menu fades out with the screen.
- Arrow keys move the pointer to the middle of another button by each screen's own table (a key from no button goes to the first cell); Enter clicks. On a full-screen picture, left and right walk back and forth.

## Where things are in the executable

Addresses in `apeiria.exe` of the build above. The code itself does not name them.

| What | Address |
| --- | --- |
| `Game` command dispatch | 0x48bf50 |
| Title menu (`Game.110`) | 0x490250 |
| Message window: sheets, ring button places (0x529b08) | 0x45eac0 |
| Ring button states; tooltip lines and balloon | 0x45ffd0; 0x45f4b0, 0x460570 |
| Jump: start; end at a scene start, elsewhere | 0x45ef10; 0x45f170, 0x45f120 |
| Click-wait hourglass: sprite, frame step | 0x463720, 0x46fc80 |
| Message window: band and window colour | 0x4639c0 |
| Message window: one button drawn | 0x460350 |
| Message window: button states | 0x45ffd0 |
| Message window: close (`MesWnd.2(0)`): 12-frame fade of the band layers, hide button, name plate and portrait with the ring folding, waited with no click; ring fold | 0x4641f0; 0x460f90 |
| Message window: show (12-frame fade-in with the ring unfolding, waited with no click; at once when asked); ring unfold; the message start that shows it; `MesWnd.2(1)` | 0x463d20, 0x463df0; 0x460a60; 0x464850; 0x4b5fc0 |
| Name plate | 0x465e00 |
| Standing characters sliding in and out | 0x44a430, 0x44a560 |
| Settings pages: reset to defaults | 0x494d50, 0x494e30, 0x494c30 |
| Save rows: date and time figures; top boxes: figures, drawn | 0x472ea0, 0x472f60; 0x472d40, 0x472df0, 0x4726f0, 0x472a10 |
| Backlog: full screen, window | 0x43f350, 0x43b170 |
| αMAIL (`Game.1012`) handler | 0x4912d0 |
| αMAIL object: sheets loaded | 0x477ba0 |
| αMAIL subs 0, 1, 2, 3, 4, 5, 6, 8/9 | 0x4783b0, 0x477db0, 0x478060, 0x4788a0, 0x478bf0, 0x478e60, 0x479200, 0x479480 |
| Hologram (`Game.1013`) handler; her place, the panel's place | 0x491550; 0x468410, 0x468480 |
| Hologram: show (sub 2), fade out (sub 3), take away | 0x467eb0, 0x4681c0, 0x467720 |
| Light specks (`CMiniLightAnime`): set up, first specks, step, start again | 0x468660, 0x4689b0, 0x4688a0, 0x468c90 |
| Window portrait: face windows | 0x4625b0 |
| `Game.12`, `Game.13`, `Game.14` handlers | 0x48c710, 0x48ca40, 0x48d0e0 |
| Copies of a picture (`Game.995`): handler, set up, show, hide, subs 4 to 8; spot tables | 0x48dad0, 0x487700, 0x487950, 0x487ce0, 0x488070, 0x4885a0, 0x488930, 0x4890f0, 0x488cf0; 0x574c60 (by count through 0x4891b0) |
| Deduction board (`Game.994`): handler, open (sub 2), close (sub 3), new picture (sub 4), marker (sub 5) | 0x48ddf0, 0x453fd0, 0x454250, 0x4544e0, 0x454790 |
| Notes and explanation screen (`Game.996`) | 0x48e060, 0x46d990, 0x46e000, 0x46e170 |
| Explanation screen: fade in (subs 13, 14), blink (15), pulse (19), fade out (17), into a layer (18) | 0x46e4c0, 0x46e6a0, 0x46e880, 0x46eba0, 0x46e260, 0x46e430 |
| Wavering picture (`CRasterAnime`): step, draw | 0x46fd50, 0x46ffa0 |
| Item panel (`Game.997`): handler, open, close | 0x48e4f0, 0x45a770, 0x45ab90 |
| Explanation slides (`Game.991`): handler, make (sub 0), drop, copy a picture (2), fade in (3, 4), blink (5), fade out (7), into the scene (8), repeat (9), scroll (10, 12) | 0x48d5d0, 0x484c60, 0x46e100, 0x484d50, 0x484fc0, 0x485200, 0x485410, 0x46e260, 0x484e10, 0x485a50, 0x485790, 0x485910 |
| Sprite key lists: append a key; start an animation (key index 0 of every sprite in it; wait and click flags); wait with no click; step a move or fade; overlay cross-fade blend | 0x4c29e0; 0x4c0460; 0x4c0440; 0x4c2470, 0x4c14c0; 0x4bb8e0, 0x4bda80 |
| Sprite animation: flush (run every key to its end), sprite lookup by priority | 0x4c0670, 0x4b8030 |
| Sprites: set priority (-1 takes the sprite off the screen's list), draw the list on the screen; picture copy into a layer (mode 1: plain copy of every pixel) | 0x4c2170, 0x4c31a0; 0x4bb360, 0x4bd670 |
| Clothes-change movie (`Game.999`): handler, play (also `Movie.0`), wait (`Movie.3`), stop the players | 0x48e9c0, 0x4abdc0 and 0x42c220, 0x4abf20, 0x42c500 |
| Movie: DirectShow graph built (filters, merits); input ids for the wait (0x101 Escape, Delete, secondary button; 0x103 Ctrl held) | 0x42bd60; 0x4964e0 |
| Sprite layers (`Sprite.0`); standing character priority (5 + depth) | 0x4af2f0; 0x44a040 |
| Standing character face: new picture made, second picture loaded | 0x44a0d0, 0x44a270 |
| DNA PC (`Game.1014`) | 0x4917e0, 0x452130, 0x451ff0 |
| DNA PC system window: open, close | 0x452400, 0x452ae0 |
| DNA strand: set up, fade in, fade out, frame, rows | 0x452d40, 0x452630, 0x452800, 0x4530d0, 0x453410 |
| αMAIL light specks: set up, step, first specks, start again | 0x47a0a0, 0x47a2a0, 0x47a3b0, 0x47a5a0 |
| Sprite wipe: start, set up of the steps (level 0 to 512), step of the rule mask (opacity `min(own, level - r)`) | 0x4c2200, 0x4c1370, 0x4c1a60 |
| Sprite animation: start (waits when asked), wait task | 0x4c0460, vtable 0x532a60 |
| HP gauges (`Game.1015`): handler, set up, colours and bar, queue | 0x4918b0, 0x457600, 0x458920, 0x457c80 |
| HP gauges: slide in, slide out, HP move, step of a slide and of an HP move | 0x457890, 0x4579f0, 0x458290, 0x458390, 0x458420 |
| HP gauges: shake step, its offset tables | 0x458480, 0x534770, 0x534b50 |
| Long voice (`Game.961`) | 0x491d70 |
| Voice-timed picture changes (`Game.1007`): start, timer, the four kinds (set up, step, end) | 0x48fde0, 0x454bc0, 0x454dd0, 0x454eb0..0x4569c0 |
| Voice-timed picture changes: set up of kinds 0 to 3; step of kinds 0 to 3 | 0x454eb0, 0x455540, 0x4560a0, 0x4567e0; 0x454f40, 0x455640, 0x456330, 0x456860 |
| Voice-timed picture changes: flush and end (with the saved keys) of kinds 0 to 3; the next message's two entries | 0x455100, 0x455790, 0x456400, 0x456970; 0x455150, 0x455820, 0x4564a0, 0x4569c0; 0x454cd0, 0x454d40 |
| Voice-timed picture changes: kind 0 builds its cross-fade on a temporary animation and flushes it (0x4c0670); kinds 1 and 3 queue a 12-frame keyframe at set up | 0x454f40, 0x4c0670; 0x44a6a0, 0x4677b0 |
| Standing characters: set a body, set a face (cross-fade of 12 frames), set cheeks | 0x449cd0, 0x44b430 (0x44a6a0), 0x44b760 |
| Apeiria on the hologram: set a picture (cross-fade), add an expression | 0x4677b0, 0x467c90 |
| Window portrait: set a picture (cross-fade, shown with a fade when not up) | 0x462290 |
| Cross-fade of two surfaces (per channel `T[old][255 - a] + T[new][a]`), its product table | 0x4bb8e0 (0x4bda80), 0x57d9f0 |
| Extras (`Game.30` to `Game.32`) | 0x490990 |
| CG mode: open, page, buttons, click | 0x444640, 0x445370, 0x445000, 0x444780 |
| CG entries, pictures (and the copy the seen check reads) | 0x55cc70, 0x55d1e0 (0x562d00) |
| CG seen check, set by number (`Game.12.13`) | 0x446150, 0x4465a0 |
| CG entry grid: page, picture, next, previous | 0x448420, 0x448c00, 0x448ea0, 0x4491a0 |
| Completions; mode buttons open | 0x46eea0, 0x46f050, 0x46f110; 0x46ee30 |
| Scene mode: open, page, buttons, click, slide show | 0x4593a0, 0x459dc0, 0x459ae0, 0x459470, 0x45a410 |
| Yes/no dialog: made, drawn, item drawn; question rows | 0x4513d0, 0x451a00; 0x5299d0 |
| Back to the title or the scene list (dialog, then the scene list's end or the title) | 0x4b5260 |
| Scene bytes, slide show lengths | 0x56e8b0, 0x5299f0 |
| Music mode: open, list, scroll bar, play, volume | 0x469740, 0x46ad60, 0x46b1d0, 0x46a490, 0x46aa70 |
| Extras arrow keys (up, down, left, right): CG mode, CG entry grid, scene mode, music mode | 0x444ca0.., 0x447d00.., 0x459770.., 0x469f10.. (+0x50..+0x5c of each screen's vtable) |
| Extras fade in, fade out; key loop | 0x4a2bc0, 0x4a2d90; 0x4a6e60 |
| Standing characters: centre shift by slot, top edge by character | 0x44c690, 0x44c710 |
| Window portrait: place and size | 0x461ca0 |
| αMAIL subs 7, 10, 14 | 0x478700, 0x479790, 0x4786b0 |
| Game object (DNA PC at +0x50, HP gauges at +0x54) | 0x4b4210 |
| HP gauges: place on screen | 0x458140 |
| Timers (`Game.1006`) | 0x48f840 |
| Conclusions list (`Game.992`) | 0x491ea0, 0x453950 |
| HP over time (`Game.1015` subs 6 and 7) | 0x457b80, 0x458310, 0x458690 |
| αMAIL system window, body page, sent mail (`Game.1012` subs 7, 10, 14) | 0x478700, 0x479790, 0x4786b0 |
| Mail forward screen (`Game.1016`): handler, set up, show rows, click handling, row available check | 0x491c50, 0x45d210, 0x45e690, 0x45d7f0..0x45d9a7, 0x4a7600 |
| Mail forward screen: open and fade-in, draw one row, pointer update, right click | 0x45d470, 0x45e460, 0x45d600, 0x45db10 |
| Screen shake (`Game.993`), its step and offset tables | 0x48d380, 0x4779b0, 0x5346c0..0x534b6f |
| Zoom flash (`Game.1005`) | 0x48fa30 |
| Effect handlers: specks (1000), attacks (998), screen effects (1001), spells (1002) | 0x48ecd0, 0x48e610, 0x48f150, 0x48ee60 |
| Attacks: dispatch by kind; kind builders | 0x435130; 0x435400..0x438cc0 |
| Attacks: bullet streaks (set up, step, draw); fireball (set up, step) | 0x439fc0, 0x43a390, 0x43a530; 0x439940, 0x439a00 |
| Attacks: random slashes; sword rain | 0x43bbc0, 0x43c1c0; 0x43a7e0, 0x43aaa0 |
| Specks (`Game.1000`): set up, step, draw, end | 0x45c800, 0x45cab0, 0x45cd50, 0x45ce70 |
| Random slashes (`Game.1001` sub 6): object, step, draw; builder | 0x43b330, 0x43b0c0, 0x43afe0; 0x4822d0 |
| Spells (`Game.1002`): builders for subs 0..6, 9, 10; glitch bars | 0x489250, 0x4898d0, 0x48a000, 0x48a1c0, 0x48a4d0, 0x48a720, 0x48a920, 0x48acc0, 0x48b0f0; 0x489550 |

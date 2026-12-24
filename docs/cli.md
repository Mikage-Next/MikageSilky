# Command line

English | [简体中文](cli.zh-CN.md)

Wherever a command takes a game folder, a [disc image](running.md#disc-images) works too.

## silky-tool

```sh
silky-tool info  <game folder>                  # archives and file counts
silky-tool check <game folder> [--images]       # decode every script, MAP and image
silky-tool dis   <game folder> FK001.MES        # disassemble a script
silky-tool map   <game folder> FK001.MAP --section 1
silky-tool akb   <game folder> TITLE_BG_01.AKB title.png
silky-tool ls      <file.arc>
silky-tool extract <file.arc> <out folder>
silky-tool disc    <image.iso> -o <out folder>   # unpack a disc image
```

## silky-run

```sh
silky-run trace <game folder>                        # boot log until the title menu
silky-run trace <game folder> --result 29.110=1      # pick "Start" on the title menu
silky-run trace <game folder> --result 29.110=1 --text-only --lang zh-hans --max-calls 50000
silky-run trace <kimaten2 folder> --result 29.110=1 --result 29.42=1,2 --result 29.43=1 --text-only
```

```sh
silky-run snap <game folder> --out snaps --font DejaVuSans.ttf --lines 0,10,50
silky-run snap <game folder> --lang 1 --font msyh.ttc --lines 170
silky-run snap <game folder> --lines 99999999 --path 0,1,1   # play a route to its ending
silky-run snap <game folder> --title 257 --lines 0,20,60   # 先輩が私の妄想にドージンする: the doujinshi from the extras page
```

```sh
silky-run snap <game folder> --path 0,1 --lines 300 --trace run.json   # also write a trace
silky-run play <game folder> --plan room.json --shots shots            # click through a plan (see trace.md)
silky-run diff good.json run.json --max 5                              # where two traces part
```

`snap` runs the game with `silky-runtime` and saves PNG frames of the title screen and of the listed message lines (counted from the first line of the game). Fonts are not part of the game files: pass one or more with `--font`, in fallback order; without a font the text is left out. `--path` gives the options for the first selections in order (later ones take `--choose`); with it the run stops when the game comes back to the title, and the frame held after each movie is saved too. On ふゆから、くるる。 the routes `--path 1` and `--path 0,0` end at the two bad endings, `--path 0,1,0` and `--path 0,1,1` at the true ending with its ending movie and end card. On きまぐれテンプテーション2, `--actions` gives the buttons to take at the first action menus (later ones take the buttons not done yet in turn) and the map goes to the first place not done yet; the first five menus and maps are saved as `actionsN.png` and `mapN.png`. Its investigations need the right answers at their selections, which `--path` and `--choose` do not know, so a run can go round in one. On バタフライシーカー the search select screens are answered as a player who knows the answer: `snap` picks the options the script's answer key marks and presses OK, and saves the first three as `searchNa.png` (as the screen comes up) and `searchNb.png` (with the answer picked). The fill-in-the-blank puzzles are answered the same way (the right keyword in each blank) and saved as `fillblankNa.png` and `fillblankNb.png`. On バタフライシーカー `--skip-deductions` presses skip on a deduction screen whenever it is enabled, instead of answering it. `--plays N` (with `--path`) lets the run go through N returns to the title, the path going on through the plays and the system data carrying over; the long path in [the game's page](games/butterflyseeker.md#skip-and-chapter-6) reaches chapter 6 this way. `--xml PATH=VALUE` (repeatable) presets a value of the original's configuration, as a script's `Xml.1` would write it: `--xml /Config/Movie/Play=0` runs with the movies off.

`trace` performs no engine function; it logs each call with its arguments. Calls whose result the scripts use return 0 unless `--result CLASS.SUB=VALUE` says otherwise; with several values (`29.42=1,1,2`) successive calls get them in turn and the last one stays. Selections (`Game.20`) take `--choose`, counted from 0 (default the first option). `--lang` is `en`, `zh-hans`, `zh-hant` or `ja` (0, 1, 2 still name the `.MAP` sections); a game offers the languages it has text for: ふゆから、くるる。 English and both Chinese, きまぐれテンプテーション2 Japanese. On きまぐれテンプテーション2, `29.42` answers the action menu and `29.43` the map.

`snap --trace <file>` and `trace --out <file>` write the run's engine calls to a trace file; `diff` compares two of them and shows where they part, the first taken as right. Traces, their format and the probe for the original program are in [trace.md](trace.md).

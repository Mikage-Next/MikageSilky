# Traces

English | [简体中文](trace.zh-CN.md)

A trace is the list of engine calls a run made, in order: each `native` with its class, sub-command and arguments, each story and selection message, and each list of options and the option taken. Two traces of the same story point can be compared call by call, which shows where this runtime and the original program (or two versions of this runtime) part, without looking at screenshots.

## Making traces

```sh
silky-run trace <game folder> --result 29.110=1 --out stub.json    # engine calls answered by stubs
silky-run snap  <game folder> --path 0,1 --lines 300 --trace run.json
silky-player    <game folder> --trace play.json                    # written when the window closes
```

`snap` and `silky-player` run the real runtime, so their traces hold what the runtime itself answered. The player's calls carry the session clock in milliseconds as their `tick`; `trace` and `snap` have no clock and leave it out. A run that stops on an error still writes its trace, up to the call that failed. To compare `snap` frames with screenshots of the original, `--settle 3000` lets the pictures over the scene play on for three seconds before each saved line, as if the player had waited there.

## Comparing

```sh
silky-run diff expected.json actual.json
silky-run diff original.json run.json --ignore tick,pc,result --skip MesWnd,Wait --from message:120 --max 5
```

The first file is taken as right. Both go through the same filter: `--only` and `--skip` take classes (`Sprite`), calls (`Game.24`) or kinds (`message`); `--from` starts each trace at its first call that matches, with an optional first argument (`message:120`, `Script.0:FK002.MES`); `--ignore` leaves fields out of the comparison; `--show` sets how many calls of each side a divergence lists. Calls are matched by order. At a difference, the next calls of both sides (`--window`, 200 by default) are aligned to find where they agree again, so a missing call and a changed call show as separate divergences:

```text
compared 5 expected and 4 actual calls; the first 1 agree
divergence 1 at compared call 1 / 1:
    #0 Sprite.1(3, "BG01")
  - #1 MesWnd.3(12, 0)
  then they agree again (1 expected, 0 actual calls differ)
```

Lines with `-` are in the expected trace only, `+` in the actual one; `#n` is the call's place in its trace. `diff` exits with 1 when the traces differ, so a script can check a route against a trace kept from a good run. Ticks of two runs seldom line up (under Wine the original runs about 2.5 times slower), so against the original leave `tick` out, `pc` too unless the probe reads it, and `result` unless the spec reads that (see below).

## The file

One JSON document, with one call per line:

```json
{
  "format": "silky-trace",
  "version": 1,
  "producer": {"kind": "runtime", "name": "silky-run snap", "version": "0.1.0"},
  "game": "Doukyuusei",
  "notes": ["<game> --path 0,1 --lines 300 --trace run.json"],
  "calls": [
    {"script":"START.MES","pc":4096,"call":"Sprite.1","args":[3,"BG01"]},
    {"tick":1520,"script":"FK001.MES","pc":4120,"call":"Game.20","args":[30],"result":1}
  ]
}
```

| Field | Meaning |
| --- | --- |
| `producer.kind` | `runtime` (this project) or `original` (the game's program) |
| `game` | The game as the runtime names it |
| `notes` | How the run was made; not compared. The game folder is written as `<game>` |
| `call` | `Class.sub` for an engine function (`Game.n` for class 29, the number for a class without a name); `message` and `smessage` with the message number; `options` with the options' values; `choose` with the index taken |
| `args` | The statement's values, oldest first, without the sub-command; numbers and strings |
| `result` | What the call left on the stack for the script, if anything |
| `tick`, `script`, `pc` | The host's clock, the running script and the offset of the instruction; left out where unknown |

A file of another `format` or `version` is refused.

## The original program

Two tools record the original's calls with the same spec: the agent, which runs inside the program, and `probe.py`, which runs it under a debugger. Both write the same file with `producer.kind` `original`. Use the agent; `probe.py` is kept for Windows without a cross-compiled build and as a second opinion.

### The agent

`tools/trace/agent` builds two 32-bit Windows files: `silky-agent.exe` starts the game's program held at its entry point, loads `silky_agent.dll` into it, and lets it run. Inside the program the DLL

- puts an `int3` at each breakpoint of the spec and reads the call in its own exception handler, so a stop costs microseconds instead of a debugger round trip, and no Windows Python is needed;
- can run the program's clock faster (`--speed`): `timeGetTime`, `GetTickCount`, `QueryPerformanceCounter` and the waits (`Sleep`, `MsgWaitForMultipleObjects`, ...) go through it;
- presses keys and clicks for a plan: `GetAsyncKeyState`, `GetKeyState` and `GetCursorPos` see the plan's keys and mouse, and the clicks are posted to the window in client coordinates, so there is no `xdotool`, no screen offsets and no window that has to be mapped;
- ends the run itself when a call comes (`--until`) or after a number of calls.

On Linux:

```sh
tools/trace/wine-setup.sh       # once per machine: packages, Xvfb :78, a Wine prefix, the agent
tools/trace/original.sh --exe <game folder>/ButterflySeeker.exe --spec bs-1.0.1.0.json \
    --plan bs.json --ctrl --speed 4 --seconds 600 --out original.json --game ButterflySeeker
silky-run snap <game folder> --lines 1010 --xml /Config/Movie/Play=0 --trace run.json
silky-run diff original.json run.json --ignore tick,script,pc \
    --skip message,smessage,options,choose,BackLog.3 --leftovers
```

`original.sh` takes Linux paths and hands them to `silky-agent.exe` as Wine paths; on Windows run `silky-agent.exe` with the same options. It prints one line when the run ends, with the number of calls, how it ended, and how often each rule fired; the same goes into the trace's `notes`. Its exit code says whether the run can be trusted:

| Exit code | Meaning |
| --- | --- |
| 0 | The run ended as asked: a `stop`, `--until`, `--max-calls`, or the time was up with no stop asked for |
| 3 | It ended early or recorded nothing: the program crashed (the fault is named), closed itself, put up a message box (its text is noted) or stalled, or the stop asked for never came |
| 1, 2 | It could not start: no such file, another build of the program, no X server; wrong options |

Each call is written as it happens, so a crash loses none. The summary also counts the calls that could not be read and those the spec's `only` left out.

| Option | Meaning |
| --- | --- |
| `--exe`, `--cwd` | The program and the folder to run it in |
| `--spec` | The probe spec (below); without one nothing is recorded, but plans and the clock still work |
| `--out`, `--game` | The trace to write; the game's name for its header |
| `--plan FILE`, `--rule 'PATTERN=ACTIONS'`, `--idle 'MS=ACTIONS'` | What to press, and when (below) |
| `--until PATTERN`, `--max-calls N`, `--seconds N` | End the run at the first matching call, after N calls, after N seconds (600 by default) |
| `--stall N` | End the run after N seconds without a call (240; 0 never does) |
| `--any-build` | Run a program whose SHA-256 is not the spec's |
| `--no-draw` | Leave out the program's drawing (below) |
| `--seed N` | The seed of a plan that plays at random (below) |
| `--ctrl` | Hold Ctrl from the start, which skips text the program counts as read |
| `--speed F` | Run the program's clock F times as fast |
| `--clock`, `--tick ADDR` | Write the game clock in milliseconds, or a frame counter read at ADDR, as each call's `tick` |
| `--arm-after S` | Let the start-up run S seconds before the breakpoints go in |
| `--shots DIR` | Folder for the `shot` action's screenshots (BMP, the window's client area) |
| `--live FILE` | Where the calls go while the run lasts (default: the trace's name plus `.live`), one per line; lines starting with `#` are notes. Actions written to the same name plus `.do` while the game runs are carried out, see below |

A plan is a JSON file. Each rule matches calls the way `diff --from` does (`Class`, `Class.sub` or a kind such as `message`, with an optional first argument after a colon) and runs its actions in order; `idle` runs when no call has come for that many milliseconds; `start` runs once at the start:

```json
{"rules": [
   {"on": "Game.110", "do": "wait 1500; click 170 318", "times": 1},
   {"on": "Game.22", "do": "wait 2000; shot notebook; click 1215 668"},
   {"on": "Select.2", "nth": 3, "do": "wait 500; click 640 380"},
   {"on": "Script.0:END.MES", "do": "stop"}
 ],
 "idle": {"after": 2000, "do": "click 640 600"}}
```

| Action | Meaning |
| --- | --- |
| `click X Y`, `rclick X Y`, `move X Y`, `wheel N` | Mouse, in the window's client coordinates (the game's own pixels when the window is 1:1) |
| `key NAME`, `down NAME`, `up NAME` | Press, hold or let go of a key: `ctrl`, `shift`, `enter`, `esc`, `space`, arrows, `f1`..`f12`, letters, `0x..` |
| `wait MS` | Real milliseconds |
| `shot NAME` | Save the window as `NAME.bmp` in `--shots` |
| `speed F`, `stop`, `log TEXT` | Change the clock, end the run, write a note |
| `draw on`, `draw off` | Turn the drawing back on, or off |

A rule fires at every match, or only at its `nth` match (then once, unless `times` says more); `times` caps how often it fires. `down` and `up` at the head of a rule take effect before the matched call runs, so Ctrl can be let go just before a call that must not be skipped; everything else runs on a thread of its own, in order.

Under Wine most of the time goes into drawing in software, and a trace needs none of it. `--no-draw` skips the program's draw calls and its `Present` (Direct3D 9 and 11), and the calls come out the same: バタフライシーカー to its first notebook took 52 seconds, 景の海のアペイリア to `s0009.mes` 390 seconds instead of 1,118. Before a `shot` the drawing comes back for a second and a half, enough for the program to draw a whole frame. To look at an effect while it runs, put `draw on` well before it, or leave `--no-draw` out.

What to expect: with the drawing on, the frame rate stays low whatever the clock does. The faster clock shortens timed waits (on バタフライシーカー the logos took 205 calls instead of about 1,400), while text goes as fast as Ctrl skips it. A faster clock can also upset a program: 景の海のアペイリア crashed once while closing its DNA PC screen at `--speed 4` and got through at normal speed, which skipped text no slower. Held Ctrl and a click whenever the run stalls took バタフライシーカー from the start to the first notebook (1,006 messages, 10,230 calls) in about two and a half minutes, with no one watching. Movies are best turned off in the game's configuration (and with `--xml` on the runtime's side), since Wine's movie player can stall. With them off, though, some scripts ask for a picture the files do not have, and the program stops there: 同級生 at its opening movie ([engine-2022](builds/engine-2022.md)), ふゆから、くるる。 at the first run scene ([engine-2026](builds/engine-2026.md)).

The program only sees held Ctrl while its window has the focus, so a second game in the same Wine prefix slows the first to one line per idle click. To run two at once, give each its own `WINEPREFIX` and `DISPLAY`. With `--no-draw` two then run about as fast as one; with the drawing on they share the processor, and on four cores that is no faster than one after the other. A 1920x1080 game such as 同級生 fills the virtual screen, so its plan's coordinates hold only for the screen size it was written on (1600x1200 here).

A trace of the original is worth keeping: once a route is recorded with the command that made it, later changes to the runtime are checked against the file alone, with `snap` and `diff`, and Wine is needed again only for a new route.

### Checking every saved route

```sh
tools/trace/routes.py check  <traces> <game folders...>
tools/trace/routes.py record <traces>/bs/boot-to-notebook1.route.json <game folder> --out new.json
```

`check` runs every route it finds below the traces folder on the runtime, several at a time, and compares each with the original's trace. No Wine is needed, and the four routes below take about two seconds together. A game folder may also be a folder that holds several; each route picks its game by the program's name and SHA-256, and is skipped when the game is not there. It prints one line per route:

```text
ok   apeiria/boot-to-s0009: 56225 calls, 2 known differences, 0 new, 0 gone, 1 s
FAIL doukyuusei/boot-to-room: 1228 calls, 0 known differences, 1 new, 0 gone, 2 s
    + Music.1(0, "room1.wav")
```

The exit code is 0 when every route that ran shows only its known differences, 1 when one shows a new one, 2 when none could run. After looking at the new differences and finding them right, `--accept` writes them to `<name>.known.txt`. `--only bs/` picks routes by name.

A route is a `<name>.route.json` beside its trace:

```json
{
 "trace": "boot-to-notebook1.json",
 "program": {"name": "ButterflySeeker.exe", "sha256": "4eb6b44c..."},
 "snap": ["--lines", "1010", "--xml", "/Config/Movie/Play=0"],
 "diff": ["--ignore", "tick,script,pc,result", "--skip", "message,smessage,options,choose,BackLog.3", "--leftovers"],
 "agent": ["--spec", "spec.json", "--plan", "plan.json", "--ctrl", "--no-draw", "--seconds", "300"],
 "start": {
  "replace": ["appdata/SilkysPlus/ButterflySeeker/Save"],
  "files": {
   "appdata/SilkysPlus/ButterflySeeker/ButterflySeeker_inst.xml": {"text": "inst.xml", "encoding": "cp932"},
   "appdata/SilkysPlus/ButterflySeeker/Save/FLAG000": "FLAG000.blank",
   "appdata/SilkysPlus/ButterflySeeker/Save/onemes.dat": {"size": 7500, "fill": 255}
  }
 }
}
```

`record` runs the original on the route again. A run changes the game's saves, and the read marks decide what Ctrl skips, so it first puts the files of `start` in place: `game/` is the game folder, `appdata/` the prefix's `%APPDATA%`; a file is a copy of one beside the route, a text with `{game}` in it replaced by the game folder's Windows path, or `size` bytes of `fill`. The folders in `replace` are emptied first; saves that were not put there by `record` are moved aside, not deleted. Options after `--` go to the agent. It never writes over the saved trace: compare the new one with `diff` and copy it yourself.

`check` sees what `diff` sees. For a route that plays at random, `snap` takes `--replay` and the trace beside the route (`["--lines", "99999", "--replay", "roam-3.json"]`), see below. The original's calls carry no message text, and with `--leftovers` a call that lost its first arguments still matches, so a clean result says the same calls came in the same order, not that the screen is right.

#### Steering a run by hand

A run can stop at a screen the plan has no rule for. Instead of starting over, add a line of actions to the live file's name plus `.do`. New lines go before whatever the plan still has to do, so they also get a run out of a screen where a rule keeps giving the wrong answer:

```sh
echo "shot where; click 640 201" >> original.json.live.do
```

Put what worked into the plan afterwards, so the run can be repeated.

#### Playing at random, and replaying

A plan written step by step gets through a fixed story. Free roaming, maps and menus have too many ways for that, so there the plan can play at random:

```json
{"seed": 3,
 "rules": [
   {"on": "Game.16:0", "do": "wait 500", "pick": [
      {"weight": 4, "do": "click 1530 978"},
      {"weight": 5, "do": "click 1390 978; wait 500; click 60..1540 200..1000"}]},
   {"on": "Game.20:30", "do": "wait 800", "picks": "8..14", "pick": [
      "down left; wait 300..2500; up left", "down up; wait 300..2500; up up"]}
 ]}
```

A number can be a range (`60..1540`), and a rule can run lists out of `pick` after its `do`: one of them, or as many as `picks` says, each as likely as its `weight` (1 by default). The same seed gives the same clicks at the same calls, `--seed` puts in another one, and the trace's notes name it. Start each run from the same saves, or the game itself may go another way.

`silky-run snap --replay original.json` then takes the runtime the way the original's player went. Where a selection, a room, a map or a menu waits for the player, the answer is the result the original's call gave; everything else the runtime works out by itself, and `diff` compares it:

```sh
tools/trace/original.sh --exe <game folder>/doukyuusei.exe --spec doukyuusei.json --plan play.json --seed 3 \
    --ctrl --no-draw --out original.json --game Doukyuusei
silky-run snap <game folder> --lines 99999 --replay original.json --trace run.json
silky-run diff original.json run.json --ignore tick,script,pc \
    --skip message,smessage,options,choose,BackLog.3 --leftovers --max 5
```

The title menu is answered the same way when the trace has its result, so one trace can hold several playthroughs. The replay stops where the trace has no answer (usually its end), where the two ask different things, or where no option gives the original's result. The answers taken from the trace agree by themselves, so a replay does not check which button gives which answer; compare pictures for that. It does not walk the hero either: on the walking map only the places he reached are taken over, so a scripted walk that starts from where he stands can take a different number of steps. It needs a trace with results, so the spec needs a `result` breakpoint.

A replay skips the player's side: which button gives which answer, what lights up under the pointer, how a panel slides in. For that `silky-run play` plays the plan itself, clicks and all, and saves the same screenshots:

```sh
tools/trace/original.sh --exe <game folder>/doukyuusei.exe --spec doukyuusei.json --plan room.json --ctrl --shots original
silky-run play <game folder> --plan room.json --ctrl --font ipag.ttf --shots ours --trace ours.json
```

`tools/trace/shots.py original ours --sheet differences.png` (Pillow and NumPy) lists how far each pair is apart and puts the pairs that differ side by side. Small differences are normal: Wine and the runtime scale pictures and draw letters a little differently.

There is no window and no waiting: the plan's waits pass as game time at the plan's speed, so a run of minutes under Wine takes seconds. `--client 1600x1200` says how large the window was that the plan's places are in, where that is not the game's own screen. `--xml` presets a value of the configuration as for `snap`, and `--saves` gives it the saves to start from; Continue and Load are gray without any, in the original too. A plan at random plays as well, but the two only stay together while both take a click at the same moment; use `--replay` for long random runs and `play` for one screen at a time.

### The debugger probe

`tools/trace/probe.py` runs the game's program under the Win32 debug API (on Windows, or under Wine with a 32-bit Windows Python), stops at the addresses a spec names, reads the call from registers and memory, and writes the same file with `producer.kind` `original`. The only write into the program is the breakpoint byte, put back after each hit.

```sh
wine python.exe tools/trace/probe.py --exe fuyukuru.exe --cwd <game folder> \
    --spec fuyukuru-2026.json --out original.json --seconds 120 --game Fuyukuru
silky-run diff original.json run.json --ignore tick,script,pc,result \
    --skip message,smessage,options,choose
```

### The spec

Both tools see only `native` calls (and the places a spec marks), so messages and options are left out of the comparison.

One breakpoint is enough for every engine call: the place in the engine's `native` handler right after it pops the class number, where the statement's values are still on the script's value stack. The spec gives that address (as linked, `image_base` 0x400000 by default), where the class number is, the names of the class numbers, and the layout of the value stack:

| Field | Meaning |
| --- | --- |
| `sha256` (top level) | SHA-256 of the program the spec is for, or a list of them. The agent does not start another build, whose addresses would be wrong |
| `breakpoints[].at` | Address to stop at |
| `breakpoints[].call` | The call's name, or `{"read": expr, "names": {"1": "Select", ...}}` to name it by a value read there |
| `breakpoints[].stack` | `true`: the arguments are the values on the stack, the last one being the sub-command |
| `stack.vector` | The stack object, a vector whose first two words are its begin and end |
| `stack.size`, `kind`, `int`, `str` | Size of one value, and offsets of its kind, its number and its string (an MSVC `std::string`) |
| `stack.kinds` | Which kind values are numbers and which strings: `{"0": "int", "1": "str"}` |
| `breakpoints[].only` | `{"read": expr, "is": [...]}`: keep only the hits where the value read is one of these, such as the return address of the script's own loop, since the engine runs some calls itself |
| `breakpoints[].sub`, `args`, `by_sub`, `script`, `pc` | Instead of `stack`: expressions for each value, with an argument `type` of `int`, `str`, `wstr` (UTF-16) or `string` (the address of an MSVC `std::string`) |
| `breakpoints[].hold`, `carry`, `join`, `drop` | `hold` on a breakpoint with `args`: keep the values under that name and record no call. With `join` (a separator), a hit while they are still kept appends to them, each string joined to the new one by it. `carry` on a `stack` breakpoint, `{"hold": name, "calls": ["BackLog.3", ...]}`: give the kept values as arguments to the next such call. For text the engine takes without putting it on the value stack. `drop` on any breakpoint (`"drop": name`) throws the values kept under that name away when it is hit. |
| `breakpoints[].result` | `true`: this place is right after a call, and the value on top of the stack is the call's result (agent only) |
| `breakpoints[].vector` | The stack object at this place, where it is not at `stack.vector` |
| `encoding` (top level, or in `stack` and in an argument) | How strings in the program's memory are decoded: `cp932` by default, `utf-8` for a build that converts the script's text when it pushes it |

An expression is registers, numbers, `+` and `-`, and `[...]` for the 32-bit value at an address. A breakpoint with a plain `call` name and no arguments marks a place, such as the start and end of a routine to time. `--arm-after` lets the start-up run at full speed before the breakpoints go in; `--tick` names a frame counter to read at each call, and `--clock` writes the milliseconds since the start instead. `--live FILE` also writes each call to a file as it happens, one per line, for a script that drives the game (clicking, or skipping with Ctrl until some call comes) to watch. Both stop before the call runs; the `result` comes from a second breakpoint after it. The addresses and layout for each build are in its page under [builds/](builds/README.md).

`diff` counts a block of up to 8 calls repeated right after itself once (`--no-squash` keeps them): the scripts wait for sounds and fades in loops that run as often as the wait takes, which differs between runs and under Wine. The scripts also pick some sounds at random, so a call's string can differ between two runs of the original too.

A handler that does not take all of a statement's values leaves the rest on the stack, under the next statements' values, until the script returns. The probe reads the whole stack, so the original's calls then carry those values in front.

`--leftovers` makes `diff` allow for this: an original call matches a runtime call of the same name when the original's arguments end with the runtime's (extra leading values on the original side only). A result on the original's side alone is such a value too. Repeated blocks are counted once in the same way, so a call that gains one more leftover each time counts once; the results compared are those of the last round.

How far the original and `silky-run snap` have been compared this way:

| Game | Route | Calls compared | What differs |
| --- | --- | --- | --- |
| ふゆから、くるる。 (2026 build) | Start, first choice (first option), to the first run scene; movies off | 24,926 | A random sound, three wait loops |
| 同級生 (2022 build) | Start to the hero's room at the first free roam | 1,229 | Nothing |
| 同級生 (2022 build), with results | Played at random from the first free roam: 142 answers in rooms, on the town map, at the clock and in selections | 3,676 | Nothing |
| ふゆから、くるる。 (2026 build), with results | The first 6,000 calls | 5,372 | A random sound, three wait loops |
| 景の海のアペイリア (2017 build), with results | The first 1,300 messages | 8,594 | A wait loop |
| 景の海のアペイリア (2017 build) | Start to the beginning of `s0009.mes`; movies off | 56,225 | Two wait loops |
| 言の葉舞い散る夏の風鈴 (2017 build) | The whole game: all three routes and the last story, back to the title; movies off | 276,859 | Three calls at start-up |
| 缶詰少女ノ終末世界 (2017 build) | The whole story in three recordings, to all four endings; movies off | 503,353 | A random sound, three calls at start-up, a form of `MesWnd.3` |

The wait loops wait for a sound; the runtime leaves them at once because headless runs play none. The table counts engine calls with their arguments and order, after leaving out messages, options and (except on 同級生) `BackLog.3`, whose text only the runtime's trace carries. It says nothing of pictures or timing. The specs' `only` field drops the calls the engine repeats by itself, so `Voice.5` and the name calls are compared too.

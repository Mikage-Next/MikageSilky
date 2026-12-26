# engine-2017

English | [简体中文](engine-2017.zh-CN.md)

The engine of eight programs, all linked with Visual Studio 2013. Read from the executable unless marked.

| Program | Version | Linked (UTC) | SHA-256 |
| --- | --- | --- | --- |
| `apeiria.exe` (景の海のアペイリア) | 1.0.3.0 | 2017-11-09 07:06:49 | `dba4857ac6adb02b453a73694737124725bd4c91a9a7ecd60816fa7266e6317e` |
| `casablanca.exe` (景の海のアペイリア ～カサブランカの騎士～) | 1.0.0.0 | 2017-12-10 14:52:07 | `4865b23597087c03a4dd7017ced9e5c48e8d4479c923705cd41bd91b4246d716` |
| `kimaten.exe` (きまぐれテンプテーション, with update 1.04) | 1.0.4.0 | 2019-12-16 04:48:49 | `36148a0286bd9d31ceaec4323f4be987319bd759e68b5961c59c992b07b54700` |
| `nanairo.exe` (なないろリンカネーション) | 1.0.0.2 | 2014-09-09 19:27:20 | not recorded yet |
| `ButterflySeeker.exe` (バタフライシーカー, update 1.0.1.0) | 1.0.1.0 | 2018-03-27 03:54:10 | `4eb6b44c84917f37e7e50bf1892ff71b5d91213d8a108bc1851e49929786790a` |
| `ButterflySeeker.exe` (purchaser bonus scenario patch) | 1.0.2.0 | 2018-04-23 10:30:16 | `455c7ae5f9e335d1e7b27ccba1f55c05f701fc7fe6cfb8919c8d0c048e080956` |
| `ChaosNightmare.exe` (バタフライシーカー ～カオスナイトメア～) | 1.0.0.0 | 2018-08-19 22:52:54 | `89f911d627195c7d9a395adfb786cac439c4861c7fa03cdb7f7cdc08a15a600a` |
| `kotonatsu.exe` (言の葉舞い散る夏の風鈴, package disc) | 1.0.0.0 | 2018-12-09 23:04:52 | `f573c3ad5ac4e9424b7cd993e40f67b7ad7346acaa5f7bd8b22cba352e749247` |
| `kotonatsu.exe` (update 1.0.1.0) | 1.0.1.0 | 2018-12-11 04:48:07 | `16ceb65bcb5e04f63d9d9f83a79234a25c4aab7c6f15b6394db7f2670c7a4cfc` |
| `kanoseka.exe` (缶詰少女ノ終末世界) | 1.0.0.0 | 2019-04-14 20:41:37 | `326974a0ae9d52dc1ff624d0ffeb36f6dccd7ee34932b1c306fb9007bd5b41ff` |

`casablanca.exe` is 1,559,040 bytes. Its engine code is the same as that of `apeiria.exe`, so the differences below hold for both. The trace probe addresses are given for `apeiria.exe`, `casablanca.exe`, `nanairo.exe`, `kimaten.exe` `ButterflySeeker.exe` 1.0.1.0, `ChaosNightmare.exe`, `kotonatsu.exe` 1.0.1.0 and `kanoseka.exe`.

`kimaten.exe` is 2,039,808 bytes. Its engine calls match the table below at the points checked (`Sprite.1` on layer 5, `BackLog`, `Movie.3`, `HEffect`); its `Game` commands are described in [kimaten1.md](../games/kimaten1.md).

The size of `nanairo.exe` is not recorded yet. Its engine calls that return a value match the table below; its `Game` commands are described in [nanairo.md](../games/nanairo.md).

`ButterflySeeker.exe` is 2,535,424 bytes in 1.0.1.0 and 2,954,240 in 1.0.2.0 (the latter not read). Its engine calls match the table below call by call: `Sprite.1` on layer 5 as the button-sheet store, `BackLog.3`, `BackLog.4` to `BackLog.7`, `Movie.0` to `Movie.3` as in 2017, `OneMes.5`, `Save.3` and `HEffect` as `Effect`. Four differences, read from 1.0.1.0:

- `Save.2`, `Save.4`, `Save.5` and `Save.6` keep records of the script's string variables (`H`) by table and key, not one number (`Save.4(table, key, count, from)` stores `count` values of `H`, `Save.2(table, key, to)` copies them back and returns whether there was a record, `Save.5(table, key)` and `Save.6(key)` delete). `BackLog.0` to `BackLog.2`, `MesWnd.1`, `Font.0`, `Font.1`, `OneMes.0`, `OneMes.2` and `Ui.2` to `Ui.4` do nothing.
- `Save.8` returns nothing here (no script of the game uses it).
- `Sprite.12` (layer) returns a value here (its scripts do not use it).
- `START.MES` creates layer 5 with `Sprite.0(4048, 2048, 5)`, so the store is 2048 wide and 4048 tall, not square.

Its `Game` commands are described in [butterflyseeker.md](../games/butterflyseeker.md).

`ChaosNightmare.exe`, its fan disc, is 3,503,104 bytes and has the same engine calls with the same four differences. What its `Game` commands add is in [chaosnightmare.md](../games/chaosnightmare.md).

`kotonatsu.exe` (言の葉舞い散る夏の風鈴) is built from nearly the same code as `apeiria.exe`. It is 1,913,344 bytes on the disc and 1,912,320 in 1.0.1.0. Over the whole game its engine calls agree with those of silky-rs under this profile; its `Game` commands are described in [kotonatsu.md](../games/kotonatsu.md).

`kanoseka.exe` (缶詰少女ノ終末世界) is 1,885,184 bytes, and about 83 % of its functions match those of `kotonatsu.exe`. Over the whole story its engine calls agree with those of silky-rs under this profile, but for the few listed in [kanoseka.md](../games/kanoseka.md#compared-with-the-original); its `Game` commands are described there too.

## Differences from engine-2026

| Call | This build | engine-2026 |
| --- | --- | --- |
| `Sprite.1` on layer 5 | Creates the layer hidden, 2048 pixels square: a store for button sheets (`title_p.akb`) that the game's screens draw in cells | Shows the picture |
| `BackLog.3` without arguments | Ends the voice mark of the entry | Not called so |
| `Movie.2` | Closes the movie, returns nothing (the scripts call it after each scene change) | Plays the movie, returns whether it played |
| `Movie.3` | Returns a value | Returns nothing |
| `Movie.1` | (_, file): a moving background, when movies are on. The `.mov` file names the stream and says whether it repeats | Not called |
| `BackLog.4` to `BackLog.7` | Return a value | Return nothing |
| `OneMes.5` | Returns a value | Returns nothing |
| `Save.3`, `Save.8` | Return a value | Return nothing |
| `HEffect` (class 17) | Plays sounds on a second set of effect channels, with the same sub commands as `Effect` (scripts) | Not done |

## Trace probe

Addresses in `apeiria.exe` as linked (image base 0x400000), for `tools/trace/probe.py` ([trace.md](../trace.md)). Checked under Wine in the first chapters.

| What | Where |
| --- | --- |
| Script opcode switch (opcode 0x18 goes to the `native` handler, 0x19 to `message`) | 0x4b2a95 (byte table 0x4b2e34, jump table 0x4b2d74) |
| `native` handler; pops the class, then a switch on class − 1 | 0x49e0a0 |
| Breakpoint: class popped, statement still on the stack | 0x49e103 (`eax` = class, `esi` = the script object, its value stack a vector at its start) |
| Return address of the script's own loop, read at `[[ebp]+4]` at the breakpoint. After a line the engine runs its `Voice.5` and `Game.11` again from elsewhere (return address 0x4b78dd), which the script did not ask for | 0x4b741a |
| Right after the `native` handler returns, for results: the return address of the same loop is at `[ebp+4]` here | 0x4b2bfb (`edi` = the value stack) |
| Value pop: copies the top value, 0x20 bytes; kind at +0 (0 number, 1 string), number at +4, `std::string` at +8 | 0x4b2e90 |
| `message` handler (a breakpoint here marks each message) | 0x4b2c00 |

The spec for this build:

```json
{
  "name": "apeiria 1.0.3.0 (2017)",
  "sha256": "dba4857ac6adb02b453a73694737124725bd4c91a9a7ecd60816fa7266e6317e",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x49e103", "stack": true, "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}},
     "only": {"read": "[[ebp]+4]", "is": ["0x4b741a"]}},
    {"at": "0x4b2bfb", "result": true, "vector": "edi",
     "only": {"read": "[ebp+4]", "is": ["0x4b741a"]}},
    {"at": "0x4b2c00", "call": "message"}
  ]
}
```

Breakpoints at the start and end of a routine time it: with `--clock`, the hologram's show (0x467eb0, ending at 0x4681ab) was timed this way ([apeiria.md](../games/apeiria.md)).

### casablanca.exe

Addresses in `casablanca.exe` as linked (image base 0x400000). The functions are those above, at other addresses; the stack layout is the same.

| What | Where |
| --- | --- |
| Script opcode switch | 0x4b4445 (byte table 0x4b47e4, jump table 0x4b4724) |
| `native` handler | 0x49f9c0 |
| Breakpoint at the `native` handler: class popped, statement still on the stack | 0x49fa23 (`eax` = class) |
| Value pop | 0x4b4840 |
| `message` handler (a breakpoint here marks each message) | 0x4b45b0 |
| Class 16 `Effect`, 17 `HEffect`, 18 `Voice`: build (cases of the class switch), shared sub command switch | 0x49fca3, 0x49fcdc, 0x49fd15; 0x4adc70 (jump table 0x4add34) |
| `Effect` and `HEffect`: method tables, channel list builders; volume readers (`HEffect`: `/Config/HEffect/Volume`, default 90, times `/Config/Master/Volume`, as -5000..0 in 1/100 dB; stubs 0x4ae990, 0x4aec50; Music 0x494fb0 and Voice 0x495190 use the same formula; the runtime applies it as a gain of 10^(att/2000) for `casablanca.exe` and `apeiria.exe`) | 0x52ea14, 0x52b758; 0x4ae700, 0x4ae9c0; 0x495050, 0x4950f0 |

The spec for this build:

```json
{
  "name": "casablanca 1.0.0.0 (2017)",
  "sha256": "4865b23597087c03a4dd7017ced9e5c48e8d4479c923705cd41bd91b4246d716",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x49fa23", "stack": true, "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x4b45b0", "call": "message"}
  ]
}
```

### nanairo.exe

Addresses in `nanairo.exe` as linked (image base 0x400000, version 1.0.0.2). The functions are those above, at other addresses; the stack layout is the same (a value is 0x20 bytes, kind at +0, number at +4, `std::string` at +8, the value stack a vector at the start of the script object). Not yet run under Wine.

| What | Where |
| --- | --- |
| Script opcode switch (opcode 0x18 goes to the `native` handler, 0x19 to `message`) | 0x492815 (byte table 0x492ba4, jump table 0x492ae4; the range check and byte lookup start at 0x492805) |
| `native` handler; pops the class, then a switch on class − 1 (jump table 0x47eab4, no byte table) | 0x47e3d0 |
| Breakpoint: class popped, statement still on the stack | 0x47e43c (`eax` = class, `esi` = the script object, its value stack a vector at its start) |
| Value pop: copies the top value into the caller's buffer and returns it; 0x20 bytes, kind at +0, number at +4, `std::string` at +8 | 0x492c00 |
| `message` handler (a breakpoint here marks each message) | 0x480410 |

Here the class is read just before the breakpoint (`dec eax` at 0x47e43c is the first instruction of the switch), and the pop routine takes the script object in `ecx` and an output buffer on the stack. The spec for this build:

```json
{
  "name": "nanairo 1.0.0.2",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x47e43c", "stack": true, "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x480410", "call": "message"}
  ]
}
```

### kimaten.exe

Addresses in `kimaten.exe` 1.0.4.0 as linked (image base 0x400000). The functions are those above, at other addresses; the stack layout is the same. Checked in the disassembly.

| What | Where |
| --- | --- |
| Script opcode switch (opcode 0x18 goes to the `native` handler, 0x19 to `message`, 0x1a to `smessage`) | 0x4bd145 (byte table 0x4bd4d4, jump table 0x4bd414), in the routine at 0x4bcfe0 |
| `native` handler; pops the class, then a switch on class − 1 (jump table 0x4a8c8c) | 0x4a8610 |
| Breakpoint at the `native` handler: class popped, statement still on the stack | 0x4a8673 (`eax` = class, `esi` = the script object, its value stack a vector at its start) |
| Value pop (the vector is `ecx`, begin and end at +0 and +4): copies the top value, 0x20 bytes; kind at +0 (0 number, 1 string), number at +4, `std::string` at +8 (text inline while the capacity at +0x1c is 15 or less, length at +0x18) | 0x4bd530 |
| `message` handler (a breakpoint here marks each message) | 0x4aa7b0 |

The spec for this build:

```json
{
  "name": "kimaten 1.0.4.0 (2017)",
  "sha256": "36148a0286bd9d31ceaec4323f4be987319bd759e68b5961c59c992b07b54700",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x4a8673", "stack": true, "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x4aa7b0", "call": "message"}
  ]
}
```

### ButterflySeeker.exe

Addresses in `ButterflySeeker.exe` 1.0.1.0 as linked (image base 0x400000). The functions are those above, at other addresses. The value stack is a vector in the exec object (begin at +0, end at +4); a value is 0x20 bytes, kind at +0, number at +4, `std::string` at +8. Not run under Wine yet.

| What | Where |
| --- | --- |
| Script opcode switch | 0x4afa25 (byte table 0x4afdc4, jump table 0x4afd04) |
| `native` handler | 0x49b010 |
| Breakpoint: class popped, statement still on the stack | 0x49b073 (`eax` = class, `esi` = the exec object) |
| `message` handler (a breakpoint here marks each message) | 0x49d1d0 |
| `Game` (class 29) dispatcher; the command is in `edi` at 0x48b29d | 0x48b270 |

The spec for this build:

```json
{
  "name": "butterflyseeker 1.0.1.0 (2018)",
  "sha256": "4eb6b44c84917f37e7e50bf1892ff71b5d91213d8a108bc1851e49929786790a",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x49b073", "stack": true, "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x49d1d0", "call": "message"}
  ]
}
```

### ChaosNightmare.exe

Addresses in `ChaosNightmare.exe` 1.0.0.0 as linked (image base 0x400000), checked under Wine over the whole story. The value stack is that of `ButterflySeeker.exe`.

| What | Where |
| --- | --- |
| Script opcode switch | 0x4b8035 (byte table 0x4b83d4) |
| `native` handler | 0x4a3620 |
| Breakpoint: class popped, statement still on the stack | 0x4a3683 (`eax` = class, `esi` = the exec object) |
| Return address of the script's own loop, read at `[[ebp]+4]` at the breakpoint; the engine's own repeats come from 0x4bcf1d | 0x4bca5a |
| Right after the `native` handler returns, for results | 0x4b819b (`edi` = the value stack) |
| `message` handler (a breakpoint here marks each message) | 0x4a57e0 |

The spec for this build:

```json
{
  "name": "chaosnightmare 1.0.0.0 (2018)",
  "sha256": "89f911d627195c7d9a395adfb786cac439c4861c7fa03cdb7f7cdc08a15a600a",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x4a3683", "stack": true, "only": {"read": "[[ebp]+4]", "is": ["0x4bca5a"]},
     "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x4b819b", "result": true, "vector": "edi", "only": {"read": "[ebp+4]", "is": ["0x4bca5a"]}},
    {"at": "0x4a57e0", "call": "message"}
  ]
}
```

### kotonatsu.exe

Addresses in `kotonatsu.exe` 1.0.1.0 as linked (image base 0x400000), checked under Wine over one whole route. The value stack is that of `ButterflySeeker.exe`.

| What | Where |
| --- | --- |
| Breakpoint in the `native` handler: class popped, statement still on the stack | 0x485973 (`eax` = class, `esi` = the exec object) |
| Return address of the script's own loop, read at `[[ebp]+4]` at the breakpoint | 0x49f2da |
| Right after the `native` handler returns, for results | 0x49aafb (`edi` = the value stack) |
| `message` handler (a breakpoint here marks each message) | 0x487ad0 |

The spec for this build:

```json
{
  "name": "kotonatsu 1.0.1.0 (2018)",
  "sha256": "16ceb65bcb5e04f63d9d9f83a79234a25c4aab7c6f15b6394db7f2670c7a4cfc",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x485973", "stack": true, "only": {"read": "[[ebp]+4]", "is": ["0x49f2da"]},
     "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x49aafb", "result": true, "vector": "edi", "only": {"read": "[ebp+4]", "is": ["0x49f2da"]}},
    {"at": "0x487ad0", "call": "message"}
  ]
}
```

### kanoseka.exe

Addresses in `kanoseka.exe` 1.0.0.0 as linked (image base 0x400000), checked under Wine over the whole story. The value stack is that of `ButterflySeeker.exe`.

| What | Where |
| --- | --- |
| Breakpoint in the `native` handler: class popped, statement still on the stack | 0x482e13 (`eax` = class, `esi` = the exec object) |
| Return address of the script's own loop, read at `[[ebp]+4]` at the breakpoint | 0x49c90a |
| Right after the `native` handler returns, for results | 0x4980fb (`edi` = the value stack) |
| `message` handler (a breakpoint here marks each message) | 0x484f50 |

The spec for this build:

```json
{
  "name": "kanoseka 1.0.0.0 (2019)",
  "sha256": "326974a0ae9d52dc1ff624d0ffeb36f6dccd7ee34932b1c306fb9007bd5b41ff",
  "stack": {"vector": "esi", "size": 32, "kind": 0, "int": 4, "str": 8, "kinds": {"0": "int", "1": "str"}},
  "breakpoints": [
    {"at": "0x482e13", "stack": true, "only": {"read": "[[ebp]+4]", "is": ["0x49c90a"]},
     "call": {"read": "eax", "names": {
      "1": "Select", "2": "MesWnd", "3": "Shake", "10": "Font", "11": "Value", "12": "Mouse",
      "13": "Anime", "14": "Flag", "15": "Music", "16": "Effect", "17": "HEffect", "18": "Voice",
      "19": "Sprite", "20": "Screen", "21": "Script", "22": "BackLog", "23": "Movie", "24": "OneMes",
      "25": "Xml", "26": "Ui", "27": "Save", "28": "Wait", "29": "Game"}}},
    {"at": "0x4980fb", "result": true, "vector": "edi", "only": {"read": "[ebp+4]", "is": ["0x49c90a"]}},
    {"at": "0x484f50", "call": "message"}
  ]
}
```

## Install file and saves

`apeiria.exe` reads `apeiria_inst.xml` from `AppData\Roaming\SilkysPlus\apeiria` and stops at once if `InstallPath` there is not set; its saves and settings go to the `Save` folder next to it. `casablanca.exe` reads `casablanca_inst.xml` from `AppData\Roaming\SilkysPlus\casablanca` in the same way, and its settings and saves are in the `Save` folder next to it too (settings file `Save\casablanca.xml`). `kotonatsu.exe` reads `kotonatsu_inst.xml` from `AppData\Roaming\SilkysPlus\kotonatsu`, with its settings and saves in the `Save` folder next to it, and `kanoseka.exe` does the same with `kanoseka_inst.xml` in `AppData\Roaming\SilkysPlus\kanoseka`. With every bit of `onemes.dat` there set, holding Ctrl skips the story to the place to trace.

## Games

- [景の海のアペイリア](../games/apeiria.md)
- [景の海のアペイリア ～カサブランカの騎士～](../games/casablanca.md)
- [言の葉舞い散る夏の風鈴](../games/kotonatsu.md)
- [缶詰少女ノ終末世界](../games/kanoseka.md)
- [きまぐれテンプテーション](../games/kimaten1.md)
- [なないろリンカネーション](../games/nanairo.md)
- [バタフライシーカー](../games/butterflyseeker.md)
- [バタフライシーカー ～カオスナイトメア～](../games/chaosnightmare.md)

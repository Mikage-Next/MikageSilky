# engine-2017

[English](engine-2017.md) | 简体中文

八个程序所用的引擎，都用 Visual Studio 2013 链接。除特别标注外，均从可执行文件读出。

| 程序 | 版本 | 链接时间（UTC） | SHA-256 |
| --- | --- | --- | --- |
| `apeiria.exe`（景の海のアペイリア） | 1.0.3.0 | 2017-11-09 07:06:49 | `dba4857ac6adb02b453a73694737124725bd4c91a9a7ecd60816fa7266e6317e` |
| `casablanca.exe`（景の海のアペイリア ～カサブランカの騎士～） | 1.0.0.0 | 2017-12-10 14:52:07 | `4865b23597087c03a4dd7017ced9e5c48e8d4479c923705cd41bd91b4246d716` |
| `kimaten.exe`（きまぐれテンプテーション，带更新 1.04） | 1.0.4.0 | 2019-12-16 04:48:49 | `36148a0286bd9d31ceaec4323f4be987319bd759e68b5961c59c992b07b54700` |
| `nanairo.exe`（なないろリンカネーション） | 1.0.0.2 | 2014-09-09 19:27:20 | 尚未记录 |
| `ButterflySeeker.exe`（バタフライシーカー，更新 1.0.1.0） | 1.0.1.0 | 2018-03-27 03:54:10 | `4eb6b44c84917f37e7e50bf1892ff71b5d91213d8a108bc1851e49929786790a` |
| `ButterflySeeker.exe`（购买者特典剧本补丁） | 1.0.2.0 | 2018-04-23 10:30:16 | `455c7ae5f9e335d1e7b27ccba1f55c05f701fc7fe6cfb8919c8d0c048e080956` |
| `ChaosNightmare.exe`（バタフライシーカー ～カオスナイトメア～） | 1.0.0.0 | 2018-08-19 22:52:54 | `89f911d627195c7d9a395adfb786cac439c4861c7fa03cdb7f7cdc08a15a600a` |
| `kotonatsu.exe`（言の葉舞い散る夏の風鈴，盒装版光盘） | 1.0.0.0 | 2018-12-09 23:04:52 | `f573c3ad5ac4e9424b7cd993e40f67b7ad7346acaa5f7bd8b22cba352e749247` |
| `kotonatsu.exe`（更新 1.0.1.0） | 1.0.1.0 | 2018-12-11 04:48:07 | `16ceb65bcb5e04f63d9d9f83a79234a25c4aab7c6f15b6394db7f2670c7a4cfc` |
| `kanoseka.exe`（缶詰少女ノ終末世界） | 1.0.0.0 | 2019-04-14 20:41:37 | `326974a0ae9d52dc1ff624d0ffeb36f6dccd7ee34932b1c306fb9007bd5b41ff` |

`casablanca.exe` 大小为 1,559,040 字节。它的引擎代码和 `apeiria.exe` 相同，所以下面的差异对两者都成立。trace 探针地址只给出 `apeiria.exe`、`casablanca.exe`、`nanairo.exe`、`kimaten.exe`、`ButterflySeeker.exe` 1.0.1.0、`ChaosNightmare.exe`、`kotonatsu.exe` 1.0.1.0 和 `kanoseka.exe` 的。

`kimaten.exe` 大小为 2,039,808 字节。在检查过的几处（图层 5 上的 `Sprite.1`、`BackLog`、`Movie.3`、`HEffect`），它的引擎调用与下表一致；它的 `Game` 命令见 [kimaten1.zh-CN.md](../games/kimaten1.zh-CN.md)。

`nanairo.exe` 的文件大小尚未记录。它有返回值的引擎调用与下表一致；它的 `Game` 命令见 [nanairo.zh-CN.md](../games/nanairo.zh-CN.md)。

`ButterflySeeker.exe` 在 1.0.1.0 中为 2,535,424 字节，1.0.2.0 中为 2,954,240 字节（后者未读取）。它的引擎调用与下表逐个调用一致：图层 5 上的 `Sprite.1` 作为按钮图集的存放处、`BackLog.3`、`BackLog.4` 到 `BackLog.7`、与 2017 相同的 `Movie.0` 到 `Movie.3`、`OneMes.5`、`Save.3`，以及与 `Effect` 相同的 `HEffect`。有四处不同，读自 1.0.1.0：

- `Save.2`、`Save.4`、`Save.5` 和 `Save.6` 按表和键保存脚本字符串变量（`H`）的记录，而不是一个数（`Save.4(表, 键, 个数, 起点)` 保存 `H` 的若干个值，`Save.2(表, 键, 目标)` 把它们复制回来并返回是否有记录，`Save.5(表, 键)` 和 `Save.6(键)` 负责删除）。`BackLog.0` 到 `BackLog.2`、`MesWnd.1`、`Font.0`、`Font.1`、`OneMes.0`、`OneMes.2` 和 `Ui.2` 到 `Ui.4` 无需处理。
- `Save.8` 在这里不返回值（游戏的脚本都不用它）。
- `Sprite.12`（图层）在这里返回值（脚本没有用到）。
- `START.MES` 用 `Sprite.0(4048, 2048, 5)` 创建图层 5，所以存放处宽 2048、高 4048，不是正方形。

它的 `Game` 命令见 [butterflyseeker.zh-CN.md](../games/butterflyseeker.zh-CN.md)。

它的 Fan Disc `ChaosNightmare.exe` 大小为 3,503,104 字节，引擎调用相同，也有同样的四处不同。它的 `Game` 命令新增的部分见 [chaosnightmare.zh-CN.md](../games/chaosnightmare.zh-CN.md)。

`kotonatsu.exe`（言の葉舞い散る夏の風鈴）的程序几乎和 `apeiria.exe` 出自同一份代码。盒装版大小为 1,913,344 字节，1.0.1.0 为 1,912,320 字节。在整个游戏中，它的引擎调用与 silky-rs 按本引擎配置给出的一致；它的 `Game` 命令见 [kotonatsu.zh-CN.md](../games/kotonatsu.zh-CN.md)。

`kanoseka.exe`（缶詰少女ノ終末世界）大小为 1,885,184 字节，约 83 % 的函数与 `kotonatsu.exe` 相同。在全部剧情中，它的引擎调用与 silky-rs 按本引擎配置给出的一致，只有 [kanoseka.zh-CN.md](../games/kanoseka.zh-CN.md#与原版的对照) 列出的几处不同；它的 `Game` 命令也见该页。

## 与 engine-2026 的不同

| 调用 | 本版本 | engine-2026 |
| --- | --- | --- |
| 图层 5 上的 `Sprite.1` | 隐藏创建 2048 像素见方的图层，存放按钮图集（`title_p.akb`），由游戏画面按格子绘制 | 显示图片 |
| 无参数的 `BackLog.3` | 结束该条目的语音标记 | 不这样调用 |
| `Movie.2` | 关闭影片，不返回值（脚本在每次换场后调用） | 播放影片，返回是否播放 |
| `Movie.3` | 返回值 | 不返回值 |
| `Movie.1` | (_, 文件)：开启影片时的动态背景。`.mov` 文件给出流的名字，并说明是否循环 | 不调用 |
| `BackLog.4` 到 `BackLog.7` | 返回值 | 不返回值 |
| `OneMes.5` | 返回值 | 不返回值 |
| `Save.3`、`Save.8` | 返回值 | 不返回值 |
| `HEffect`（类 17） | 在另一组音效通道上播放音效，子命令与 `Effect` 相同（来自脚本） | 未实现 |

## 调用记录探针

`apeiria.exe` 的链接地址（映像基址 0x400000），供 `tools/trace/probe.py` 使用（见 [trace.zh-CN.md](../trace.zh-CN.md)）。已在 Wine 下核对前几章。

| 内容 | 地址 |
| --- | --- |
| 脚本操作码分派（操作码 0x18 进入 `native` 处理函数，0x19 进入 `message`） | 0x4b2a95（字节表 0x4b2e34，跳转表 0x4b2d74） |
| `native` 处理函数；弹出类号，再按 类号 − 1 分派 | 0x49e0a0 |
| 断点：类号已弹出，语句的值仍在栈上 | 0x49e103（`eax` = 类号，`esi` = 脚本对象，开头就是它的值栈 vector） |
| 弹出值：复制栈顶的值，每个 0x20 字节；+0 为种类（0 数字，1 字符串），+4 为数字，+8 为 `std::string` | 0x4b2e90 |
| 脚本自身循环的返回地址，在断点处从 `[[ebp]+4]` 读取。一行显示之后，引擎会从别处（返回地址 0x4b78dd）把它的 `Voice.5` 和 `Game.11` 再执行一次，这并不是脚本发出的调用 | 0x4b741a |
| `native` 处理函数刚返回之处，用来读返回值；这里同一循环的返回地址在 `[ebp+4]` | 0x4b2bfb（`edi` = 值栈） |
| `message` 处理函数（在这里下断点可标出每条消息） | 0x4b2c00 |

这个版本的 spec 见英文页面。

在一个函数的开头和结尾各下一个断点就能给它计时：用 `--clock` 这样测出了全息面板显示（0x467eb0，结束于 0x4681ab）所用的时间（见 [apeiria.zh-CN.md](../games/apeiria.zh-CN.md)）。

### casablanca.exe

`casablanca.exe` 的链接地址（映像基址 0x400000）。函数和上面的相同，只是地址不同；栈的布局也相同。

| 内容 | 位置 |
| --- | --- |
| 脚本操作码分派 | 0x4b4445（字节表 0x4b47e4，跳转表 0x4b4724） |
| `native` 处理函数 | 0x49f9c0 |
| `native` 处理函数处的断点：类号已弹出，语句的值仍在栈上 | 0x49fa23（`eax` = 类号） |
| 弹出值 | 0x4b4840 |
| `message` 处理函数（在这里下断点可标出每条消息） | 0x4b45b0 |
| 类 16 `Effect`、17 `HEffect`、18 `Voice`：构造（类分支的 case）、共用的子命令分支 | 0x49fca3, 0x49fcdc, 0x49fd15；0x4adc70（跳转表 0x4add34） |
| `Effect` 和 `HEffect`：方法表、通道列表生成函数；音量读取函数（`HEffect`：`/Config/HEffect/Volume`，默认 90，乘 `/Config/Master/Volume`，换算为 -5000..0（1/100 dB）；小函数 0x4ae990、0x4aec50；音乐 0x494fb0 和语音 0x495190 用同一公式；运行时对 `casablanca.exe` 和 `apeiria.exe` 按增益 10^(att/2000) 处理） | 0x52ea14, 0x52b758；0x4ae700, 0x4ae9c0；0x495050, 0x4950f0 |

这个版本的 spec 同样见英文页面。

### nanairo.exe

`nanairo.exe` 的链接地址（映像基址 0x400000，版本 1.0.0.2）。函数和上面的相同，只是地址不同；栈的布局也相同（每个值 0x20 字节，+0 为种类，+4 为数字，+8 为 `std::string`，值栈是脚本对象开头的 vector）。尚未在 Wine 下运行过。

| 内容 | 位置 |
| --- | --- |
| 脚本操作码分派（操作码 0x18 进入 `native` 处理函数，0x19 进入 `message`） | 0x492815（字节表 0x492ba4，跳转表 0x492ae4；范围检查和查字节表从 0x492805 开始） |
| `native` 处理函数；弹出类号，再按 类号 − 1 分派（跳转表 0x47eab4，没有字节表） | 0x47e3d0 |
| 断点：类号已弹出，语句的值仍在栈上 | 0x47e43c（`eax` = 类号，`esi` = 脚本对象，开头就是它的值栈 vector） |
| 弹出值：把栈顶的值复制到调用者给的缓冲区并返回它；每个 0x20 字节，+0 为种类，+4 为数字，+8 为 `std::string` | 0x492c00 |
| `message` 处理函数（在这里下断点可标出每条消息） | 0x480410 |

这里类号在断点前一刻读出（0x47e43c 处的 `dec eax` 是分派的第一条指令），弹出函数用 `ecx` 传脚本对象，输出缓冲区放在栈上。这个版本的 spec：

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

`kimaten.exe` 1.0.4.0 的链接地址（映像基址 0x400000）。函数和上面的相同，只是地址不同；栈的布局也相同。已对照反汇编核对。

| 内容 | 位置 |
| --- | --- |
| 脚本操作码分派（操作码 0x18 进入 `native` 处理函数，0x19 进入 `message`，0x1a 进入 `smessage`） | 0x4bd145（字节表 0x4bd4d4，跳转表 0x4bd414），在 0x4bcfe0 这个函数里 |
| `native` 处理函数；弹出类号，再按 类号 − 1 分派（跳转表 0x4a8c8c） | 0x4a8610 |
| `native` 处理函数处的断点：类号已弹出，语句的值仍在栈上 | 0x4a8673（`eax` = 类号，`esi` = 脚本对象，开头就是它的值栈 vector） |
| 弹出值（vector 在 `ecx`，+0 和 +4 为起止指针）：复制栈顶的值，每个 0x20 字节；+0 为种类（0 数字，1 字符串），+4 为数字，+8 为 `std::string`（容量 +0x1c 不超过 15 时文本内联，长度在 +0x18） | 0x4bd530 |
| `message` 处理函数（在这里下断点可标出每条消息） | 0x4aa7b0 |

这个版本的 spec：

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

`ButterflySeeker.exe` 1.0.1.0 链接后的地址（映像基址 0x400000）。函数与上面相同，只是地址不同。值栈是执行对象中的一个 vector（begin 在 +0，end 在 +4）；一个值 0x20 字节，类型在 +0，数字在 +4，`std::string` 在 +8。尚未在 Wine 下运行。

| 内容 | 位置 |
| --- | --- |
| 脚本操作码 switch | 0x4afa25（字节表 0x4afdc4，跳转表 0x4afd04） |
| `native` 处理函数 | 0x49b010 |
| 断点：类已弹出，语句还在栈上 | 0x49b073（`eax` = 类，`esi` = 执行对象） |
| `message` 处理函数（在这里下断点可标出每条消息） | 0x49d1d0 |
| `Game`（类 29）分发函数；命令在 0x48b29d 处的 `edi` 中 | 0x48b270 |

这个版本的 spec：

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

`ChaosNightmare.exe` 1.0.0.0 链接后的地址（映像基址 0x400000），已在 Wine 下用全部剧情检查。值栈与 `ButterflySeeker.exe` 相同。

| 内容 | 位置 |
| --- | --- |
| 脚本操作码 switch | 0x4b8035（字节表 0x4b83d4） |
| `native` 处理函数 | 0x4a3620 |
| 断点：类号已弹出，语句仍在栈上 | 0x4a3683（`eax` = 类号，`esi` = 执行对象） |
| 脚本自身循环的返回地址，在断点处从 `[[ebp]+4]` 读取；引擎自己的重复调用来自 0x4bcf1d | 0x4bca5a |
| `native` 处理函数刚返回之后，用来读结果 | 0x4b819b（`edi` = 值栈） |
| `message` 处理函数（在此下断点可标记每条消息） | 0x4a57e0 |

这个版本的 spec：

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

按链接地址（映像基址 0x400000）给出的 `kotonatsu.exe` 1.0.1.0 中的地址，在 Wine 下用一条完整路线核对过。值栈与 `ButterflySeeker.exe` 相同。

| 内容 | 位置 |
| --- | --- |
| `native` 处理函数中的断点：类别已弹出，语句仍在栈上 | 0x485973（`eax` = 类别，`esi` = 执行对象） |
| 脚本自身循环的返回地址，在断点处从 `[[ebp]+4]` 读取 | 0x49f2da |
| `native` 处理函数刚返回处，用于读取返回值 | 0x49aafb（`edi` = 值栈） |
| `message` 处理函数（在这里下断点可标记每条消息） | 0x487ad0 |

本版本的 spec：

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

按链接地址（映像基址 0x400000）给出的 `kanoseka.exe` 1.0.0.0 中的地址，在 Wine 下用全部剧情核对过。值栈与 `ButterflySeeker.exe` 相同。

| 内容 | 位置 |
| --- | --- |
| `native` 处理函数中的断点：类别已弹出，语句仍在栈上 | 0x482e13（`eax` = 类别，`esi` = 执行对象） |
| 脚本自身循环的返回地址，在断点处从 `[[ebp]+4]` 读取 | 0x49c90a |
| `native` 处理函数刚返回处，用于读取返回值 | 0x4980fb（`edi` = 值栈） |
| `message` 处理函数（在这里下断点可标记每条消息） | 0x484f50 |

本版本的 spec：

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

## 安装文件和存档

`apeiria.exe` 从 `AppData\Roaming\SilkysPlus\apeiria` 读取 `apeiria_inst.xml`，其中 `InstallPath` 没有设置时立即停止；存档和设置在它旁边的 `Save` 文件夹中。`casablanca.exe` 同样从 `AppData\Roaming\SilkysPlus\casablanca` 读取 `casablanca_inst.xml`，它的设置和存档也在旁边的 `Save` 文件夹中（设置文件 `Save\casablanca.xml`）。`kotonatsu.exe` 从 `AppData\Roaming\SilkysPlus\kotonatsu` 读取 `kotonatsu_inst.xml`，存档和设置在旁边的 `Save` 文件夹中；`kanoseka.exe` 同样使用 `AppData\Roaming\SilkysPlus\kanoseka` 中的 `kanoseka_inst.xml`。把那里 `onemes.dat` 的每一位都设为 1 后，按住 Ctrl 就能把剧情快进到要记录的地方。

## 游戏

- [景の海のアペイリア](../games/apeiria.zh-CN.md)
- [景の海のアペイリア ～カサブランカの騎士～](../games/casablanca.zh-CN.md)
- [言の葉舞い散る夏の風鈴](../games/kotonatsu.zh-CN.md)
- [缶詰少女ノ終末世界](../games/kanoseka.zh-CN.md)
- [きまぐれテンプテーション](../games/kimaten1.zh-CN.md)
- [なないろリンカネーション](../games/nanairo.zh-CN.md)
- [バタフライシーカー](../games/butterflyseeker.zh-CN.md)
- [バタフライシーカー ～カオスナイトメア～](../games/chaosnightmare.zh-CN.md)

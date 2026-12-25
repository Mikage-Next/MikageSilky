# 调用记录（对拍）

[English](trace.md) | 简体中文

调用记录（trace）是一次运行按顺序发出的引擎调用：每次 `native` 的类、子命令和参数，每条对话和选项消息，以及每组选项和所选的选项。对同一剧情位置的两份记录可以逐条比较，从而看出本运行时与原版程序（或本运行时的两个版本）从哪里开始不同，而不必比对截图。

## 生成记录

```sh
silky-run trace <游戏目录> --result 29.110=1 --out stub.json    # 引擎调用由桩函数应答
silky-run snap  <游戏目录> --path 0,1 --lines 300 --trace run.json
silky-player    <游戏目录> --trace play.json                    # 关闭窗口时写出
```

`snap` 和 `silky-player` 运行真正的运行时，因此记录中是运行时自己给出的应答。播放器的调用以会话时钟（毫秒）作为 `tick`；`trace` 和 `snap` 没有时钟，不写这一项。运行因错误中止时也会写出记录，直到出错的那次调用为止。要把 `snap` 的画面和原版截图对比时，`--settle 3000` 让场景上的图片在保存每一行之前继续播放三秒，就像玩家在那里等了一会儿。

## 比较

```sh
silky-run diff expected.json actual.json
silky-run diff original.json run.json --ignore tick,pc,result --skip MesWnd,Wait --from message:120 --max 5
```

第一个文件视为正确的一方。两份记录经过同样的筛选：`--only` 和 `--skip` 接受类（`Sprite`）、调用（`Game.24`）或种类（`message`）；`--from` 让每份记录从第一个匹配的调用开始，可带第一个参数（`message:120`、`Script.0:FK002.MES`）；`--ignore` 把字段排除在比较之外；`--show` 设置每处分歧列出各方多少个调用。调用按顺序对应。遇到不同之处时，会把双方之后的调用（`--window`，默认 200）对齐，找出重新一致的位置，因此缺少的调用和改变的调用会作为不同的分歧分别列出：

```text
compared 5 expected and 4 actual calls; the first 1 agree
divergence 1 at compared call 1 / 1:
    #0 Sprite.1(3, "BG01")
  - #1 MesWnd.3(12, 0)
  then they agree again (1 expected, 0 actual calls differ)
```

`-` 行只在期望的记录中，`+` 行只在实际的记录中；`#n` 是该调用在各自记录中的位置。两份记录不同时 `diff` 以 1 退出，因此脚本可以用一份正常运行时留下的记录来检查一条路线。两次运行的 tick 很少能对上（在 Wine 下原版大约慢 2.5 倍），所以和原版比较时排除 `tick`，探针不读 `pc` 时也排除 `pc`，`result` 也排除，除非 spec 会读返回值（见下文）。

## 文件

一个 JSON 文档，每行一个调用：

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

| 字段 | 含义 |
| --- | --- |
| `producer.kind` | `runtime`（本项目）或 `original`（游戏自己的程序） |
| `game` | 运行时对该游戏的称呼 |
| `notes` | 这次运行是怎样生成的；不参与比较。游戏目录写作 `<game>` |
| `call` | 引擎函数为 `类.子命令`（类 29 为 `Game.n`，没有名字的类写编号）；`message` 和 `smessage` 带消息编号；`options` 带各选项的值；`choose` 带所选的序号 |
| `args` | 语句中的值，先压入的在前，不含子命令；数字或字符串 |
| `result` | 调用留在栈上给脚本的值（如果有） |
| `tick`、`script`、`pc` | 宿主的时钟、正在运行的脚本和指令偏移；不知道时省略 |

`format` 或 `version` 不同的文件会被拒绝。

## 原版程序

两个工具用同一份 spec 记录原版的调用：在程序内部运行的代理（agent），以及在调试器下运行程序的 `probe.py`。两者写出同样的文件，`producer.kind` 都是 `original`。请用代理；`probe.py` 保留给没有交叉编译产物的 Windows，以及作为第二种参照。

### 代理（agent）

`tools/trace/agent` 构建出两个 32 位 Windows 文件：`silky-agent.exe` 启动游戏程序并让它停在入口点，把 `silky_agent.dll` 载入其中，再让它运行。DLL 在程序内部

- 在 spec 的每个断点处放一个 `int3`，在自己的异常处理函数里读出调用，所以每次停下只花几微秒，而不是一次调试器往返，也不需要 Windows 版 Python；
- 可以让程序的时钟走得更快（`--speed`）：`timeGetTime`、`GetTickCount`、`QueryPerformanceCounter` 和各种等待（`Sleep`、`MsgWaitForMultipleObjects` 等）都经过它；
- 按计划按键和点击：`GetAsyncKeyState`、`GetKeyState` 和 `GetCursorPos` 看到的是计划里的按键和鼠标，点击以客户区坐标投递给窗口，因此不需要 `xdotool`，没有屏幕偏移，窗口也不必映射出来；
- 在某个调用出现时（`--until`）或达到一定调用数后自己结束运行。

在 Linux 上：

```sh
tools/trace/wine-setup.sh       # once per machine: packages, Xvfb :78, a Wine prefix, the agent
tools/trace/original.sh --exe <游戏目录>/ButterflySeeker.exe --spec bs-1.0.1.0.json \
    --plan bs.json --ctrl --speed 4 --seconds 600 --out original.json --game ButterflySeeker
silky-run snap <游戏目录> --lines 1010 --xml /Config/Movie/Play=0 --trace run.json
silky-run diff original.json run.json --ignore tick,script,pc \
    --skip message,smessage,options,choose,BackLog.3 --leftovers
```

`original.sh` 接收 Linux 路径，转换成 Wine 路径交给 `silky-agent.exe`；在 Windows 上用同样的选项直接运行 `silky-agent.exe`。运行结束时它打印一行，包括调用数、结束原因，以及每条规则触发了几次；同样的内容写进记录的 `notes`。从退出码可以看出这次运行能不能用：

| 退出码 | 含义 |
| --- | --- |
| 0 | 按要求结束：`stop`、`--until`、`--max-calls`，或者没有要求停在哪里、时间到了 |
| 3 | 提前结束，或什么也没录到：程序崩溃（会写明错误）、自己关闭、弹出消息框（会记下文字）、停滞不动，或者要求的停止点一直没有出现 |
| 1、2 | 没能启动：文件不存在、程序是另一个版本、没有 X 服务器；选项写错 |

每个调用都是发生时就写入文件，所以崩溃也不会丢。那一行里还有没能读出的调用数，以及被 spec 的 `only` 去掉的调用数。

| 选项 | 含义 |
| --- | --- |
| `--exe`、`--cwd` | 程序，以及运行它的目录 |
| `--spec` | 探针 spec（见下文）；没有时什么也不记录，但计划和时钟仍然有效 |
| `--out`、`--game` | 要写出的记录；写在文件头里的游戏名 |
| `--plan FILE`、`--rule 'PATTERN=ACTIONS'`、`--idle 'MS=ACTIONS'` | 按什么、什么时候按（见下文） |
| `--until PATTERN`、`--max-calls N`、`--seconds N` | 在第一个匹配的调用处、N 个调用后、N 秒后结束运行（默认 600） |
| `--stall N` | N 秒没有调用就结束运行（默认 240；0 表示不限） |
| `--any-build` | 程序的 SHA-256 与 spec 不同也照样运行 |
| `--no-draw` | 省去程序的绘图（见下文） |
| `--seed N` | 随机操作的计划所用的种子（见下文） |
| `--ctrl` | 从一开始就按住 Ctrl，快进程序认为已读的文本 |
| `--speed F` | 让程序的时钟以 F 倍速走 |
| `--clock`、`--tick ADDR` | 把游戏时钟（毫秒）或在 ADDR 读到的帧计数器写作每次调用的 `tick` |
| `--arm-after S` | 先让启动过程运行 S 秒，之后再下断点 |
| `--shots DIR` | `shot` 动作的截图目录（BMP，窗口客户区） |
| `--live FILE` | 运行期间调用写到哪里（默认：记录文件名加 `.live`），一行一个；以 `#` 开头的行是注记。游戏运行时，写进“同名加 `.do`”文件里的动作会被执行，见下文 |

计划是一个 JSON 文件。每条规则按 `diff --from` 的方式匹配调用（`Class`、`Class.sub` 或 `message` 这样的种类，可在冒号后带第一个参数），并按顺序执行它的动作；`idle` 在这么多毫秒内没有调用时运行；`start` 在开头运行一次：

```json
{"rules": [
   {"on": "Game.110", "do": "wait 1500; click 170 318", "times": 1},
   {"on": "Game.22", "do": "wait 2000; shot notebook; click 1215 668"},
   {"on": "Select.2", "nth": 3, "do": "wait 500; click 640 380"},
   {"on": "Script.0:END.MES", "do": "stop"}
 ],
 "idle": {"after": 2000, "do": "click 640 600"}}
```

| 动作 | 含义 |
| --- | --- |
| `click X Y`、`rclick X Y`、`move X Y`、`wheel N` | 鼠标，用窗口客户区坐标（窗口为 1:1 时就是游戏自己的像素） |
| `key NAME`、`down NAME`、`up NAME` | 按一下、按住或松开一个键：`ctrl`、`shift`、`enter`、`esc`、`space`、方向键、`f1`..`f12`、字母、`0x..` |
| `wait MS` | 真实时间的毫秒 |
| `shot NAME` | 把窗口保存为 `--shots` 中的 `NAME.bmp` |
| `speed F`、`stop`、`log TEXT` | 改变时钟、结束运行、写一条注记 |
| `draw on`、`draw off` | 重新打开或关闭绘图 |

规则在每次匹配时触发，或只在第 `nth` 次匹配时触发（此时只一次，除非 `times` 另有规定）；`times` 限制触发次数。规则开头的 `down` 和 `up` 在匹配到的调用执行之前生效，所以可以在一个不能被快进的调用之前松开 Ctrl；其余动作在单独的线程上按顺序执行。

在 Wine 下，大部分时间花在软件绘图上，而记录调用用不到画面。`--no-draw` 跳过程序的绘制调用和 `Present`（Direct3D 9 和 11），录到的调用不变：《バタフライシーカー》到第一个笔记本只要 52 秒，《景の海のアペイリア》到 `s0009.mes` 从 1,118 秒减到 390 秒。`shot` 之前会恢复绘图一秒半，足够程序画出完整的一帧。要看进行中的效果，就提前足够久写上 `draw on`，或者不用 `--no-draw`。

可以预期的情况：打开绘图时，不管时钟多快，帧率都很低。加快时钟能缩短定时等待（在《バタフライシーカー》上，标志画面用了 205 个调用，而不是约 1,400 个），文本则是 Ctrl 快进多快就走多快。时钟太快也可能让程序出错：《景の海のアペイリア》在 `--speed 4` 下关闭 DNA PC 画面时崩溃过一次，正常速度下则顺利通过，而且快进文本并不更慢。按住 Ctrl，并在运行停滞时点击一下，约两分半钟就把《バタフライシーカー》从启动推进到第一个笔记本（1,006 条消息、10,230 个调用），全程无人看管。影片最好在游戏设置里关掉（运行时这边用 `--xml`），因为 Wine 的影片播放器可能卡住。不过关掉之后，有些脚本会要一张文件里没有的图，程序就停在那里：《同級生》停在片头影片处（见 [engine-2022](builds/engine-2022.zh-CN.md)），《ふゆから、くるる。》停在第一个奔跑场景（见 [engine-2026](builds/engine-2026.zh-CN.md)）。

程序只有在自己的窗口有焦点时才认得按住的 Ctrl，所以在同一个 Wine 前缀里再开一个游戏，前一个就会慢到每次空闲点击才走一行。要同时跑两个，就给每个游戏单独的 `WINEPREFIX` 和 `DISPLAY`。加上 `--no-draw`，两个一起跑时每个都和单独跑差不多快；打开绘图时它们要抢处理器，四核机器上并不比先后跑快。《同級生》这样 1920x1080 的游戏会占满虚拟屏幕，所以计划里的坐标只对写它时的屏幕大小有效（这里是 1600x1200）。

原版的记录值得保存：一条路线录下来之后，连同生成它的命令，以后对运行时的改动只要用这个文件、配合 `snap` 和 `diff` 就能检查，只有新路线才需要再用 Wine。

### 检查所有保存的路线

```sh
tools/trace/routes.py check  <记录目录> <游戏目录...>
tools/trace/routes.py record <记录目录>/bs/boot-to-notebook1.route.json <游戏目录> --out new.json
```

`check` 在运行时上跑一遍记录目录下的所有路线（同时跑几条），逐条与原版的记录对照。不需要 Wine，下面四条路线一共约两秒。游戏目录也可以写成装着几个游戏的上级目录；每条路线按程序的文件名和 SHA-256 找自己的游戏，找不到就跳过。每条路线输出一行：

```text
ok   apeiria/boot-to-s0009: 56225 calls, 2 known differences, 0 new, 0 gone, 1 s
FAIL doukyuusei/boot-to-room: 1228 calls, 0 known differences, 1 new, 0 gone, 2 s
    + Music.1(0, "room1.wav")
```

跑过的路线都只有已知差异时退出码为 0，有新差异时为 1，一条也没跑成时为 2。看过新差异、确认没有问题之后，用 `--accept` 把它们写进 `<名字>.known.txt`。`--only bs/` 按名字挑选路线。

一条路线就是记录旁边的一个 `<名字>.route.json`：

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

`record` 让原版重新跑一遍这条路线。每次运行都会改动游戏的存档，而 Ctrl 能快进哪些文本由已读标记决定，所以它先把 `start` 里的文件放好：`game/` 是游戏目录，`appdata/` 是前缀里的 `%APPDATA%`；文件可以是路线旁边某个文件的副本，可以是一段文本（其中的 `{game}` 换成游戏目录的 Windows 路径），也可以是 `size` 个值为 `fill` 的字节。`replace` 里的目录会先清空；不是 `record` 放进去的存档会移到一边，不会删除。`--` 之后的选项交给 agent。它从不覆盖已保存的记录：先用 `diff` 对照新记录，再自己复制过去。

`check` 能看到的和 `diff` 一样多。随机操作的路线，`snap` 里用 `--replay` 加上旁边的记录（`["--lines", "99999", "--replay", "roam-3.json"]`），见下文。原版的调用不带消息文本；用了 `--leftovers`，缺了前几个参数的调用也算匹配。所以结果全对，说明的是同样的调用按同样的顺序出现，不代表画面正确。

#### 中途手动操作

运行可能停在计划里没有对应规则的画面。不必重新开始：往“运行期间的文件名加 `.do`”里添一行动作即可。新写的行会排在计划剩余动作的前面，所以某条规则反复答错、卡在同一画面时，也能这样走出来：

```sh
echo "shot where; click 640 201" >> original.json.live.do
```

之后把管用的动作写进计划，这次运行才能重复。

#### 随机操作与重放

逐步写好的计划可以走完固定的剧情。自由行动、地图和菜单的走法太多，写不完，这时可以让计划随机操作：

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

数字可以写成范围（`60..1540`）；规则执行完 `do` 之后，还可以从 `pick` 里抽动作来执行：抽一组，或者抽 `picks` 指定的次数，被抽中的机会按 `weight`（默认 1）计算。同一个种子在同样的调用处给出同样的点击，`--seed` 可以换一个种子，记录的注记里会写明。每次都要从同样的存档开始，否则游戏自己就可能走上另一条路。

之后用 `silky-run snap --replay original.json` 让运行时照着原版玩家的走法再走一遍。遇到选择、房间、地图或菜单等玩家操作时，用原版那次调用的返回值作答；其余的都由运行时自己算出，再用 `diff` 比较：

```sh
tools/trace/original.sh --exe <游戏目录>/doukyuusei.exe --spec doukyuusei.json --plan play.json --seed 3 \
    --ctrl --no-draw --out original.json --game Doukyuusei
silky-run snap <游戏目录> --lines 99999 --replay original.json --trace run.json
silky-run diff original.json run.json --ignore tick,script,pc \
    --skip message,smessage,options,choose,BackLog.3 --leftovers --max 5
```

只要记录里有标题菜单的返回值，标题菜单也同样作答，所以一份记录可以包含好几次游玩。记录里没有答案（一般是到了结尾）、两边问的不是同一件事，或者没有哪个选项会给出原版的返回值时，重放就停下。从记录里取来的答案当然相同，所以重放查不出哪个按钮对应哪个答案，这要靠比较画面。重放也不会移动主角：行走地图上只取他到达的地点，所以从他所站位置开始的脚本行走，步数可能不同。重放需要带返回值的记录，也就是 spec 里要有 `result` 断点。

重放跳过了玩家这一侧：哪个按钮给出哪个答案，指针移上去时什么会亮起来，面板怎样滑入。这些可以用 `silky-run play` 检查：它照着计划点击，并保存同样的截图：

```sh
tools/trace/original.sh --exe <游戏目录>/doukyuusei.exe --spec doukyuusei.json --plan room.json --ctrl --shots original
silky-run play <游戏目录> --plan room.json --ctrl --font ipag.ttf --shots ours --trace ours.json
```

`tools/trace/shots.py original ours --sheet differences.png`（需要 Pillow 和 NumPy）列出每对截图相差多少，并把有差异的并排放在一张图里。小差异是正常的：Wine 和运行时缩放图片、绘制文字的方式略有不同。

它不开窗口，也不用真的等：计划里的等待按计划的速度算作游戏时间，在 Wine 下要几分钟的流程几秒就跑完。如果计划里的坐标不是按游戏自己的画面写的，用 `--client 1600x1200` 说明当时窗口有多大。`--xml` 像 `snap` 一样预设配置项，`--saves` 指定开始时的存档；没有存档时，“继续”和读档按钮是灰的，原版也是这样。随机计划也能这样跑，但只有两边在同一时刻接受点击时才会走在一起；较长的随机流程用 `--replay`，单个画面用 `play`。

### 调试器探针

`tools/trace/probe.py` 通过 Win32 调试 API 运行游戏程序（在 Windows 上，或在 Wine 中使用 32 位 Windows 版 Python），在 spec 指定的地址停下，从寄存器和内存读出调用，写出同样格式、`producer.kind` 为 `original` 的文件。对程序唯一的写入是断点字节，每次命中后立即恢复。

```sh
wine python.exe tools/trace/probe.py --exe fuyukuru.exe --cwd <游戏目录> \
    --spec fuyukuru-2026.json --out original.json --seconds 120 --game Fuyukuru
silky-run diff original.json run.json --ignore tick,script,pc,result \
    --skip message,smessage,options,choose
```

### spec

两个工具都只看得到 `native` 调用（以及 spec 标记的位置），所以比较时去掉消息和选项。

一个断点就能覆盖所有引擎调用：引擎的 `native` 处理函数刚弹出类号的位置，此时语句的值仍在脚本的值栈上。spec 给出这个地址（链接地址，默认 `image_base` 为 0x400000）、类号所在的位置、各类号的名字，以及值栈的布局：

| 字段 | 含义 |
| --- | --- |
| `sha256`（顶层） | 这份 spec 对应的程序的 SHA-256，可以是一个列表。程序是别的版本时地址对不上，agent 不会启动它 |
| `breakpoints[].at` | 停下的地址 |
| `breakpoints[].call` | 调用名，或 `{"read": 表达式, "names": {"1": "Select", ...}}`，按在该处读到的值命名 |
| `breakpoints[].stack` | `true`：参数就是栈上的值，最后一个是子命令 |
| `stack.vector` | 栈对象，一个 vector，前两个字是起点和终点 |
| `stack.size`、`kind`、`int`、`str` | 每个值的大小，及其种类、数字和字符串（MSVC `std::string`）的偏移 |
| `stack.kinds` | 哪些种类值是数字，哪些是字符串：`{"0": "int", "1": "str"}` |
| `breakpoints[].only` | `{"read": 表达式, "is": [...]}`：只保留读到的值是其中之一的命中，例如脚本自身循环的返回地址，因为引擎会自己执行一些调用 |
| `breakpoints[].sub`、`args`、`by_sub`、`script`、`pc` | 不用 `stack` 时，为每个值写表达式，参数 `type` 为 `int`、`str`、`wstr`（UTF-16）或 `string`（MSVC `std::string` 的地址） |
| `breakpoints[].hold`、`carry`、`join`、`drop` | 带 `args` 的断点上的 `hold`：把值按该名字保存，不记录调用。有 `join`（分隔符）时，值还保存着的时候再次命中会追加，字符串之间用它连接。`stack` 断点上的 `carry`，`{"hold": 名字, "calls": ["BackLog.3", ...]}`：把保存的值作为参数交给下一个这样的调用。用于引擎接收、但不放到值栈上的文本。任何断点上的 `drop`（`"drop": 名字`）在命中时丢弃该名字保存的值。 |
| `breakpoints[].result` | `true`：这里紧接在调用之后，栈顶的值就是该调用的返回值（仅 agent 支持） |
| `breakpoints[].vector` | 栈对象在这个位置的地址，与 `stack.vector` 不同时填写 |
| `encoding`（顶层，也可写在 `stack` 和参数里） | 程序内存里的字符串怎么解码：默认 `cp932`；引擎在压入脚本文本时会转换的版本用 `utf-8` |

表达式由寄存器、数字、`+`、`-` 和表示该地址处 32 位值的 `[...]` 组成。只有 `call` 名字、没有参数的断点用来标记位置，例如一个函数的开头和结尾，以便计时。`--arm-after` 让启动过程全速运行，之后再下断点；`--tick` 指定每次调用时读取的帧计数器地址，`--clock` 则写入从启动起的毫秒数。`--live FILE` 还会把每个调用在发生时逐行写入文件，供驱动游戏的脚本（点击，或按住 Ctrl 快进直到某个调用出现）查看。两者都在调用执行前停下；`result` 来自调用之后的第二个断点。各版本的地址和布局见 [builds/](builds/README.zh-CN.md) 中对应的页面。

`diff` 会把紧接着重复出现的、最多 8 个调用组成的块只算一次（`--no-squash` 保留原样）：脚本用循环等待声音和渐变，循环次数取决于等待的时间，每次运行以及在 Wine 下都不相同。脚本还会随机选择一些音效，因此即使是原版的两次运行，某些调用的字符串也可能不同。

没有取走语句全部值的处理函数会把剩下的值留在栈上，压在之后语句的值下面，直到脚本返回。探针读取整个栈，所以原版之后的调用前面会带着这些值。

`--leftovers` 让 `diff` 容忍这种情况：名称相同的调用，只要原版的参数以运行时的参数结尾（多出的值只在原版一侧、位于最前面），就算匹配。只有原版一侧才有的返回值也是这样的遗留值。重复的块也按同样方式只算一次，所以每次多带一个遗留值的同一个调用只算一次；返回值取最后一轮的来比较。

目前用这个办法把原版和 `silky-run snap` 对照到了这里：

| 游戏 | 路线 | 对照的调用数 | 差异 |
| --- | --- | --- | --- |
| 《ふゆから、くるる。》（2026 年版） | 从启动经第一个选择（选第一项）到第一个奔跑场景；影片关闭 | 24,926 | 一个随机音效，三处等待循环 |
| 《同級生》（2022 年版） | 从启动到第一次自由行动时主角的房间 | 1,229 | 无 |
| 《同級生》（2022 年版），含返回值 | 从第一次自由行动开始随机操作：在房间、街道地图、时钟和选择中作答 142 次 | 3,676 | 无 |
| 《ふゆから、くるる。》（2026 年版），含返回值 | 最初 6,000 个调用 | 5,372 | 一个随机音效，三处等待循环 |
| 《景の海のアペイリア》（2017 年版），含返回值 | 最初 1,300 条消息 | 8,594 | 一处等待循环 |
| 《景の海のアペイリア》（2017 年版） | 从启动到 `s0009.mes` 开头；影片关闭 | 56,225 | 两处等待循环 |
| 《言の葉舞い散る夏の風鈴》（2017 年版） | 整个游戏：三条路线和最后的故事，直到回到标题；影片关闭 | 276,859 | 启动时的三个调用 |
| 《缶詰少女ノ終末世界》（2017 年版） | 全部剧情，分三次记录，走到四个结局；影片关闭 | 503,353 | 一个随机音效，启动时的三个调用，一种 `MesWnd.3` 调用 |

等待循环等的是声音；无界面运行不播放声音，所以运行时会立即离开。表里比的是引擎调用的参数和顺序，不含消息、选项，以及（《同級生》除外）`BackLog.3`，因为它的文本只有运行时的记录里才有。画面和时间不在比较之内。spec 的 `only` 字段会去掉引擎自己重复执行的调用，所以 `Voice.5` 和人名调用也参与了比较。

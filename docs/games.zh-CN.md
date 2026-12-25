# 游戏

[English](games.md) | 简体中文

各个游戏在 silky-rs 上的运行情况。所有游戏共用的引擎见 [engine.zh-CN.md](engine.zh-CN.md) 和 [features.zh-CN.md](features.zh-CN.md)。`silky-run snap` 会列出运行时尚未执行的所有引擎调用。

| 游戏 | 识别依据 | 页面 |
| --- | --- | --- |
| ふゆから、くるる。（国际版 1.0.1.0；日文盒装版 1.0.0.0 和 1.0.1.0） | `fuyukuru.exe` | [games/fuyukuru.zh-CN.md](games/fuyukuru.zh-CN.md) |
| きまぐれテンプテーション（日文版，带官方更新 1.04），界面、E-mote 模型和附加内容可用；无界面模式下用 `K1_ROUTE` 能到达所有结局 | `kimaten.exe` | [games/kimaten1.zh-CN.md](games/kimaten1.zh-CN.md) |
| きまぐれテンプテーション2（2024 年日文版，1.02 补丁） | `kimaten2.exe` | [games/kimaten2.zh-CN.md](games/kimaten2.zh-CN.md) |
| 先輩が私の妄想にドージンする（日文版 1.0.1.0），无界面模式下剧情文本可播放到结局 | `doujin.exe` | [games/doujin.zh-CN.md](games/doujin.zh-CN.md) |
| 景の海のアペイリア（日文版，带官方更新），剧情和鉴赏模式可用 | `apeiria.exe` | [games/apeiria.zh-CN.md](games/apeiria.zh-CN.md) |
| 景の海のアペイリア ～カサブランカの騎士～（日文版 1.0.0.0），剧情和鉴赏模式可用 | `casablanca.exe` | [games/casablanca.zh-CN.md](games/casablanca.zh-CN.md) |
| 言の葉舞い散る夏の風鈴（日文版，盒装版 1.0.0.0 和更新 1.0.1.0），剧情和鉴赏模式可用；整个故事已与原版对照 | `kotonatsu.exe` | [games/kotonatsu.zh-CN.md](games/kotonatsu.zh-CN.md) |
| 缶詰少女ノ終末世界（日文版 1.0.0.0），剧情和鉴赏模式可用；全部剧情和四个结局已与原版对照 | `kanoseka.exe` | [games/kanoseka.zh-CN.md](games/kanoseka.zh-CN.md) |
| なないろリンカネーション（2014 年日文版），从标题到结局，含自己的画面、特效、影片和鉴赏 | `nanairo.exe` | [games/nanairo.zh-CN.md](games/nanairo.zh-CN.md) |
| バタフライシーカー（日文版，带官方更新 1.0.1.0），全部剧情，以及推理画面、手帐、系统画面、制作人员名单和附加内容 | `ButterflySeeker.exe` | [games/butterflyseeker.zh-CN.md](games/butterflyseeker.zh-CN.md) |
| バタフライシーカー ～カオスナイトメア～（日文版 1.0.0.0），全部剧情，以及推理画面、制作人员名单和附加内容 | `ChaosNightmare.exe` | [games/chaosnightmare.zh-CN.md](games/chaosnightmare.zh-CN.md) |
| 同級生 Remake（Steam 版，英文和中文），可以游玩房间、行走地图和对话，有原版样式的存档/读档画面、回想记录和设置画面（系统和声音），以及日程按钮打开的旗标列表 | `doukyuusei.exe` | [games/doukyuusei.zh-CN.md](games/doukyuusei.zh-CN.md) |

运行时根据游戏目录中程序文件的名字区分游戏，区分时不读取这个文件。少数游戏有些文字是运行时从程序文件中读取的，见各自的页面。这些名字都没有的目录会作为尚未支持的游戏运行：共用的引擎和通用的 `Game` 命令可以工作，其余的调用会被报告出来。如何加入新游戏见 [adding-a-game.zh-CN.md](adding-a-game.zh-CN.md)。

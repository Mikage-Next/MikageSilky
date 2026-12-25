# Games

English | [简体中文](games.zh-CN.md)

How far each game runs on silky-rs. The engine shared by all games is described in [engine.md](engine.md) and [features.md](features.md). `silky-run snap` lists every engine call the runtime does not carry out yet.

| Game | Known by | Page |
| --- | --- | --- |
| ふゆから、くるる。 (international build 1.0.1.0; Japanese package 1.0.0.0 and 1.0.1.0) | `fuyukuru.exe` | [games/fuyukuru.md](games/fuyukuru.md) |
| きまぐれテンプテーション (Japanese build with the official update 1.04), interface, E-mote models and extras; headless, `K1_ROUTE` reaches every ending | `kimaten.exe` | [games/kimaten1.md](games/kimaten1.md) |
| きまぐれテンプテーション2 (2024 Japanese build, patch 1.02) | `kimaten2.exe` | [games/kimaten2.md](games/kimaten2.md) |
| 先輩が私の妄想にドージンする (Japanese build 1.0.1.0), story text to an ending headless | `doujin.exe` | [games/doujin.md](games/doujin.md) |
| 景の海のアペイリア (Japanese build with the official update), story and extras | `apeiria.exe` | [games/apeiria.md](games/apeiria.md) |
| 景の海のアペイリア ～カサブランカの騎士～ (Japanese build 1.0.0.0), story and extras | `casablanca.exe` | [games/casablanca.md](games/casablanca.md) |
| 言の葉舞い散る夏の風鈴 (Japanese build, package 1.0.0.0 and update 1.0.1.0), story and extras; the whole story compared with the original | `kotonatsu.exe` | [games/kotonatsu.md](games/kotonatsu.md) |
| 缶詰少女ノ終末世界 (Japanese build 1.0.0.0), story and extras; the whole story and all four endings compared with the original | `kanoseka.exe` | [games/kanoseka.md](games/kanoseka.md) |
| なないろリンカネーション (2014 Japanese build), title to ending, with its own screens, effects, movies and extras | `nanairo.exe` | [games/nanairo.md](games/nanairo.md) |
| バタフライシーカー (Japanese build with the official update 1.0.1.0), the whole story with its deduction screens, notebook, system screens, staff roll and extras | `ButterflySeeker.exe` | [games/butterflyseeker.md](games/butterflyseeker.md) |
| バタフライシーカー ～カオスナイトメア～ (Japanese build 1.0.0.0), the whole story with its deduction screens, staff roll and extras | `ChaosNightmare.exe` | [games/chaosnightmare.md](games/chaosnightmare.md) |
| 同級生 Remake (Steam, English and Chinese), plays through the room, the walking maps and conversations, with its own save and load screen, backlog and settings (system and sound), and the schedule button's flag list | `doukyuusei.exe` | [games/doukyuusei.md](games/doukyuusei.md) |

The runtime tells the games apart by the name of the program file in the folder; telling them apart does not read the file. A few games have texts that are read from it at run time, as their pages say. A folder with none of these names is run as a game not known yet: the shared engine and the common `Game` commands work, and the rest is reported. [adding-a-game.md](adding-a-game.md) describes how to add one.

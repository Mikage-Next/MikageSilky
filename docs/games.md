# Games

English | [简体中文](games.zh-CN.md)

How far each game runs on silky-rs; each game's page has the details. The shared engine is described in [engine.md](engine.md). `silky-run snap` lists the engine calls the runtime does not carry out yet.

| Game (build) | Known by | What works | Main gaps | Page |
| --- | --- | --- | --- | --- |
| ふゆから、くるる。 (international build 1.0.1.0; Japanese package 1.0.0.0 and 1.0.1.0) | `fuyukuru.exe` | Every route to its ending, in English and both Chinese; title, message window, selections, system screens, extras, movies, effects | Traced against the original only for the opening | [page](games/fuyukuru.md) |
| きまぐれテンプテーション (Japanese, update 1.04) | `kimaten.exe` | Interface, investigation, map, notebook, E-mote models, effects, extras, staff roll; headless, `K1_ROUTE` reaches every ending | Some effects not compared with the original | [page](games/kimaten1.md) |
| きまぐれテンプテーション2 (2024 Japanese build, patch 1.02) | `kimaten2.exe` | Story, interface, action menu and map, costume screen, notebook and collection, extras, E-mote models | Nothing known | [page](games/kimaten2.md) |
| 先輩が私の妄想にドージンする (Japanese 1.0.1.0) | `doujin.exe` | Story to the ending, interface, doujinshi screen, extras; engine calls agree with the original; most movies with the `ffmpeg` feature | The opening scene's movie is not drawn; movies not compared | [page](games/doujin.md) |
| 景の海のアペイリア (Japanese, official update) | `apeiria.exe` | Whole story, αMAIL, hologram, battle screens and effects, system screens, extras | Traced only in part; system screens compared only in 言の葉舞い散る夏の風鈴, which shares their code | [page](games/apeiria.md) |
| 景の海のアペイリア ～カサブランカの騎士～ (Japanese 1.0.0.0) | `casablanca.exe` | Both routes and the last chapter; Apeiria's screens, new effects, extras; engine calls of the whole story checked against the original | Settings, save, load and backlog use the runtime's older screens | [page](games/casablanca.md) |
| 言の葉舞い散る夏の風鈴 (Japanese, package 1.0.0.0 and update 1.0.1.0) | `kotonatsu.exe` | Whole story, system screens, extras, its effects and staff roll; whole game traced against the original | Mosaic, pulses and full CG pictures not compared on screen | [page](games/kotonatsu.md) |
| 缶詰少女ノ終末世界 (Japanese 1.0.0.0) | `kanoseka.exe` | Whole story and all four endings, system screens, extras, effects, staff roll; traced against the original | Arrow keys on the system screens; full CG pictures not compared | [page](games/kanoseka.md) |
| なないろリンカネーション (2014 Japanese build) | `nanairo.exe` | Title to ending, window menu, calendar, effects, movies, extras, staff roll | No route traced start to end; some movie and effect layers not compared; window menu not tried on Windows or macOS | [page](games/nanairo.md) |
| バタフライシーカー (Japanese, official update 1.0.1.0) | `ButterflySeeker.exe` | Story with the hidden route, search selects, puzzles, notebook, system screens, staff roll, extras | Mouse wheel and arrow keys in the extras; the message window cannot be moved; traced only up to the first notebook | [page](games/butterflyseeker.md) |
| バタフライシーカー ～カオスナイトメア～ (Japanese 1.0.0.0) | `ChaosNightmare.exe` | Whole story with its puzzles, staff roll, extras; story traced against the original | Its save, load, settings and backlog screens do not work yet (quick and auto save do); mouse wheel and arrow keys in the extras | [page](games/chaosnightmare.md) |
| 同級生 Remake (Steam, English and Chinese) | `doukyuusei.exe` | Room, walking maps, conversations, flag list, name entry, save and load, backlog, settings, extras | Some fades, save comments, name entry keys and Chinese text not compared with the original | [page](games/doukyuusei.md) |

The runtime tells the games apart by the name of the program file in the folder; telling them apart does not read the file. A few games have texts that are read from it at run time, as their pages say. A folder with none of these names is run as a game not known yet: the shared engine and the common `Game` commands work, and the rest is reported. [adding-a-game.md](adding-a-game.md) describes how to add one.

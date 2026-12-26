# silky-rs

[![CI](https://github.com/itsCheney/silky-rs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/itsCheney/silky-rs/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/itsCheney/silky-rs)](https://github.com/itsCheney/silky-rs/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

[English](README.md) | **简体中文**

这是 Mikage 使用的 [silky-rs](https://github.com/itsCheney/silky-rs) 分支 MikageSilky。它在上游基础上支持读取汉化补丁文件夹（`kimaten2_chs`：GBK 脚本与重绘的名牌，作为一种语言选择），用 MikageMotion 播放 E-mote，并加入 iOS 应用使用的 C 接口 `crates/mikage-silky`；`mikage` 分支跟随上游 `main`。

用 Rust 重新实现的跨平台 Silky's 引擎（SILKY'S PLUS 与 elf 自 2014 年起使用的 "Silky Engine"）。

**进度：** 仍在开发中。目前有十二款游戏可以运行，完成度不一，见 [docs/games.zh-CN.md](docs/games.zh-CN.md)。其他 Silky Engine 游戏尚未测试。

## 截图

<table>
  <tr><th colspan="2">ふゆから、くるる。</th></tr>
  <tr><td><img src="docs/screenshots/fuyukuru-title.webp" width="400" alt="标题画面（英文）"></td><td><img src="docs/screenshots/fuyukuru-scene.webp" width="400" alt="剧情画面（英文）"></td></tr>
  <tr><td align="center">标题画面（英文）</td><td align="center">剧情画面（英文）</td></tr>
  <tr><th colspan="2">バタフライシーカー</th></tr>
  <tr><td><img src="docs/screenshots/butterflyseeker-title.webp" width="400" alt="标题画面"></td><td><img src="docs/screenshots/butterflyseeker-scene.webp" width="400" alt="两个角色与文本"></td></tr>
  <tr><td align="center">标题画面</td><td align="center">两个角色与文本</td></tr>
  <tr><th colspan="2">言の葉舞い散る夏の風鈴</th></tr>
  <tr><td><img src="docs/screenshots/kotonatsu-title.webp" width="400" alt="标题画面"></td><td><img src="docs/screenshots/kotonatsu-scene.webp" width="400" alt="对话框和环形按钮栏"></td></tr>
  <tr><td align="center">标题画面</td><td align="center">对话框和环形按钮栏</td></tr>
  <tr><th colspan="2">景の海のアペイリア</th></tr>
  <tr><td><img src="docs/screenshots/apeiria-title.webp" width="400" alt="标题画面"></td><td><img src="docs/screenshots/apeiria-mail.webp" width="400" alt="αMAIL 画面"></td></tr>
  <tr><td align="center">标题画面</td><td align="center">αMAIL 画面</td></tr>
</table>

游戏版权归各自的制作者所有，不包含在本仓库中。

## 游玩

需要你自己持有游戏。从 [Releases 页面](https://github.com/itsCheney/silky-rs/releases) 下载 silky-rs。

- **Windows、macOS、Linux：** 运行 `silky-player <游戏目录>`。光盘镜像（`.iso`）也可以直接打开。游戏带简体中文时，用 `--lang zh-hans` 选择。
- **Android 8.0 及以上（arm64）：** 安装 APK，在应用里添加游戏。
- **iOS 和 iPadOS 15 及以上：** IPA 未签名，请用 AltStore、Sideloadly、TrollStore 或自己的开发者账号安装。

移动端应用还没有在真机上试过，见 [docs/mobile.zh-CN.md](docs/mobile.zh-CN.md)。

| 按键 | 作用 |
| --- | --- |
| 单击、回车、空格 | 继续 |
| 按住 Ctrl | 快进 |
| 右键 | 隐藏对话框，或关闭画面 |
| 滚轮向上 | 回想 |
| Esc | 关闭画面或结束影片 |

## 构建

需要 Rust 1.88 或更新版本。Linux 还需要 ALSA 头文件（`libasound2-dev`）。

```sh
git clone --recursive https://github.com/itsCheney/silky-rs
cd silky-rs
cargo run --release -p silky-player -- <游戏目录>
```

提交前运行 `cargo test --workspace`。

## 文档

- [游戏](docs/games.zh-CN.md)、[运行](docs/running.zh-CN.md)、[Android 和 iOS](docs/mobile.zh-CN.md)
- [引擎](docs/engine.zh-CN.md)、[引擎版本](docs/builds/README.zh-CN.md)、[Game 命令](docs/game-commands.zh-CN.md)
- [加入新游戏](docs/adding-a-game.zh-CN.md)、[命令行工具](docs/cli.zh-CN.md)、[调用记录](docs/trace.zh-CN.md)

## 规则

- 游戏数据不进入仓库：脚本、声音、程序和转储都不提交，图片只有 `docs/screenshots/` 里的截图。测试使用在代码中构造的小文件。
- 运行时从不运行游戏的程序。少数游戏有些文字或数据表只存在于程序文件里，这时只把它当数据读取。复制保护不在本项目范围内。
- 未知的操作码和引擎函数会连同参数一起报告，绝不当作成功处理。

## 致谢与许可证

封包、LZSS、AKB 和 VSD 的格式参考了 [GARbro](https://github.com/morkt/GARbro)（MIT）。脚本操作码表最初来自 TesterTesterov 的 [mesScriptAsseAndDisassembler](https://github.com/TesterTesterov/mesScriptAsseAndDisassembler)。详见 [THIRD_PARTY.md](THIRD_PARTY.md)。

GPL-3.0-or-later，见 [LICENSE](LICENSE)。E-mote 由 [MikageMotion](https://github.com/Mikage-Next/MikageMotion) 播放，同为 GPL-3.0-or-later。`crates/silky-runtime/src/emote/draws.rs`（改编自 [siglus_rs](https://github.com/xmoezzz/siglus_rs)）为 MPL-2.0。

本项目的许可证不授予原版游戏的程序、图片、声音或脚本的任何权利。

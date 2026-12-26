# 运行

[English](running.md) | 简体中文

## 构建

需要 Rust 1.88 或更新版本。E-mote 播放器是子模块，克隆时加 `--recursive`，或先拉取它。

```sh
git submodule update --init
cargo build --release
cargo test --workspace
```

生成的程序位于 `target/release`。每次推送后 CI 都会构建 Windows 版程序（`silky-rs-windows` 构件）；打标签的 Release 附带所有平台的构建。Android 和 iOS 应用见 [mobile.zh-CN.md](mobile.zh-CN.md)。

### ASF 影片（可选）

《先輩が私の妄想にドージンする》的影片是 ASF 文件（VC-1 视频、WMA Pro 声音），内置的 MPEG-1 解码器读不了。`silky-runtime` 的 `ffmpeg` 功能（由 `silky-player` 和 `silky-run` 转发）用静态链接的精简版 FFmpeg（仅 LGPL）解码它们。该功能默认关闭；关闭时构建不变，这些影片会被跳过。

```sh
tools/ffmpeg/build.sh                            # 获取 FFmpeg n7.1 并安装到 target/ffmpeg
cargo build --release --features silky-player/ffmpeg,silky-run/ffmpeg
```

`tools/ffmpeg/build.sh [前缀]` 需要 git、make 和 C 编译器（找到 nasm 时会使用）；`FFMPEG_SRC=<目录>` 改为构建已有的源码树，而不是下载。cargo 构建会在 `target/ffmpeg` 或 `SILKY_FFMPEG_DIR` 中找这些库，找不到时报错并指出该脚本。这些库合计约 23 MB。

## silky-player

```sh
silky-player <游戏目录>                    # 游戏的第一种语言
silky-player <游戏目录> --lang zh-hans     # 简体中文（或 1）
silky-player <游戏目录> --font msyh.ttc --font arial.ttf
```

存档保存在 Windows 的 `%APPDATA%\silky-rs\<游戏目录名>`（macOS 为 `~/Library/Application Support/silky-rs/...`，其他系统为 `$XDG_DATA_HOME/silky-rs/...` 或 `~/.local/share/silky-rs/...`），可用 `--saves <目录>` 指定其他位置。不指定 `--font` 时，播放器会先在 Windows 字体目录中查找游戏设置里使用的字体（按语言用 Arial、微软雅黑、微软正黑体或 MS Gothic），再查找 macOS 和 Linux 上的常见字体。单击、回车或空格继续；按住 Ctrl 会快进文字，未读文字也会跳过；右键隐藏对话框（可在设置中更改）；滚轮向上打开回想记录；Esc 关闭画面或结束视频。なないろリンカネーション 有原版的窗口菜单（Windows 上在窗口里，macOS 上在菜单栏里，Linux 上没有）和窗口标题，关闭按钮会先询问是否退出；见[它的页面](games/nanairo.zh-CN.md#窗口菜单窗口标题和关闭按钮)。原版可以用方向键在按钮间移动指针、用回车点击的地方，播放器也可以；在《同級生》里方向键还能在地图上移动主角（按住 Shift 或 Ctrl 走得更快）。播放器通过 wgpu（Metal、Vulkan、D3D12）在 GPU 上合成画面：运行时记录每帧要绘制的内容，由 `silky_runtime::compose` 按窗口尺寸绘制，图片、字形和 E-mote 模型都保留在 GPU 上。加 `--software`（或机器没有可用的 GPU）时改为软件绘制。`--trace <文件>` 在关闭窗口时把这次会话的引擎调用写入记录文件（见 [trace.zh-CN.md](trace.zh-CN.md)）。

## 光盘镜像

```sh
silky-player game.iso
```

包装版光盘里，安装程序旁边就有一个装好的游戏目录（`image`），所以光盘镜像不用安装就能玩。程序从镜像的根目录起逐层查找，第一个有 `Patch.xml`、`FileInfo.xml` 或 `Script.arc` 的目录就是游戏目录。能读 ISO 9660（含 Joliet 文件名）和 UDF 格式、2048 字节扇区的镜像；`.mdf`、`.bin` 和压缩过的镜像不行。存档目录用镜像的文件名命名，不带扩展名。

后来发布的更新不在镜像里。要玩更新后的版本，先用 `silky-tool disc` 解开镜像，再把更新的文件复制到游戏目录。

## 嵌入

`silky-runtime::Session` 持有一个运行中的游戏（解释器、运行时、渲染器和界面），接收指针、按键和时钟输入；桌面播放器以及以后的嵌入方式只负责转发输入并显示它的画面。

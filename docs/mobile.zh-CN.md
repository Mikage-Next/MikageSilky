# Android 和 iOS

[English](mobile.md) | 简体中文

`silky-mobile` 是手机和平板上的播放器：先是你的游戏库，选中后就是和桌面端一样的播放器。应用界面有英文和简体中文。每个 [Release](https://github.com/itsCheney/silky-rs/releases) 都附带安装包。

## 安装

- **Android**（8.0 或更新，arm64）：安装 `silky-player-<版本>-android-arm64.apk`。
- **iOS 和 iPadOS**（15 或更新）：`silky-player-<版本>-ios-unsigned.ipa` 没有 App Store 签名。可以用 AltStore、Sideloadly 或自己的开发者账号安装，它们会在安装时签名；TrollStore 可以直接安装。

## 添加游戏

应用里的**添加游戏**会打开系统的文件选择器：选择游戏的目录（有 `Patch.xml` 或 `.arc` 文件的那个），或包装版的光盘镜像（`.iso`）。应用会把它复制到自己的目录里，所以要再占一份空间，复制完可以删掉原来的。复制时可以去看别的页面，但不能关闭应用。Android 的选择器不能同时选目录和文件，所以那里有两个按钮。

也可以从电脑复制，把目录或镜像原样放进应用目录：

| | 应用目录 |
| --- | --- |
| Android | 设备存储里的 `Android/data/moe.cheney233.silkyrs/files`（通过 USB，或用能打开 `Android/data` 的文件管理器） |
| iOS | 文件 > 我的 iPhone（或 iPad）> Silky Player，或在电脑上用访达或 iTunes 的文件共享 |

每次回到应用时都会重新查找。

应用目录里：

- `saves/<游戏目录名>`：各游戏的存档（镜像用去掉 `.iso` 的文件名）。在应用里移除游戏不会删除存档。
- `fonts/`：放进去的字体文件（`.ttf`、`.ttc`、`.otf`）会优先于系统字体用于显示文字。没有的话，Android 上用 Noto Sans CJK 或 Droid Sans Fallback，iOS 上用冬青黑体或苹方。设置里可以选定其中一个。
- `settings.json`：应用的设置。

## 游玩

游戏库最上面是上次玩的游戏，图片来自它最新的存档；**继续**会读取这个存档。其他游戏在下面。每个游戏的页面里可以进入标题画面、查看存档、选择文字语言（有多种时），以及移除游戏。

游戏横屏运行，iPad 上横竖都可以。手机屏幕比游戏画面宽，四个按钮就放在画面旁的黑边里，避开摄像头（平板上在画面下方）：

| 按钮 | 相当于 |
| --- | --- |
| 菜单 | 应用的菜单：标题画面、输入名字时的键盘、退出游戏 |
| 返回 | 右键（隐藏对话框，或关闭画面） |
| 回想 | 滚轮向上（打开回想记录） |
| 快进（按住） | 按住 Ctrl |

在画面上：

| 操作 | 相当于 |
| --- | --- |
| 点按 | 左键单击 |
| 拖动 | 按住鼠标左键移动（滑块） |
| 双指点按 | 右键 |
| 下滑 | 滚轮向上 |
| 返回键（Android） | 右键 |

设置里可以把按钮换到另一侧或隐藏（隐藏后用三指点按打开菜单），也可以关掉这两个手势。需要输入名字时，应用会弹出输入框，用手机自己的键盘输入。

游戏出错停止时，会有一个页面显示原因，并可以一键复制用于报告。

## 尚未支持

- ASF 格式的影片（先輩が私の妄想にドージンする）会被跳过，与不带 `ffmpeg` 功能的构建相同。
- 在 Android 模拟器（选择并复制游戏、游戏库、游戏的标题和剧情、存档、菜单、切到后台再回来）和桌面上用鼠标试过。iOS 上只在模拟器里看过首页，还没有试过运行游戏。

## 构建

应用是 `silky-mobile` 这个 crate：Android 上是给 NativeActivity 用的动态库，iOS 上是可执行文件。在桌面上，`cargo run -p silky-mobile -- <目录>` 可以用某个目录打开应用，`SILKY_UI_SIZE=390x844` 让窗口变成手机的形状（单位是点；`SILKY_UI_INSETS=47,0,47,21` 会留出摄像头的位置）。

```sh
tools/mobile/android.sh    # target/mobile/silky-player.apk
tools/mobile/ios.sh        # target/mobile/silky-player.ipa（需要装有 Xcode 的 macOS）
tools/mobile/ios-sim.sh    # 在 iOS 模拟器里截图，存到 target/mobile/screens
```

最后一个会在 iPhone 和 iPad 模拟器里打开应用，在横竖屏来回切换时连续截图，最后再截一张中文界面。应用有改动时，“iOS screens” 工作流也会跑一遍并保存截图。

`android.sh` 需要 Rust 目标 `aarch64-linux-android`、`cargo-ndk`、带 build-tools 和 platform 的 Android SDK（`ANDROID_HOME`）、NDK（`ANDROID_NDK_HOME`），以及 JDK 11 或更新版本（用来编译打开文件选择器和名字输入框的一小段 Java）。签名用的 keystore 由 `ANDROID_KEYSTORE`（或 `ANDROID_KEYSTORE_BASE64`）、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`（默认 `silky`）和 `ANDROID_KEY_PASSWORD` 指定；`ANDROID_ABIS` 选择 ABI（默认 `arm64-v8a`，模拟器可加上 `x86_64`）。没有 keystore 的话会生成一次性的密钥，这样的 APK 不能覆盖安装用其他密钥签名的版本。`ios.sh` 需要目标 `aarch64-apple-ios`，只做 ad hoc 签名。

推送 `v*` 标签时（或手动运行并给出标签时），[发布工作流](../.github/workflows/release.yml) 会运行这两个脚本和桌面端的构建，并创建一个附带这些文件的 Release 草稿。它从仓库的 secrets 读取同样的 keystore 设置。

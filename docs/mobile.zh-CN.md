# Android 和 iOS

[English](mobile.md) | 简体中文

`silky-mobile` 是手机和平板上的播放器：先列出应用目录里的游戏，选中后就是和桌面端一样的播放器。每个 [Release](https://github.com/itsCheney/silky-rs/releases) 都附带安装包。

## 安装

- **Android**（8.0 或更新，arm64）：安装 `silky-player-<版本>-android-arm64.apk`。
- **iOS 和 iPadOS**（15 或更新）：`silky-player-<版本>-ios-unsigned.ipa` 没有 App Store 签名。可以用 AltStore、Sideloadly 或自己的开发者账号安装，它们会在安装时签名；TrollStore 可以直接安装。

## 添加游戏

把每个游戏的目录（有 `Patch.xml` 或 `.arc` 文件的那个）复制到应用目录：

| | 应用目录 |
| --- | --- |
| Android | 设备存储里的 `Android/data/moe.cheney233.silkyrs/files`（用电脑通过 USB 复制，或用能打开 `Android/data` 的文件管理器） |
| iOS | 文件 > 我的 iPhone（或 iPad）> Silky Player，或在电脑上用访达或 iTunes 的文件共享 |

包装版的光盘镜像（`.iso`）也可以直接放进去。列表会显示那里所有能作为游戏打开的目录和镜像，每次回到列表都会重新查找。有多种文字语言的游戏，选中后会先问用哪种。

应用目录里：

- `saves/<游戏目录名>`：各游戏的存档（镜像用去掉 `.iso` 的文件名）。
- `fonts/`：放进去的字体文件（`.ttf`、`.ttc`、`.otf`）会优先于系统字体用于显示文字。没有的话，Android 上用 Noto Sans CJK 或 Droid Sans Fallback，iOS 上用冬青黑体或苹方。

## 触屏操作

| 操作 | 相当于 |
| --- | --- |
| 点按 | 左键单击 |
| 拖动 | 按住鼠标左键移动（滑块） |
| 一根手指按住时再放上第二根 | 右键（隐藏对话框，或关闭画面） |
| 返回键（Android） | 右键 |

在游戏列表里，拖动可以滚动，返回键可以退出语言选择。游戏结束或出错停止后，会回到列表，并在列表上显示错误信息。

## 尚未支持

- 没有屏幕键盘：名字输入只能用默认名字，也不能粘贴。
- 没有鼠标滚轮，回想记录只能用游戏自己的按钮（如果有）打开。
- ASF 格式的影片（先輩が私の妄想にドージンする）会被跳过，与不带 `ffmpeg` 功能的构建相同。
- 在 Android 模拟器（游戏列表、游戏的标题和剧情、切到后台再回来）和桌面上用鼠标试过，还没有在手机和 iOS 上试过。

## 构建

应用是 `silky-mobile` 这个 crate：Android 上是给 NativeActivity 用的动态库，iOS 上是可执行文件。在桌面上，`cargo run -p silky-mobile -- <目录>` 可以显示某个目录的游戏列表。

```sh
tools/mobile/android.sh    # target/mobile/silky-player.apk
tools/mobile/ios.sh        # target/mobile/silky-player.ipa（需要装有 Xcode 的 macOS）
```

`android.sh` 需要 Rust 目标 `aarch64-linux-android`、`cargo-ndk`、带 build-tools 和 platform 的 Android SDK（`ANDROID_HOME`）以及 NDK（`ANDROID_NDK_HOME`）。签名用的 keystore 由 `ANDROID_KEYSTORE`（或 `ANDROID_KEYSTORE_BASE64`）、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`（默认 `silky`）和 `ANDROID_KEY_PASSWORD` 指定；`ANDROID_ABIS` 选择 ABI（默认 `arm64-v8a`，模拟器可加上 `x86_64`）。没有 keystore 的话会生成一次性的密钥，这样的 APK 不能覆盖安装用其他密钥签名的版本。`ios.sh` 需要目标 `aarch64-apple-ios`，只做 ad hoc 签名。

推送 `v*` 标签时（或手动运行并给出标签时），[发布工作流](../.github/workflows/release.yml) 会运行这两个脚本和桌面端的构建，并创建一个附带这些文件的 Release 草稿。它从仓库的 secrets 读取同样的 keystore 设置。

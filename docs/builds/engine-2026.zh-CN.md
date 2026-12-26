# engine-2026

[English](engine-2026.md) | 简体中文

ふゆから、くるる。下载版中的引擎：`fuyukuru.exe` 1.0.1.0，含日文、英文和中文，2026-03-18 用 Visual Studio 2022 链接，SHA-256 `eeaf1f25cfcc8105c0d0720a46266815c2bb3ee28696cc1374f863f8cdfdb707`。

这是基础配置：`crates/silky-runtime/src/host.rs` 中的引擎类最初就是按这个版本写的，未知游戏也使用它。各个类的处理见 [engine.zh-CN.md](../engine.zh-CN.md)。它的影片调用和 [engine-2024](README.zh-CN.md#engine-2024) 相同，而不是同一游戏 2021 年盒装版（[engine-2021](README.zh-CN.md#engine-2021)）的那一套。

## 游戏

- [ふゆから、くるる。](../games/fuyukuru.zh-CN.md)（下载版）

## 调用记录探针

程序链接地址（映像基址 0x400000），供 `tools/trace/probe.py` 使用（见 [trace.zh-CN.md](../trace.zh-CN.md)）。已在 Wine 下核对从启动到剧情开头几行的部分。

| 内容 | 地址 |
| --- | --- |
| 脚本操作码分派（操作码 0x18 进入 `native` 处理函数） | 0x44ae7c（字节表 0x44cac4，跳转表 0x44ca04） |
| `native` 处理函数；弹出类号，再按 类号 − 1 分派（表 0x430458） | 0x42f8e0 |
| 断点：类号已弹出，语句的值仍在栈上 | 0x42f941（`esi` = 类号，`[ebp-0x58]` = 脚本对象，其值栈是一个 vector） |
| 弹出值：复制栈顶的值，每个 0x4c 字节；+0 为种类（0 数字，1 字符串），+4 为数字，+0xc 为 `std::string` | 0x44cb20 |
| 类 25（`Xml`）等几个类在分派内部直接处理，不经过各自的 `CFunc` 对象 | 0x42ffd9 |
| 脚本自身循环的返回地址，在断点处从 `[[ebp]+4]` 读取。新的一行开始时，引擎会从别处（返回地址 0x4a9b80）把上一行的 `Voice.5` 和 `Game.23` 再执行一次，这并不是脚本发出的调用 | 0x4a93c0 |
| `native` 处理函数刚返回之处，用来读返回值；这里同一循环的返回地址在 `[ebp+4]` | 0x44b77e（`edi` = 值栈） |

这个版本的 spec 见英文页面。

关掉影片（`/Config/Movie/Play` 为 0）时，脚本会用一张静止图代替影片，而其中有些图并不在文件里：`fk004a.mes` 的第一个奔跑场景要的是 `run00.akb`，文件里只有 `RUN00.VSD`，程序会报 “File open error” 并停住。要录到这之后，就得开着影片。运行时则没有这张图也会继续。

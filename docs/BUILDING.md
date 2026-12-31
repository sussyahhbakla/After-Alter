# 编译、运行和开发文档

给想自己编译 BAE、或者参与开发的人看。只想用 BAE 的话，回到[首页](../README.md)下载安装包就行。

## 开发文档

- [产品愿景与需求](VISION.md)
- [技术架构](ARCHITECTURE.md)
- [工作流拆分与分支](WORKSTREAMS.md)（每个分支的任务书在 [docs/workstreams/](workstreams/)）
- [给开发 Agent 的规则](../AGENTS.md)

## 准备

- 用 [rustup](https://rustup.rs) 安装 Rust。工具链版本固定在 `rust-toolchain.toml`（Rust 1.100，带 rustfmt、clippy 和 aarch64-apple-darwin / x86_64-pc-windows-msvc 两个目标），第一次运行 `cargo` 时会自动安装。
- macOS 12 及以上：安装 Xcode 命令行工具（`xcode-select --install`）。
- Windows 10 21H2 及以上 / Windows 11（x64）：安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」（MSVC 和 Windows SDK）。
- Linux（x86_64，带 Vulkan 的显卡驱动；X11 和 Wayland 都行）：Debian、Ubuntu 上 `sudo apt install libasound2-dev libxkbcommon-dev libwayland-dev libfontconfig1-dev pkg-config`。
  - 文件窗口：在 KDE 的 Wayland 桌面上、BAE 的窗口走 XWayland 时（默认）用系统的 `kdialog`；其他情况走 xdg-desktop-portal，打不开时再用 `kdialog`。都不用 GTK。
  - 读视频的 FFmpeg 库（8 或 9）按这个顺序找，用第一套完整的：`BAE_FFMPEG` 指定的、按需下载的解码组件（和 Windows 是同一批 FFmpeg 8.1）、程序旁边的 `ffmpeg/lib`（安装包自带）、系统里的。要支持新的大版本，先跑 `BAE_FFMPEG_INCLUDE=<它的头文件夹> cargo test -p bae-media --lib -- --ignored the_structures_are`，通过了再加进 `component/ffi.rs` 的 `MAJORS`。导出 H.264、HEVC、M4A、MP3 用系统的 `ffmpeg`，没装时开始渲染就会说明怎么装（`BAE_FFMPEG` 可以指定别的）；ProRes、Animation 和 AVI 由 BAE 自己写，不需要它。
  - HEIC、AVIF 照片用系统的 libheif，第一次打开这种照片时才加载，编译时不需要。声音走 PipeWire 或 PulseAudio，两个都没有时才用 ALSA。

## 常用命令

```sh
cargo run -p bae                         # 打开界面（工作区默认成员就是 bae，所以 cargo run 也可以）
cargo run -p bae -- --headless           # 不开窗口运行（批处理 / CI）
cargo run -p bae -- gpu-info             # 显卡、后端、特性和限制
cargo run -p bae -- gpu-info --json      # 同上，输出 JSON
cargo run -p bae -- --smoke-test 60      # 渲染 60 帧后退出（冒烟测试）
cargo run -p bae -- --version

cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all

cargo xtask size                         # release 构建 + 体积报告，并对照 tools/size-budget/budget.toml 检查
cargo xtask dist                         # 打包：macOS 生成 ad-hoc 签名的 BAE.app 和 DMG，Windows 生成 zip，Linux 生成 tar.gz（带安装脚本）
cargo xtask bench                        # 性能基准入口（criterion）
```

- `cargo xtask size`：M0 阶段应用本体（strip 后的 release 可执行文件）的预算是 15 MB（按 MiB 计，见 [技术架构](ARCHITECTURE.md) 第 11 节和 `tools/size-budget/budget.toml`），超出就失败。装了 cargo-bloat（`cargo install cargo-bloat`）时会附带按 crate 的体积分解。新增依赖的 PR 要写明这个命令给出的体积变化。
- `cargo xtask dist` 的产物在 `<target 目录>/dist/`。macOS 包组装好后用 ad-hoc 签名（`codesign --sign -`，必须在 macOS 上打包），并用 `codesign --verify --deep --strict` 校验；它没有经过公证，第一次打开要到“系统设置 ▸ 隐私与安全性”里点“仍要打开”。Windows 的 exe 没有签名。安装器、Developer ID 签名和公证以后再做。
- 包里有一张单子 `files.json`：每个文件是什么。发布的人打包加 `--official`，单子上才写着这是官方的，这样装上的 BAE 才会自己更新；没写的，或者后来有文件和单子对不上的，更新前先问用户，换掉时把原来的留着（`bae_update::Place::changed`）。`cargo xtask sign` 不签没有这一句的包。不用 `dist` 打包的程序，用 `cargo xtask list <文件夹> --official` 写这张单子，Mac 上要在签名之前。`cargo xtask list --check <包、文件夹或 BAE.app>` 看单子在不在、是不是官方的、每个文件对不对得上。Mac 的程序只认链接器给的编号（`LC_UUID`）：重新编过的认得出，直接改机器码、没有重新编的认不出。
- 试自动更新要用自己的假发布页和密钥：编译时设 `BAE_UPDATE_RELEASES`、`BAE_UPDATE_KEY`，打包加 `--for-trying-updates`。不加这个选项时，两个变量有一个设着，或者程序是带着它们编出来的，`dist` 就停下来：那样的包会从别的地方更新，不能给别人。
- Linux 包在最老的那台 GitHub Ubuntu（现在是 22.04）上编，换新系统编的包在老系统上打不开。`tools/linux/start_check.sh <包> <文件夹>` 照用户的做法装一遍、开窗口、开菜单、退出，不用屏幕和显卡；GitHub 上每次出 Linux 包都在三个版本的 Ubuntu 上各跑一遍（`.github/workflows/linux.yml`）。
- CachyOS、Arch 用的包（`sudo pacman -U <文件>` 安装）：`tools/linux/package.sh`，一条命令编译、打包、检查，结果在 `<target 目录>/package/`；配方在 `packaging/arch/`。在 Ubuntu 上也能跑，要装什么写在脚本开头。包的编号（`0.2.14.r<日期>.<时间>`，日期和时间是最后一次提交的）程序自己也说：`bae --version` 和「帮助 ▸ 关于 BAE…」。旁边的 `.debug` 文件要留着，看崩溃报告时用得上；每次构建各有一个，再次打包不会删掉以前的。
- Linux 上读写视频的测试平时不跑（要先装解码组件和 `ffmpeg`）：`BAE_HOME=<文件夹> cargo test -p bae-media --lib -- --ignored the_component_is_downloaded`，再用同一个 `BAE_HOME` 跑 `cargo test -p bae-media --features movie-tests`。
- Linux 上的声音输出用 `tools/linux/sound.sh` 试：它起一个自己的 PipeWire，有两个没人听的输出，不用声卡，也不动用户的；后面写命令，就在里面运行那个命令。
- 发布前签名：`cargo xtask sign <这次的包>… --from <放着前几版包的文件夹>`。每个包旁边生成 `.sig`；前几版里的每一版再生成一个差分包（`BAE-0.2.8-from-0.2.7-….zip`，约为整包的十分之一），当场拼一遍、和整包逐个文件比过才算数。`.sig` 和差分包都要一起传到发布页，再照原名搬到 rimlight.studio 的 `bae/releases/download/v<版本>/`，最后把那里的 `bae/releases/latest`（一个只写版本号的文本）改成新版本；没传差分包也能更新，只是下载整包。DMG 要在 macOS 上做，zip 在哪里都行。带前三版就够，更旧的会自己下整包。
- 运行 `cargo xtask help` 查看全部参数。

## 环境变量

| 变量 | 作用 |
|---|---|
| `BAE_LOG` | 日志过滤，例如 `info,bae_gpu=debug`。命令行 `--log` 优先于它；都没设置时再看 `RUST_LOG`。发布版最细到 `debug`，查看 `trace` 记录需用开发版 |
| `BAE_LOG=info,bae::pace=debug` | 查“播放卡在第几帧”：每个迟到的帧一行（第几帧、时间码、隔了多少毫秒、画了多久、等素材多久、窗口最长多久没刷新），停止播放时一行列出全部间隔 |
| `BAE_HOME` | 把配置、数据、缓存、日志、插件目录都放到这一个目录下（便携模式、测试） |
| `BAE_GPU_BACKEND` | 指定图形后端：`metal`、`dx12` 或 `vulkan`（`vulkan` 需要用 `--features bae-gpu/vulkan` 构建） |
| `BAE_GPU_ADAPTER` | 只用名字里包含这段文字的显卡（不区分大小写）；两张同名的，写插在哪里（`0000:02:00.0`，`bae gpu-info` 列出来的那种）；`software` 表示软件光栅器（WARP 等） |
| `BAE_GPU_POWER` | 显卡偏好：`high`（独显，默认）或 `low`（集显） |
| `BAE_GPU_VALIDATION` | `1` 打开、`0` 关闭图形 API 校验层（Metal 校验层 / D3D12 调试层）；debug 构建默认打开 |
| `BAE_GPU_MEMORY` | 把显卡当成只有这么多显存（MiB），用来在大显卡上试小显卡，比如 `2007` 就像 MX150（Windows 和 Linux）。只会当小，不会当大；不到 3.5 GB 时走小显卡的做法（`bae_gpu::small_card`；Linux 上要加 `BAE_GPU_LEND=1`） |
| `BAE_GPU_LEND` | 只用于 Linux：`1` 让显卡上放不下的贴图放到电脑内存里（慢，但有画面），小显卡走 Windows 上那种小显卡的做法。还没在真显卡上看过，所以默认关：放不下的那一帧报错，错误里写着谁占了显存 |
| `BAE_LOG=info,bae::gpu_memory=debug` | 每两秒列一次显存用在哪（按贴图和缓冲的名字归类，Windows 和 Linux），和 BAE 的上限、额度、借了多少电脑内存。没有显卡、或者想看别的显卡上会怎样：Linux 上用 `tools/linux/pretend_card` |
| `BAE_FRAME_MEMORY` | 一帧的图层图最多占多少显存（MiB），超过就分批合成；`off`：从不分批。不设时：显存和系统共用的机器是显存限额的八分之一、最多 512 MiB，独立显卡是限额的八分之一。用来对比速度和排查问题 |
| `BAE_GPU_EDGES` | 图层边上的取样：`load` 逐格读，`filter` 用显卡自己的取样。不设时软件光栅器逐格读，真显卡用自己的取样；这个变量用来在同一台机器上比较两种 |
| `BAE_GPU_SIDE` | 一张图一边最多多少像素。Mac 的显卡能到 32768，Windows 上是 16384；设成 `16384`，在 Mac 上就能看到 Windows 上的结果 |
| `BAE_WARM_EFFECTS` | `0`：启动后不预先编译全部效果，用到哪个才编译哪个。给没有显卡、由处理器画图的测试机用：在那里预先编译全部效果，每次启动要花一分钟、多占约 2 GB 内存 |
| `BAE_NATIVE_FLOATING` | `0`：浮动面板画在主窗口里；`1`：是独立的系统窗口。比“首选项 ▸ 外观”里的开关优先。见 [崩溃修复与安全模式](user/crash-recovery.md#浮动面板窗口出问题时) |
| `BAE_DISPLAY` | Linux 上用哪种窗口系统：`x11`（在 Wayland 桌面上就是 XWayland）、`wayland`，或 `auto`（默认：先 X11，没有再用 Wayland）。比“首选项 ▸ 外观 ▸ 窗口系统”优先；指定的那种没有时用另一种，日志里有一行说明 |

## 日志和崩溃报告

每次运行在用户日志目录里写一个 `bae-<UTC 时间>-<进程号>.log`，崩溃报告在它下面的崩溃目录：

- macOS：`~/Library/Logs/BAE/`，崩溃报告在 `~/Library/Logs/BAE/Crashes/`
- Windows：`%LOCALAPPDATA%\BAE\Logs\`，崩溃报告在 `%LOCALAPPDATA%\BAE\Logs\Crashes\`
- Linux：`$XDG_STATE_HOME/bae/logs/`（默认 `~/.local/state/bae/logs/`），崩溃报告在它里面的 `crashes/`
- 设置了 `BAE_HOME` 时：`<BAE_HOME>/logs/` 和 `<BAE_HOME>/logs/crashes/`

完整的目录表（配置、缓存、插件目录等）见 `crates/bae-platform/src/dirs.rs`。

## 构建配置

- debug 构建里所有第三方依赖按 `opt-level = 2` 优化（根 `Cargo.toml` 的 `[profile.dev.package."*"]`），工作区自己的 crate 不优化、带行号信息。第一次构建慢一些，但 wgpu / egui / vello 在 debug 下也够流畅，日常开发用 debug 构建即可。
- release 构建用 fat LTO、`codegen-units = 1` 并去掉符号，构建时间较长，主要给 `cargo xtask size` / `dist` 和性能测试用。

## 相关文档

- [依赖版本规范](spec/dependencies.md)：每个依赖为什么是这个版本、开了哪些 feature、怎么升级，以及「只有一个 wgpu」的约束。
- [应用外壳](spec/app-shell.md)：`apps/bae` 的启动流程、窗口和事件循环、模块注册。

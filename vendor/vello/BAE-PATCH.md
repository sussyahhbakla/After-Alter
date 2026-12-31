# vendor/vello：为什么有这份拷贝

这里是 crates.io 上的 vello 0.12.0，通过根 `Cargo.toml` 的 `[patch.crates-io]` 替换掉注册表里的 vello。许可证（MIT 或 Apache-2.0）见同目录的 `LICENSE-MIT` 和 `LICENSE-APACHE`。拷了 `src/`、`Cargo.toml`、`Cargo.toml.orig`、`README.md` 和两份许可证，都是原样。

## 改了什么，为什么

三处，都有 `BAE patch` 注释：

1. `src/shaders.rs` 的一行：`vello_shaders::SHADERS` 换成 `vello_shaders::shaders()`。`vendor/vello_shaders` 把着色器文本压缩后放进可执行文件，第一次用时解开，所以不能再是常量（见那边 `BAE-PATCH.md` 的第 6 处）。vello 按值取常量里的文本，不改它就只能把 155 KB 文本原样放进程序。
2. `src/scene.rs`（2026-12-31）：画字体里的彩色字形和位图时，原版对字体数据用了好几处 `unwrap()`，发布版 panic 就直接退出，所以一个损坏的字体会让整个程序关掉。现在损坏的字形不画，记一条日志，其余照画：
   - 位图先看尺寸（`bitmap_size`，边长最多 4096），再分配内存；PNG 解码失败、数据比尺寸少、尺寸相乘溢出都跳过这个字形。
   - COLR：没有 `CPAL`、调色板里没有颜色记录、画到一半出错、透明度是负数（调试版会 panic）都不再 panic。出错时把已经打开的图层数清楚（`open_layers`）并全部关上，否则后面的内容会画进错的图层。
   - `push_clip_glyph` 找不到轮廓时原来不压入裁剪层，而 skrifa 之后照样调用 `pop_clip`，层数对不上（调试版减法溢出）；现在压入一个空的裁剪层，里面什么也看不见。
3. `src/scene.rs`（2026-12-31）：COLR 第 1 版字形的两个画法错误。字形自带裁剪框（`ClipBox`）时，原版用字体单位的框当屏幕像素去填色，字形不在画面左上角就看不见；现在先把框换算到屏幕像素。扇形渐变的角度上下颠倒（上游 vello#1221），现在绕中心翻转画笔（`brush_flip`）。`crates/bae-text/src/picture/colors.rs` 是给 `vello_cpu` 用的同一套画法，两边要一致。

## 以后升级 Vello 怎么办

把新版本从 `~/.cargo/registry/src/*/vello-<版本>` 拷过来替换本目录（同样的文件），重做上面三处（第 2、3 处先看上游是否已经改好），保留本文件；`vendor/vello_shaders` 要一起换到对应的版本。跑 `cargo test -p bae-vector`：任何一段文本取错了，建管线就会失败。第 2 处跑 `cargo test -p bae-text --test damaged`，第 3 处跑 `cargo test -p bae-text --test emoji`。

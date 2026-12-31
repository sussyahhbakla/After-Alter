# vendor/epaint：为什么有这份拷贝

表达式编辑器通过 `LayoutJob::tab_stop_spaces` 指定制表位的空格数。字形排版使用该间距计算下一个制表位，光标、选择和缩进线共用同一组位置。其他文本沿用字体的制表宽度。

这里是 crates.io 上的 epaint 0.36.2（egui 提交 `49682f8b`），通过根 `Cargo.toml` 的 `[patch.crates-io]` 替换掉注册表里的 epaint。egui、egui-wgpu、egui-winit 等其余 egui crate 仍然从 crates.io 来。

## 为什么

egui 0.36.2 的 epaint 用 skrifa 0.44 + harfrust 0.12（+ read-fonts 0.41），vello 0.12 和 parley 0.13 用 skrifa 0.49 + harfrust 0.15（+ read-fonts 0.46）。两套字体栈同时链接进 `bae`，Windows 上 cargo-bloat 里 skrifa + harfrust + read_fonts 合计超过 1.8 MiB，其中一套是纯重复。

几条路的比较（2026-11-20）：

| 做法 | 结果 |
|---|---|
| 升级 egui 到 0.37.0（egui_dock 0.22 已支持） | 不解决：epaint 0.37.0 仍是 skrifa 0.44 / harfrust 0.12，还会多一份 vello_cpu 0.2 |
| vello 降到 0.11、parley/fontique 降到 0.12（它们用 skrifa 0.44） | 能统一，但丢掉 vello 0.12 修的 DX12 + FXC 多路径 GPU 挂起（vello#1992），以及 parley 0.13 的一批排版修复（空文本光标、正 descent 字体、`slnt` 斜体方向、`trak` 字距），bae-text 还要改 API。不可取 |
| 本补丁：把 egui 上游已合并的字体依赖升级（emilk/egui#8874，提交 `1a591f8e`）回移到 0.36.2 | 统一到 vello/parley 那一套，改动只有 epaint 文字排版里调用 harfrust 的几十行，egui 公开 API 不变 |

## 改了什么

和 crates.io 原版的差别只有：

- `Cargo.toml`：harfrust `0.12.0` → `0.15.0`，skrifa `0.44.0` → `0.49.0`；去掉 bench 目标和 dev-dependencies（没拷 `benches/`），`publish = false`。
- `Cargo.toml`：vello_cpu 去掉 `f32_pipeline`（2026-12-28）。它有两套画法，8 位的和浮点的，只有明说要 `RenderMode::OptimizeQuality` 才用浮点的那套；epaint 和 BAE 都用默认的 8 位那套，画出来的字一点不变。浮点那套按三种处理器各编一份，在 Windows 上占约 0.23 MiB，从来没跑过。升级 egui 时照样去掉。
- `src/text/font.rs`、`src/text/fonts.rs`、`src/text/text_layout.rs`：harfrust 0.15 的 API（`ShaperData` → `harfrust::Font`，`UnicodeBuffer`/`GlyphBuffer` → `Buffer`，`harfrust::shape`），逐行对应上游 `1a591f8e` 里同名函数的改动。

- `src/text/font.rs` 的 `invisible_char`（另一处 BAE 自己的改动，2026-11-21）：把 Unicode 其余的 Default_Ignorable_Code_Point 字符（变体选择符 U+FE00–FE0F、软连字符、组合字形连接符、韩文填充符、标签字符等）也当作不可见的零宽字符。界面改用系统字体后，系统字体大多没有这些字符，单独出现的 U+FE0F（比如名字开头）会画成缺字方块；原来 egui 的 Noto Emoji 字体映射了它，所以以前看不出来。同一处改动里，`src/text/text_layout.rs` 的 `layout_shaped_run` 也加了一个判断：如果一个字符簇里全是这些不可见字符，就只放一个零宽、不画的字形，不用字体给出的字形。原因是 Windows 上有字体把 U+FE0F 映射成可见字形，harfrust 排版时会保留它，只改 `invisible_char` 不够（Windows CI 上开头的 U+FE0F 仍然画了出来）。macOS 的 LastResort 字体能在本机复现这个情况。测试见 `apps/bae/src/ui_text.rs` 的 `invisible_characters_draw_nothing` 和 `invisible_characters_draw_nothing_when_a_font_maps_them`。升级 egui 时先看上游是否已经处理（egui#336），没有的话把这两处带过去。

- `src/text/pictures.rs`（新文件），以及 `src/text/mod.rs`、`src/text/font.rs`、`src/text/text_layout.rs`、`src/tessellator.rs` 里标着 `BAE:` 的几处（2026-12-31，只有 Linux 用到）：画彩色表情符号。Linux 的表情字体（Noto Color Emoji）里只有图片，没有轮廓，而 epaint 只画轮廓，所以图层名、文件名里的表情什么也看不见；macOS 和 Windows 的界面字体里有一部分表情的黑白字形，不受影响。epaint 不认识图片格式，这里也不给它加依赖：它只问外面哪些字要画成图片（`wanted`）、某个字形是不是图片（`has`）、在给定的字号下是哪些像素（`draw`）。回答的是 `crates/bae-ui-motion/src/emoji_linux.rs`，用的是 bae-text 画文字图层的同一套代码。没有调用 `pictures::set` 时（macOS、Windows）和以前完全一样。图片不染成文字的颜色，但和文字一样透明：排版时它的顶点带着文字的颜色，之后对文字颜色做的一切（选中、鼠标经过、禁用时变淡）对它同样有效；到 `tessellate_text` 生成屏幕上的三角形时，才按 `RowVisuals::pictures` 记下的顶点换成同样透明度的专用白色 `pictures::white`。bae-ui 的 `apply_appearance` 用 `pictures::is_white` 认出它，会跳过。升级 egui 时先看上游是否已经支持彩色字形，没有的话把这几处带过去。测试见 `apps/bae/src/ui_text.rs` 的 `emoji_are_pictures`。

- `src/text/characters.rs`（新文件），以及 `src/text/mod.rs`、`src/text/text_layout_types.rs` 里标着 `BAE:` 的几处（2026-12-31）：光标按读者眼里的一个字符移动。原来的 `cursor_left_one_character`、`cursor_right_one_character` 按码位走，而旗帜、家庭、带变体选择符的心形表情，以及带附加符号的字母，都由几个码位组成：要按两三次方向键才能越过一个表情，点在表情的右半边时光标会落在它中间，再打字就把它拆开了。egui 的退格键也按码位删除，但 egui 不在 `vendor` 里，所以由名称栏用的 `bae_ui::Characters` 和文字工具的 `EditBuffer` 自己调用 `characters::typed_before`。升级 egui 时先看上游是否已经按字素簇处理。测试见 `crates/bae-ui/src/characters.rs`。

`git log -p -- vendor/epaint` 能看到：第一个提交是原样拷贝，第二个提交是回移的差异，之后是上面这几处改动。

## 验证

用同一组字符串（中英混排、PingFang/SF、emoji、连字、可变字体 `wght`、自动换行，1x 和 2x）分别跑原版和补丁版 epaint：

- 每个字形的位置、advance、UV 完全一致；字形图集像素哈希一致。
- 不缓存的排版耗时：原版平均 0.58 ms/轮，补丁版 0.51 ms/轮（50 个排版任务，Apple M4），没有变慢。

## 什么时候删

egui 组升级到包含 #8874 的版本（预计 egui 0.38，且 egui_dock 跟上）时，删掉 `vendor/epaint` 和根 `Cargo.toml` 里的 `[patch.crates-io]`/`exclude` 两处。在那之前不要在这里做别的修改（上面不可见字符、表情符号和光标三处除外）；需要改 epaint 行为的，先提到上游。

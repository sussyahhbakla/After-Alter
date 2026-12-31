# AE 的设置存在哪，BAE 怎么读

“从 After Effects 导入”用的对照表。对着 AE 26.2.1（macOS，中文界面）量的：在 AE 的首选项窗口里改一项、存一次、比一次文件；下拉框反过来，把键设成 0、1、2……再看窗口里显示哪个。Windows 版看过 26.0 中文版的真文件，写法一样。只读 AE 的文件，从不写。

读文件的代码在 `crates/bae-prefs/src/ae.rs`（值怎么换算）、`crates/bae-host/src/ae_prefs.rs`（文件在哪）、`crates/bae-ui-motion/src/catalog/shortcuts.rs`（快捷键）。每一项的 AE 键名写在首选项的数据里（`docs/reference/ae/ui/preferences-dialog.json` 的 `preferencesKey`），改了要重新生成 `crates/bae-prefs/src/pages.rs`。

## 文件

| 系统 | 首选项 | 快捷键 | 工作区 | 用户脚本 |
| --- | --- | --- | --- | --- |
| macOS | `~/Library/Preferences/Adobe/After Effects/<版本>/` | 里面的 `aeks/` | 里面的“修改后的工作区”“原始用户工作区”（文件夹名跟着语言走） | 里面的 `Scripts/` |
| Windows | `%APPDATA%\Adobe\After Effects\<版本>\` | 同上 | 同上 | 同上 |

首选项分成八个文本文件，名字跟着 AE 的语言走：英文版是 `Adobe After Effects 26.2 Prefs.txt`，中文版是 `Adobe After Effects 26.2 设置.txt`；其余的在后面加 `-indep-general`、`-indep-composition`、`-indep-output`、`-indep-render`、`-text`、`-paint`、`-effects`。另有 `Adobe After Effects 26.2 MC Prefs`（XML，没有扩展名），是和 Premiere 共用的那部分。媒体缓存的位置不在文件里：macOS 在 `com.Adobe.Common 26.0`，Windows 在注册表 `HKCU\Software\Adobe\Common 26.0`。

- 一行一个键：`"键" = 值`，`["区"]` 开头是一个区，行尾 macOS 是 CR，Windows 是 CRLF。Windows 的路径里是单个反斜杠（`"D:\Temp\AECache"`）。
- 一行太长时，在末尾加一个反斜杠，接着写在下一行，下一行前面有两个制表符。
- 值由两种写法接起来：引号里是 ASCII，引号外是十六进制的字节。`"After Effects "E7BB8FE585B8` 是“After Effects 经典”，`01` 是一个字节 1，`FFB5"88"` 是四个字节 FF B5 38 38。引号自己写成 `22`。
- 大多数在首选项窗口按“确定”后只在内存里，AE 退出（或脚本 `app.preferences.saveToDisk()`）才写进文件。所以 AE 开着时读到的是上次存下来的。`MC Prefs` 和媒体缓存的位置一按确定就写。
- 每个版本的 AE 一个文件夹。

## 首选项

BAE 有、AE 也存了的，一共 200 项（标签的 32 项颜色和名字、表达式编辑器的 14 项颜色各并成一行）。下面没写“不搬”的都能搬，每一条在导入前都列出来，能单独勾。

**默认只勾用户在 AE 里改过的。**AE 把每一项都写进文件，改没改过看不出来，所以和 AE 的出厂值比：一样就不勾，写明“AE 的默认值，你没改过”。出厂值是把这些键从文件里拿掉、让 AE 26.2.1 自己重新写一遍量到的。和 BAE 的默认值不一样的只有这几项，其余都相同：

| 设置 | AE 出厂 | BAE 默认 |
| --- | --- | --- |
| 打开项目时保留当前工作区 | 关 | 开 |
| 自动保存间隔 | 20 分钟 | 5 分钟 |
| 最大项目版本 | 5 | 3 |
| 显示引导标记 | 开 | 关 |
| 最大磁盘缓存大小 | 缓存所在那块盘的十分之一 | 剩余空间的十分之一 |
| 撤销次数 | 99 | 1000 |

从别的电脑拷来的文件夹里，磁盘缓存大小不勾；路径要在这台电脑上存在才勾。

### 启动和修复

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 启用主屏幕 | `General Section` ▸ `Show Welcome Screen` | `01` / `1` 开，`00` / `0` 关 |
| 显示每日提示 | `General Section` ▸ `Show Tip of the Day` | `01` / `1` 开，`00` / `0` 关 |
| 显示系统兼容性问题 | — | AE 重启后记得住，但不在这些文件里；是 AE 查 AE 自己的，和 BAE 无关，不搬 |

### 项目

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 打开项目时保留当前工作区 | `Main Pref Section v2` ▸ `Maintain current workspace when opening projects` | `01` / `1` 开，`00` / `0` 关 |
| 与 After Effects 链接的 Dynamic Link 将项目文件名与最大编号结合使用 | `Main Pref Section v2` ▸ `DynamicLink Server Follows Project Versions` | `01` / `1` 开，`00` / `0` 关；BAE 里还不起作用 |
| 新建项目加载模板 | `Template Project` ▸ `Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 项目模板 | `Template Project` ▸ `Location` | 路径；空的不搬 |
| 新建项目纯色文件夹 | `Template Project` ▸ `New Project Solids Folder` | 文字；AE 的默认名不搬（BAE 的默认名跟着界面语言走） |
| 自动保存 | `Auto Save` ▸ `Enable Auto Save3` | `01` / `1` 开，`00` / `0` 关 |
| 保存间隔（分钟） | `Auto Save` ▸ `Auto Save Interval` | 数字 |
| 启动渲染队列时保存 | `Auto Save` ▸ `Enable Auto Save RQ2` | `01` / `1` 开，`00` / `0` 关 |
| 最大项目版本 | `Auto Save` ▸ `Auto Save Max Project Vers` | 数字 |
| 自动保存位置 | `Auto Save` ▸ `Save To Custom Location` | `1` 自定义位置，`0` 项目旁边 |
| 自定义自动保存路径 | `Auto Save` ▸ `Auto Save Folder` | 路径；只在“自定义位置”打开时搬 |

### 合成

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 在新形状图层上居中放置锚点 | `General Section` ▸ `Shape Layer Center Anchor Point` | `01` / `1` 开，`00` / `0` 关 |
| 在合成开始时创建图层 | `General Section` ▸ `Create New Layers At Time Zero` | `01` / `1` 开，`00` / `0` 关 |
| 在原始图层上创建拆分图层 | `Split Layer` ▸ `Grow Layer Stack Upwards` | `01` / `1` 开，`00` / `0` 关 |
| 默认的空间插值为线性 | `Main Pref Section v2` ▸ `Pref_DEFAULT_SP_INTERP_LIN` | `01` / `1` 开，`00` / `0` 关 |
| 分隔尺寸的默认位置属性 | `General Section` ▸ `Always Separate Dimensions` | `01` / `1` 开，`00` / `0` 关 |
| 钢笔工具快捷方式在钢笔和蒙版羽化工具之间切换 | `Tool Palette Settings v4` ▸ `Pen Shortcut Cycles All Tools` | 反的：`0` 是勾上 |
| 在编辑蒙版时保持固定的顶点和羽化点数 | `Main Pref Section v2` ▸ `Pref_USE_SMART_MASK` | `01` / `1` 开，`00` / `0` 关 |
| 显示预合成中图层的定界框 | `Bounding Box` ▸ `Show Sub Layers v2` | `01` / `1` 开，`00` / `0` 关 |
| 开关影响嵌套的合成 | `Main Pref Section v2` ▸ `Pref_SET_QUAL_RECURSIVELY` | AE 分成两个键（还有 `Pref_SET_RES_RECURSIVELY`），一起变 |
| 同步所有相关项目的时间 | `General Section` ▸ `Synchronize Time` | `01` / `1` 开，`00` / `0` 关 |
| 使用系统快捷键 | `Main Pref Section v2` ▸ `Pref_USE_STD_SYSTEM_SHORTCUTS_v2` | `1` 开；只有 macOS |
| 在素材图层上打开 | `Main Pref Section v2` ▸ `Footage layers open layer panel` | `1` 图层面板，`0` 源素材面板 |
| 在复合图层上打开 | `Main Pref Section v2` ▸ `Comp layers open layer panel` | `1` 图层面板，`0` 源合成面板 |
| 使用绘图、Roto 笔刷和调整边缘工具双击时将打开“图层”面板 | `Main Pref Section v2` ▸ `Adapt layer-opening behavor to tool` | `01` / `1` 开，`00` / `0` 关 |
| 合成图层的初始长度 | `Main Pref Section v2` ▸ `Pref_DEFAULT_SYNTHETIC_OUT_POINT v2` | `0/0` 合成的长度，`5/1` 是 5 秒（分数，单位秒） |
| 指定时间码 | `Main Pref Section v2` ▸ `Pref_DEFAULT_SYNTHETIC_OUT_POINT v2` | 同上 |

### 预览

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 自适应分辨率 | `Realtime Update Preference Section` ▸ `Minimum Adaptive Resolution Limit` | 最低分辨率的分母 n（1 到 16），滑块位置是 16 − n |
| 3D 渲染器可降低 | `Realtime Update Preference Section` ▸ `Adaptive Resolution Renderer Behavior` | 从 0 数的第几个选项 |
| 缩放质量 | `Item Window Settings` ▸ `Viewer Odd Zoom Quality v2 ( 0=low, 1=high except for cached preview, 2=high )` | 从 0 数的第几个选项 |
| 色彩管理品质 | `Item Window Settings` ▸ `Viewer Odd Color Management Quality (0=low, 1=high except for cached preview, 2=high)` | 从 0 数的第几个选项；BAE 里还不起作用 |
| 自动启用帧混合和运动模糊渲染 | `Audio Settings Preference Section` ▸ `Link Blend and Blur of Layers and Composition` | `01` / `1` 开，`00` / `0` 关 |
| 非实时预览时将音频静音 | `Audio Settings Preference Section` ▸ `Mute Audio When Preview Not Realtime v2` | `01` / `1` 开，`00` / `0` 关 |
| 缓存开始前的空闲延迟 | `Speculative Preview Preference Section` ▸ `Idle Delay Before Caching Starts` | 毫秒；BAE 是秒 |
| 缓存帧 | `Speculative Preview Preference Section` ▸ `Caching Behavior` | 从 0 数的第几个选项 |
| 缓存范围 | `Speculative Preview Preference Section` ▸ `Cache Range` | 从 0 数的第几个选项 |
| 放大类型 | `Magnification` ▸ `Magnification Using Legacy` | `01` 旧版，`00` 平滑 |
| 放大行为 | `Magnification` ▸ `Magnification Behavior (0=Centered, 1=Follow Cursor) (default=1)` | `00` 居中，`01` 跟随光标 |
| 触控板滚动 | `Magnification` ▸ `Magnification Scrolling (0=Zooms, 1=Pans) (default=1)` | `00` 缩放，`01` 平移 |
| 空闲时缓存帧 | `Speculative Preview Preference Section` ▸ `Cache Frames When Idle` | `01` / `1` 开，`00` / `0` 关 |

### 外观

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 路径点和手柄大小 | `General Section` ▸ `Path Point and Handle Radius (pixels)` | 数字 |
| 硬件加速合成、图层和素材面板 | `Hardware Accelerated Viewer 2` ▸ `Enabled` | `01` / `1` 开，`00` / `0` 关；BAE 里还不起作用 |
| 使用系统拾色器 | `Main Pref Section v2` ▸ `Use Adobe Color Picker` | 反的：`1` 是用 Adobe 拾色器 |
| 在信息面板和流程图中显示渲染进度 | `Main Pref Section v2` ▸ `Pref_SHOW_INFO_FLOATER_PROGRESS` | `01` / `1` 开，`00` / `0` 关 |
| 在项目面板中禁用缩览图 | `Main Pref Section v2` ▸ `Pref_RENDER_THUMBNAILS` | 反的：`1` 是显示缩览图 |
| 在时间轴面板中同时显示时间码和帧 | `Prefs.Display` ▸ `Show Alternate Time Display` | `01` / `1` 开，`00` / `0` 关 |
| 显示工具提示 | `Main Pref Section v2` ▸ `Pref_TOOL_TIPS` | `01` / `1` 开，`00` / `0` 关 |
| 显示引导标记 | `Coachmarks Settings` ▸ `Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 颜色主题 | `Main Pref Section v2` ▸ `User Interface Brightness (4) [0.0..1.0]` | 亮度：0 或 0.079 最暗，0.349 深色，0.8 灯光 |
| 无障碍色彩对比度 | `Main Pref Section v2` ▸ `Use Accessible Contrast` | `01` / `1` 开，`00` / `0` 关 |
| 循环蒙版颜色（使用标签颜色） | `Mask Colors` ▸ `Cycle Mask Label Colors` | `01` / `1` 开，`00` / `0` 关 |
| 为蒙版路径使用对比度颜色 | `Mask Colors` ▸ `Use Contrasting Color For Mask Path Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 使用渐变色 | `Main Pref Section v2` ▸ `Enable Gradients` | `01` / `1` 开，`00` / `0` 关 |
| 运动路径 | `Main Pref Section v2` ▸ `Pref_COMP_PATH_DISPLAY_PRE` | 和下面两项是同一对键（还有 `Pref_COMP_PATH_DISPLAY_POST`）：`0/0` 没有，`-1/0` 所有关键帧，`n/0` 按关键帧数，`a/b` 按时间 |
| 最大关键帧数 | `Main Pref Section v2` ▸ `Pref_COMP_PATH_DISPLAY_PRE` | `2/0` 是 5 个：前后各 2 个，加上当前这个 |
| 运动路径时长 | `Main Pref Section v2` ▸ `Pref_COMP_PATH_DISPLAY_PRE` | 前、后各 a/b 秒，合起来是窗口里的时长 |

### 网格和参考线

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 网格颜色 | `Main Pref Section v2` ▸ `Pref_GRID_COLOR` | `0xffRRGGBB` |
| 网格样式 | `Main Pref Section v2` ▸ `Pref_GRID_STYLE` | 从 0 数的第几个选项 |
| 网格线间隔 | `Main Pref Section v2` ▸ `Pref_GRID_PIX_PER_DIV` | 数字 |
| 次分隔线 | `Main Pref Section v2` ▸ `Pref_GRID_SUB_PER_DIV` | 数字 |
| 对称网格：水平 | `Main Pref Section v2` ▸ `Pref_ANIMGRID_CELLS_HORIZ` | 数字 |
| 对称网格：垂直 | `Main Pref Section v2` ▸ `Pref_ANIMGRID_CELLS_VERT v2` | 数字 |
| 参考线颜色 | `Main Pref Section v2` ▸ `Pref_GUIDE_COLOR` | `0xffRRGGBB` |
| 参考线样式 | `Main Pref Section v2` ▸ `Pref_GUIDE_STYLE` | 从 0 数的第几个选项 |
| 动作安全 | `Grids And Guides v2` ▸ `Action Safe Margin % (0-100)` | 数字 |
| 字幕安全 | `Grids And Guides v2` ▸ `Title Safe Margin % (0-100)` | 数字 |
| 中心剪切动作安全 | `Grids And Guides v2` ▸ `4:3 Action Safe Margin % (0-100)` | 数字 |
| 中心剪切字幕安全 | `Grids And Guides v2` ▸ `4:3 Title Safe Margin % (0-100)` | 数字 |
| 网格大小 | `General Section` ▸ `Transparency Grid Size` | 从 0 数的第几个选项 |
| 网格颜色 | `Main Pref Section v2` ▸ `Pref_TRANSPARENCY_GRID_COLOR_POPUP_INDEX` | 菜单里第几行，分隔线也算：0 自定义，2 灯光，3 中，4 深色，6 红，7 橙，8 绿，9 蓝，10 紫 |
| 棋盘格色 1 | `Main Pref Section v2` ▸ `Pref_TRANSPARENCY_GRID_COLOR1` | `0xffRRGGBB` |
| 棋盘格色 2 | `Main Pref Section v2` ▸ `Pref_TRANSPARENCY_GRID_COLOR2 v2` | `0xffRRGGBB` |

### 标签

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 合成 | `Label Preference Indices Section 5` ▸ `Comp Label Index 2` | 标签的编号，0 是无 |
| 视频 | `Label Preference Indices Section 5` ▸ `Video Label Index 2` | 标签的编号，0 是无 |
| 音频 | `Label Preference Indices Section 5` ▸ `Audio Label Index 2` | 标签的编号，0 是无 |
| 静止图像 | `Label Preference Indices Section 5` ▸ `Still Label Index 2` | 标签的编号，0 是无 |
| 文件夹 | `Label Preference Indices Section 5` ▸ `Folder Label Index 2` | 标签的编号，0 是无 |
| 空对象 | `Label Preference Indices Section 5` ▸ `Null Label Index` | 标签的编号，0 是无 |
| 3D 模型 | `Label Preference Indices Section 5` ▸ `3D Model Label Index` | 标签的编号，0 是无 |
| 注释 | `Label Preference Indices Section 5` ▸ `Comment Label Index` | 标签的编号，0 是无 |
| 纯色 | `Label Preference Indices Section 5` ▸ `Solid Label Index 2` | 标签的编号，0 是无 |
| 摄像机 | `Label Preference Indices Section 5` ▸ `Camera Label Index 2` | 标签的编号，0 是无 |
| 灯光 | `Label Preference Indices Section 5` ▸ `Light Label Index 2` | 标签的编号，0 是无 |
| 形状 | `Label Preference Indices Section 5` ▸ `Shape Label Index 2` | 标签的编号，0 是无 |
| 调整 | `Label Preference Indices Section 5` ▸ `Adjustment Label Index 2` | 标签的编号，0 是无 |
| 文本 | `Label Preference Indices Section 5` ▸ `Text Label Index` | 标签的编号，0 是无 |
| 其他 3D | `Label Preference Indices Section 5` ▸ `Materials Label Index` | 标签的编号，0 是无 |
| 片段 | `Label Preference Indices Section 5` ▸ `Segmentation Label Index` | 标签的编号，0 是无 |
| 标签颜色 1 到 16 | `Label Preference Color Section 5` ▸ `Label Color ID 2 # 1` … `16` | 4 个字节：FF、红、绿、蓝 |
| 标签名字 1 到 16 | `Label Preference Text Section 7` ▸ `Label Text ID 2 # 1` … `16` | UTF-8 文字；AE 的默认名不搬。旧版 AE 在 `Section 5`，是系统编码（中文是 GBK） |

### 类型

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 预览大小 | `General Section` ▸ `Font Panel Preview Size` | 0 小，1 中，2 大，3 特大 |
| 要显示的近期字体数量 | `General Section` ▸ `Font Panel MRU Size` | 从 0 数的第几个选项 |
| 打开项目时，不要提醒我缺失字体。 | `General Section` ▸ `Hide Missing Font Dialog` | `01` / `1` 开，`00` / `0` 关 |
| 以英文显示字体名称 | `Text and Fonts` ▸ `Show English Font Names` | `01` / `1` 开，`00` / `0` 关 |

### 导入

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 不确定的媒体 NTSC | `Import Options Preference Section` ▸ `Import Options Default NTSC Dropframe` | `01` 丢帧，`00` 无丢帧 |
| 将未标记的 Alpha 解释为 | `Import Options Preference Section` ▸ `Import Options Default Unlabeled Alpha` | 菜单里第几行，分隔线也算：1 询问，3 猜测，5 忽略，6 直接，7 黑底预乘，8 白底预乘 |
| 通过拖动将多个项目导入为 | `Import Options Preference Section` ▸ `Import Options Default Import Type` | 1 素材，2 合成，3 合成（保持图层大小） |
| 有关替换的素材解释 | `Import Options Preference Section` ▸ `Footage Interpretation On Replace` | `00` 重置，`01` 记住 |
| 静止素材的初始长度 | `Main Pref Section v2` ▸ `Pref_DEFAULT_STILL_OUT_POINT v2` | `0/0` 合成的长度，`5/1` 是 5 秒 |
| 静止素材时长 | `Main Pref Section v2` ▸ `Pref_DEFAULT_STILL_OUT_POINT v2` | 同上 |
| 每秒帧数 | `Import Options Preference Section` ▸ `Import Options Default Sequence FPS` | 数字 |
| 报告缺失帧 | `Import Options Preference Section` ▸ `Report Missing Frames From Sequences` | `01` / `1` 开，`00` / `0` 关 |
| 验证各个帧（较慢） | `Import Options Preference Section` ▸ `Import Options Verify Individual Sequence Files` | `01` / `1` 开，`00` / `0` 关 |
| 启用硬件加速解码（需要重新启动） | `MC Prefs` 文件：`Project.Prefs.EnablehHWAcceleratedDecode` | `true` / `false`，一按确定就写 |
| 自动重新加载 | `Auto Reload Footage On Application Focus` ▸ `Enabled` | 两个键：`Enabled` 为 `00` 是关；开着时 `Image Sequence Footage` 为 `01` 是所有素材，`00` 是非序列素材 |

### 导出

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 使用默认文件名和文件夹 | `Misc Section` ▸ `Guess Default Output File Name` | `01` / `1` 开，`00` / `0` 关 |
| 渲染队列输出期间预览输出 | `MacOS Video Preview Pref Section` ▸ `Video Preview During Render` | `01` / `1` 开，`00` / `0` 关 |
| 在渲染完成时播放声音 | `Misc Section` ▸ `Play sound when render finishes` | `01` / `1` 开，`00` / `0` 关 |
| 启用 ProRes 硬件加速编码（如果可用） | `MC Prefs` 文件：`Project.Prefs.EnablehHWAcceleratedProResEncode` | 改过才有 |
| 序列拆分为 | `Main Pref Section v2` ▸ `Pref_LIMIT_FILES_PER_FOLDER v2` | 负数是没勾 |
| 序列拆分文件数 | `Main Pref Section v2` ▸ `Pref_LIMIT_FILES_PER_FOLDER v2` | 绝对值是文件数 |
| 仅拆分视频影片为 | `Main Pref Section v2` ▸ `Pref_LIMIT_FILESIZE_K` | 负数是没勾 |
| 影片拆分大小 | `Main Pref Section v2` ▸ `Pref_LIMIT_FILESIZE_K` | 绝对值，单位 KB |
| 将合成添加到渲染队列时自动启用通知 | `Notifications` ▸ `Enable Automatically Set Notifications` | `01` / `1` 开，`00` / `0` 关 |

### 音频

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 设备类型 | — | BAE 用系统的声音，没有 ASIO/MME 之分，不搬 |
| audio.audio_default_output | — | `Audio Hardware IO Settings` 里有设备的编号，两个程序的编号不通用；“系统默认”照样是系统默认，选了别的设备要在 BAE 里再选一次 |
| 等待时间 | — | Mac 上 AE 存的是样本数，BAE 是毫秒，不是一回事，不搬 |
| 左侧 | — | 跟着设备走，不搬 |
| 右侧 | — | 跟着设备走，不搬 |
| 音频块持续时间 | `Main Pref Section v2` ▸ `Pref_SOUND_CHUNK_DURATION` | 分数，单位秒 |

### 磁盘

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 启用磁盘缓存 | `Disk Cache Controls` ▸ `Enabled 2` | `01` / `1` 开，`00` / `0` 关 |
| 最大磁盘缓存大小 | `Disk Cache Controls` ▸ `Max Size 3` | GB；是那块盘的十分之一就是 AE 自己定的，不勾 |
| 磁盘缓存路径 | `Disk Cache Controls` ▸ `Folder 7` | 路径；AE 的默认位置不搬，换过才搬（BAE 在里面建自己的文件夹） |
| 启用从磁盘缓存预览 | `Playback From Disk` ▸ `Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 启用压缩帧（无损） | `Disk Cache Controls` ▸ `Compressed` | `01` / `1` 开，`00` / `0` 关 |
| 数据库: 选择文件夹... | Mac 的 `com.Adobe.Common 26.0`，Windows 注册表 `Adobe\Common 26.0`：`Media Cache/DatabasePath` | AE 的默认位置不搬 |
| 缓存: 选择文件夹... | 同上：`Media Cache/FolderPath` | AE 的默认位置不搬 |
| 导入时将 XMP ID 写入文件 | 同上：`Media Cache/InsertDocIDsOnImport2` | 1 开；BAE 里还不起作用 |
| 从素材 XMP 元数据创建图层标记 | `Metadata` ▸ `CreateLayerMarkersFromFootageXMP` | `01` / `1` 开，`00` / `0` 关 |

### 内存和 CPU

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 为其他应用程序保留的 RAM | — | 和 Premiere 等共用，不在 AE 的首选项文件里；BAE 按这台机器自己定，不搬 |
| 启用多帧渲染 | `Concurrent Frame Rendering` ▸ `Enable Concurrent Frame Renders` | `01` / `1` 开，`00` / `0` 关 |
| 为其他应用程序保留 CPU | `Concurrent Frame Rendering` ▸ `Reserved CPU Power` | 数字 |

### 视频

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 启用扩展显示范围/高动态范围预览（可用时） | — | 关掉以后重开又是开的，AE 不存；不搬 |
| 启用 Mercury Transmit | `Win32 Video Preview Pref Section` ▸ `Video Preview Enabled` | BAE 还不支持 |
| 在后台时禁用视频输出 | — | Mercury Transmit 的，BAE 还不支持 |

### 3D

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 小工具的 1/2/3 用于导航，4/5/6 用于变换 | `Tool Palette Settings v4` ▸ `3D Override 123456` | `01` / `1` 开，`00` / `0` 关 |
| 激活 Alt-单击鼠标左/中/右键以进行摄像机导航 | `Tool Palette Settings v4` ▸ `3D Override Alt` | `01` / `1` 开，`00` / `0` 关 |
| 摄像机操作点 | `Tool Palette Settings v4` ▸ `3D ManipulationPoint` | 从 0 数的第几个选项 |
| 鼠标滚轮行为 | `Tool Palette Settings v4` ▸ `3D Dolly Wheel Mode v2` | 从 0 数的第几个选项 |
| 拖动方向 | `Tool Palette Settings v4` ▸ `3D Dolly Drag Mode` | 从 0 数的第几个选项 |

### 脚本和表达式

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 允许脚本写入文件和访问网络 | `Main Pref Section v2` ▸ `Pref_SCRIPTING_FILE_NETWORK_SECURITY` | `01` / `1` 开，`00` / `0` 关 |
| 启用 JavaScript 调试器 | `Main Pref Section v2` ▸ `Pref_JAVASCRIPT_DEBUGGER` | `01` / `1` 开，`00` / `0` 关 |
| 执行文件时警告用户 | `Main Pref Section v2` ▸ `Pref_WARN_WHEN_RUNNING_SCRIPTS` | `01` / `1` 开，`00` / `0` 关 |
| 显示脚本进度对话框 | `Main Pref Section v2` ▸ `Pref_DISABLE_SCRIPTS_PROGRESS_DIALOG` | 反的：`1` 是不显示 |
| 以简明英语编写表达式拾取 | `Main Pref Section v2` ▸ `Pref_USE_COMPACT_EXPRS` | `01` / `1` 开，`00` / `0` 关 |
| 当项目包含表达式错误时显示警告横幅 | `Misc Section` ▸ `Show Expression Error Warning Banner` | `01` / `1` 开，`00` / `0` 关 |
| 字体大小 | `Expression Editor Settings (v9)` ▸ `Font Size` | 数字 |
| 语法突出显示 | `Expression Editor Settings (v9)` ▸ `Syntax Highlighting - Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 显示行号 | `Expression Editor Settings (v9)` ▸ `Show Line Numbers` | `01` / `1` 开，`00` / `0` 关 |
| 显示缩进标尺 | `Expression Editor Settings (v9)` ▸ `Indent Guides - Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 突出显示匹配的大括号 | `Expression Editor Settings (v9)` ▸ `Bracing - Enable Brace Matching` | `01` / `1` 开，`00` / `0` 关 |
| 自动插入括号 | `Expression Editor Settings (v9)` ▸ `Bracing - Enable Brace Insert` | `01` / `1` 开，`00` / `0` 关 |
| 自动缩进大括号 | `Expression Editor Settings (v9)` ▸ `Bracing - Enable Auto Indent` | `01` / `1` 开，`00` / `0` 关 |
| 回车取消缩进 | `Expression Editor Settings (v9)` ▸ `Indent - Enable Backspace Unindents` | `01` / `1` 开，`00` / `0` 关 |
| 内联错误 | `Expression Editor Settings (v9)` ▸ `Inline Errors - Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 自动完成 | `Expression Editor Settings (v9)` ▸ `Auto Complete - Enabled` | `01` / `1` 开，`00` / `0` 关 |
| 折叠 | `Expression Editor Settings (v9)` ▸ `Folding - Preset Option (0: Arrow, 1: Plus Minus, 2: Circle Tree, 3: Square Tree)` | `Folding - Enable` 为 `00` 是关；0 箭头，1 加减号，2 圆圈，3 方框 |
| 自动换行 | `Expression Editor Settings (v9)` ▸ `Word Wrap - Word Wrap Mode (0: None, 1: Word, 3: Character)` | 0 无，1 单词，2 字符（键名里写的 3 不对） |
| 使用选项卡 | `Expression Editor Settings (v9)` ▸ `Tabs - Enable Use Tabs` | `01` / `1` 开，`00` / `0` 关 |
| 宽度 | `Expression Editor Settings (v9)` ▸ `Tabs - Tab Width` | 数字 |
| 主题 | `Expression Editor Settings (v9)` ▸ `Current Expression Theme` | 主题的名字，跟着 AE 的语言（“After Effects 经典暗色”）；中英文名都认，自己存的主题连颜色一起搬 |
| 表达式编辑器的 13 种颜色、选区不透明度 | `Expression Editor Theme (v9) - <主题名>` | 选了自己存的主题才搬，每种颜色是 `… R`、`… G`、`… B` 三个 0 到 1 的数 |

### 不在窗口里的

| BAE 的设置 | AE 存在哪（区 ▸ 键） | 怎么读 |
| --- | --- | --- |
| 撤销次数 | `General Section` ▸ `Levels of Undo v2` | AE 窗口里已经没有这一项 |
### AE 有、BAE 没有的

| AE 的设置 | 说明 |
| --- | --- |
| 音频：I/O 缓冲区大小、采样率、时钟源、尝试强制硬件记录采样率 | BAE 用系统的声音输出，不管硬件 |
| Mercury Transmit | BAE 还不支持 |
| 3D：自动切换到高级 3D 渲染器 | BAE 只有一种 3D 渲染器 |
| 上次用的文字样式、形状的填充和描边、画笔、星形和多边形的点数、预览面板的选项、面板里的列宽 | AE 记着的上次用法，不是首选项；这次不搬 |
| 表达式超时、空对象的大小、序列编号前的字符、输出盘最少剩余空间这类窗口里没有的键 | BAE 里没有对应的开关 |
| 插件和脚本自己存的（`Settings_…` 这些区，插件自己的区） | 里面可能有授权信息，不读、不显示、不记日志 |

BAE 自己的（AE 没有，导入不碰）：界面语言、皮肤、协作、自动快照、Deep Glow 和 LaForge 用 BAE 的算法、预览占用的显存、插件和脚本文件夹、Agent 连接。

## 键盘快捷键

- `aeks/` 里一个预设一个文件，AE 自带的叫 `After Effects Default.txt`（中文版 `After Effects 默认值.txt`）。正在用哪个：主文件的 `General Section` ▸ `Shortcut File Location`。
- 每个文件都是整张表，不只是改过的：`["CCompCmd"]` 下面 `"AddMarker" = "(PadMultiply)(macControl+8)"`，一个括号一个键，`()` 是没有键。命令和 BAE 动作的对应在 `crates/bae-catalog/src/keys.rs`。
- 同一个键可以既是整个程序的，又是某个面板的：面板在用的时候，面板自己的优先。例如把 F5 给了“合成设置”，焦点在合成面板上时，F5 还是“显示快照”。
- AE 只要存一次自己的预设，就会改写整张表：修饰键重新排（`Shift+Cmd+C` 变成 `Cmd+Shift+C`），两个名字的同一条命令合成一个（`PrefsGeneral`、`SwitchTo3DViewFirst` 不见了，键写两遍留在另一条上），没用到的 `ExecuteScriptMenuItem…` 去掉，默认表里重复的 `Option+;`（`CompTimeZoomWorkArea`）两处都清空。一个键都没改过的预设也有 80 处这样的差别，所以按“每条命令有哪些键”比，不按文字比；这几条是 AE 自己改的，不算用户改的。

## 工作区

读法写在 `apps/bae/src/ae_import/workspaces.rs` 开头。正在用哪个：主文件的 `Workspace Preference Section 4` ▸ `Current Workspace3`；`Shortcut A`、`B`、`C` 是分到 Shift+F10、F11、F12 的工作区。脚本面板在里面叫 `Adobe Scripting-<文件名>`。

`SzPos` 是存的时候窗口的位置和大小，单位和 BAE 一样（Windows 缩放 150% 时也是换算过的）。`Place` 是第一块占的比例。在另一种大小的窗口里打开时，AE 保持比例：在 1000 宽的窗口里存、右边占 15.8% 的，在 1920 宽的窗口里打开还是 15.8%（26.2.1 量的）。BAE 导入时按自己面板区的大小换算。

## 渲染设置和输出模块模板

两张二进制的表，数都是高位在前。开头 52 字节：第 8 字节起是模板个数，第 16 字节起是每个模板多长；后面一个挨一个，最后多一个空的。用脚本在 AE 里造只差一项的模板、逐个比出来的；长度对不上（别的版本的表）就不读。

渲染设置：`-indep-render` 文件的 `Render Settings Preference Section v70 ` ▸ `Render Settings List`，每个 2182 字节：

| 位置 | 内容 |
| --- | --- |
| 0、4；8、12 | 自定义时间范围的开始、长度，都是分子和分母 |
| 24 | 指定的帧率，16.16 定点；2125 不是 0 才用 |
| 36 | 品质：-1 当前设置，0 线框，1 草图，2 最佳 |
| 38、40 | 分辨率：横竖每几个像素取一个；0 当前设置 |
| 45 | 效果：0 全部关闭，1 全部开启，2 当前设置 |
| 49 | 代理：0 不用，1 全部用，2 当前设置，3 只用合成的 |
| 53、57 | 运动模糊、帧混合：0 关，1 对选中图层打开，2 当前设置 |
| 65 | 跳过现有文件 |
| 70 | 名字，到 0 为止 |
| 2129 | 时间范围：0 合成长度，1 工作区域，2 自定义 |
| 2145、2153 | 独奏开关、引导层：0 全部关闭，2 当前设置 |
| 2158 | 颜色深度（BAE 的渲染设置里没有，不搬） |

输出模块：`-indep-output` 文件的 `Output Module Preference Section v28` ▸ `Output Module List v28`，每个 128 字节，第 15 字节是通道（0 RGB，1 RGB + Alpha，2 Alpha）。名字、格式在同一个文件的另外几个区里，按序号对应：`Output Module Spec Strings Name 0`；`Output File Info ID # 0` 的第 26 字节起四个字母是格式，第 71 字节是每像素位数，第 77 字节 0 是直接（无遮罩）；`Output File Options ID # 0` 是格式选项，QuickTime 的第 26 字节起四个字母是编码，H.264 的目标比特率在里面的 XML 里（`ADBEVideoTargetBitrate`）。调整大小、裁剪、音频选项不搬。

## 最近的项目、收藏的字体

- 最近的项目：主文件的 `Most Recently Used (MRU) Search v2` ▸ `MRU Project Path ID # 0, File Path` 到 `# 9`，时间在 `…, Last Opened`（`20261227T162952`）。
- 收藏的字体：主文件的 `General Section` ▸ `Font Panel Favorites`。BAE 的字体菜单还没有收藏，不搬。

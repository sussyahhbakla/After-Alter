# 插件市场的种类和分类 / Kinds and categories of the plug-in market

全表版本 1.0 · 2026-12-30 · Table version 1.0

[插件市场提交指南](market.md) · [Plug-in market submission guide](market.en.md)

- **种类**决定插件装到哪里、怎么用。**分类**只用来找。两样都只能从这张表里选。
- **编号**固定不变。填表、写目录文件都用它。中英文名字以后可以改，编号不改。
- 每个插件写一个主要的种类。它还可以含别的种类。
- A **kind** decides where a plug-in goes and how it is used. A **category** only helps people find it. Choose both from this table.
- An **ID** never changes. The form and the entry use it. The names may change later, the IDs do not.
- Every plug-in has one main kind. It can contain others.

| 状态 / Status | 意思 | Meaning |
|---|---|---|
| ● | 现在能提交，能安装 | You can submit it, and people can install it |
| ◐ | 现在能登记，我们正在做 | You can register it, we are working on it |
| ○ | 现在能登记，以后做 | You can register it, it comes later |

“接口出来再定 / not decided”：BAE 里还没有这个位置。

## 1 种类 / Kinds

| 大类 / Group | 编号 / ID | 种类 | Kind | 装好以后在哪里 | Where it is | |
|---|---|---|---|---|---|---|
| 画面 Picture | `effect` | 效果 | Effect | 效果 ▸ 〈分类〉 | Effect ▸ 〈category〉 | ● |
| | `transition` | 转场 | Transition | 效果 ▸ 过渡 | Effect ▸ Transition | ● |
| | `lut` | LUT | LUT | 接口出来再定 | not decided | ○ |
| | `palette` | 配色和渐变 | Colors and gradients | 接口出来再定 | not decided | ○ |
| 动画 Animation | `preset` | 动画预设 | Animation preset | 效果和预设 ▸ 动画预设 ▸ 〈插件名〉 | Effects & Presets ▸ Animation Presets ▸ 〈plug-in〉 | ● |
| | `easing` | 缓动曲线 | Easing curve | 接口出来再定 | not decided | ○ |
| | `expression` | 表达式 | Expression | 接口出来再定 | not decided | ○ |
| 文字和图形 Text and graphics | `font` | 字体 | Font | 字符面板的字体列表 | The font list of the Character panel | ◐ |
| | `text-style` | 文字样式 | Text style | 接口出来再定 | not decided | ○ |
| | `graphic` | 图形 | Graphic | 接口出来再定 | not decided | ○ |
| | `brush` | 画笔 | Brush | 画笔面板 | Brushes panel | ○ |
| 模板 Templates | `template` | 工程模板 | Project template | 文件 ▸ 新建 ▸ 从模板新建 | File ▸ New ▸ From Template | ● |
| | `essential-graphics` | 基本图形模板 | Essential Graphics template | 接口出来再定 | not decided | ○ |
| | `composition-preset` | 合成预设 | Composition preset | 合成设置 ▸ 预设 | Composition Settings ▸ Preset | ○ |
| | `output-preset` | 输出预设 | Output preset | 输出模块模板 | Output Module Templates | ○ |
| 素材 Footage | `video` | 视频 | Video | 接口出来再定 | not decided | ○ |
| | `picture` | 图片和纹理 | Pictures and textures | 接口出来再定 | not decided | ○ |
| | `sound-effect` | 音效 | Sound effect | 接口出来再定 | not decided | ○ |
| | `music` | 音乐 | Music | 接口出来再定 | not decided | ○ |
| | `model` | 三维模型和环境光 | 3D models and environment lights | 接口出来再定 | not decided | ○ |
| AE 的东西 For After Effects | `ae-plugin` | AE 插件（`.aex`、`.plugin`） | AE plug-in (`.aex`, `.plugin`) | 效果 ▸ 〈它自己的分类〉 | Effect ▸ 〈its own category〉 | ◐ |
| | `ae-script` | AE 脚本（`.jsx`，含脚本面板） | AE script (`.jsx`, script panels too) | 文件 ▸ 脚本；脚本面板在“窗口”菜单最下面 | File ▸ Scripts; panels at the end of the Window menu | ◐ |
| | `ae-extension` | AE 扩展面板（CEP） | AE extension panel (CEP) | 窗口 ▸ 扩展 | Window ▸ Extensions | ◐ |
| BAE 扩展 BAE extensions | `panel` | 加面板 | A new panel | 窗口 ▸ 扩展 | Window ▸ Extensions | ◐ |
| | `tool` | 换工具 | Another tool in place of BAE's | 接口出来再定 | not decided | ◐ |
| | `viewer-guide` | 查看器辅助 | Viewer guides | 接口出来再定 | not decided | ○ |
| | `agent-skill` | Agent 技能 | Agent skill | 接口出来再定 | not decided | ○ |
| 界面 Interface | `skin` | 皮肤 | Skin | 首选项 ▸ 外观 ▸ 皮肤 | Preferences ▸ Appearance ▸ Skin | ◐ |
| | `workspace` | 工作区 | Workspace | 窗口 ▸ 工作区 | Window ▸ Workspace | ○ |
| | `keymap` | 快捷键方案 | Keyboard shortcuts | 键盘快捷键 ▸ 预设 | Keyboard Shortcuts ▸ Preset | ○ |
| | `language` | 语言包 | Language pack | 首选项里的“语言” | “Language” in Preferences | ○ |
| | `plugin-names` | 插件汉化词库 | Translated names of plug-ins | 接口出来再定 | not decided | ◐ |
| 工具和连接 Tools and connections | `script` | 脚本工具（BAE 自己的脚本插件） | Script tool (a script plug-in of BAE's own) | 动画 ▸ 脚本工具 | Animation ▸ Script Tools | ● |
| | `format` | 导入导出格式 | Import and export format | 接口出来再定 | not decided | ○ |
| | `connection` | 连接别的软件 | Connection to another program | 接口出来再定 | not decided | ○ |
| | `tutorial` | 教程 | Tutorial | 接口出来再定 | not decided | ○ |

## 2 分类 / Categories

写法：`编号` 中文 / English。

### `effect` 效果 / Effect

和“效果”菜单一样。The same as in the Effect menu.

`3d-channel` 3D 通道 / 3D Channel · `audio` 音频 / Audio · `blur-sharpen` 模糊和锐化 / Blur & Sharpen · `channel` 通道 / Channel · `color-correction` 颜色校正 / Color Correction · `distort` 扭曲 / Distort · `expression-controls` 表达式控制 / Expression Controls · `generate` 生成 / Generate · `immersive-video` 沉浸式视频 / Immersive Video · `keying` 抠像 / Keying · `matte` 遮罩 / Matte · `noise-grain` 杂色和颗粒 / Noise & Grain · `perspective` 透视 / Perspective · `simulation` 模拟 / Simulation · `stylize` 风格化 / Stylize · `text` 文本 / Text · `time` 时间 / Time · `transition` 过渡 / Transition · `utility` 实用工具 / Utility

### 画面 / Picture

| 种类 / Kind | 分类 / Categories |
|---|---|
| `transition` | `dissolve` 溶解 / Dissolve · `wipe` 擦除 / Wipe · `push` 推拉 / Push · `morph` 变形 / Morph · `light` 光效 / Light · `glitch` 故障 / Glitch |
| `lut` | `look` 风格 / Look · `film` 胶片 / Film · `camera` 相机还原 / Camera · `black-white` 黑白 / Black & White · `technical` 技术转换 / Technical |
| `palette` | `colors` 配色 / Colors · `linear-gradient` 线性渐变 / Linear gradient · `radial-gradient` 径向渐变 / Radial gradient · `brand` 品牌色 / Brand colors |

### 动画 / Animation

| 种类 / Kind | 分类 / Categories |
|---|---|
| `preset` | `in` 入场 / In · `out` 出场 / Out · `emphasis-loop` 强调和循环 / Emphasis and loops · `text` 文字 / Text · `shape` 形状 / Shape · `camera` 摄像机 / Camera · `background` 背景 / Background · `rig` 绑定 / Rig |
| `easing` | `common` 常用 / Common · `elastic` 弹性 / Elastic · `overshoot` 回弹 / Overshoot · `bounce` 弹跳 / Bounce · `mechanical` 机械 / Mechanical · `natural` 手感 / Natural |
| `expression` | `loop` 循环 / Loop · `random` 随机和抖动 / Random and wiggle · `follow` 跟随和延迟 / Follow and delay · `text` 文字 / Text · `math` 数学 / Math · `data` 数据 / Data |

### 文字和图形 / Text and graphics

| 种类 / Kind | 分类 / Categories |
|---|---|
| `font` | `sans` 黑体 / Sans serif · `serif` 宋体 / Serif · `rounded` 圆体 / Rounded · `brush-script` 楷书和书法 / Brush script · `handwriting` 手写 / Handwriting · `display` 标题 / Display · `mono` 等宽 / Monospaced · `icon` 图标字体 / Icon font |
| `text-style` | `title` 标题 / Title · `subtitle` 字幕 / Subtitle · `fancy` 花字 / Fancy text · `lower-third` 人名条 / Lower third |
| `graphic` | `icon` 图标 / Icon · `shape` 形状 / Shape · `frame` 边框 / Frame · `arrow` 箭头和标注 / Arrows and callouts · `chart` 图表零件 / Chart parts |
| `brush` | `hard` 硬边 / Hard · `soft` 柔边 / Soft · `texture` 纹理 / Texture · `special` 特殊 / Special |

字体还要写：支持哪些语言，是不是可变字体。For a font, also give its languages and whether it is a variable font.

### 模板 / Templates

| 种类 / Kind | 分类 / Categories |
|---|---|
| `template` `essential-graphics` | `opener` 片头 / Opener · `closer` 片尾 / Closer · `title` 标题 / Title · `lower-third` 人名条 / Lower third · `subtitle` 字幕 / Subtitle · `logo` LOGO / Logo · `chart` 图表和数据 / Charts and data · `vertical` 社交媒体竖版 / Vertical, social media · `product` 产品展示 / Product · `album` 相册 / Photo album · `broadcast` 直播包装 / Live broadcast |
| `composition-preset` | `landscape` 横版 / Landscape · `portrait` 竖版 / Portrait · `square` 方形 / Square · `cinema` 电影 / Cinema · `outdoor` 户外屏 / Outdoor screen · `projection` 投影 / Projection |
| `output-preset` | `platform` 平台投稿 / Upload · `delivery` 交付 / Delivery · `alpha` 透明通道 / Alpha channel · `web` 网页 / Web · `proxy` 代理 / Proxy |

### 素材 / Footage

这五种的分类以后再定。The categories of these five are not decided yet.

### AE 的东西 / For After Effects

| 种类 / Kind | 分类 / Categories |
|---|---|
| `ae-plugin` | `effect` 的全部分类 / All of `effect` · `format` 格式 / Format · `tool` 工具 / Tool |
| `ae-script` | `layer` 图层 / Layers · `keyframe` 关键帧 / Keyframes · `text` 文字 / Text · `shape` 形状 / Shapes · `organize` 整理 / Organize · `batch` 批量 / Batch · `render` 渲染 / Render · `expression` 表达式 / Expressions |
| `ae-extension` | `animation` 动画 / Animation · `text` 文字 / Text · `library` 素材库 / Library · `export` 导出 / Export · `collaboration` 协作 / Collaboration |

### BAE 扩展 / BAE extensions

| 种类 / Kind | 分类 / Categories |
|---|---|
| `panel` | `node` 节点和图形化 / Nodes · `animation` 动画 / Animation · `library` 素材 / Library · `check` 检查 / Checks · `ai` AI / AI |
| `tool` | `mask-path` 钢笔和遮罩路径 / Pen and mask paths · `speed-graph` 速度曲线 / Speed graph · `transform` 变换手柄 / Transform handles · `snap` 对齐吸附 / Align and snap |
| `viewer-guide` | `safe-area` 安全框 / Safe areas · `guide` 参考线 / Guides · `scope` 示波器 / Scopes · `composition` 构图 / Framing |
| `agent-skill` | `animate` 做动画 / Animate · `organize` 整理工程 / Organize · `check` 检查交付 / Check a delivery · `batch` 批量 / Batch |

`tool` 现在只开放 `mask-path`。Of `tool`, only `mask-path` is open now.

### 界面 / Interface

| 种类 / Kind | 分类 / Categories |
|---|---|
| `skin` | `dark` 深色 / Dark · `light` 浅色 / Light · `high-contrast` 高对比 / High contrast · `eye-care` 护眼 / Easy on the eyes · `color-blind` 色弱友好 / Color-blind friendly · `other-software` 像别的软件 / Like another program |
| `workspace` | `animation` 动画 / Animation · `compositing` 合成 / Compositing · `color` 调色 / Color · `text` 文字 / Text · `small-screen` 小屏 / Small screen · `two-screens` 双屏 / Two screens |
| `keymap` | `other-software` 像别的软件 / Like another program · `left-hand` 左手 / Left hand · `one-hand` 单手 / One hand · `teaching` 教学 / Teaching |
| `language` | 每种语言一个，编号是语言代码，例如 `ja` / One for each language, its ID is the language code, for example `ja` |
| `plugin-names` | 每个厂商一个 / One for each maker |

### 工具和连接 / Tools and connections

| 种类 / Kind | 分类 / Categories |
|---|---|
| `script` | `layer` 图层 / Layers · `keyframe` 关键帧 / Keyframes · `text` 文字 / Text · `organize` 整理 / Organize · `batch` 批量 / Batch · `check` 检查 / Checks |
| `format` | `video` 视频 / Video · `picture` 图片 / Pictures · `animation` 动画 / Animation · `3d` 三维 / 3D · `data` 数据 / Data |
| `connection` | 每个软件一个，例如 `blender` / One for each program, for example `blender` |
| `tutorial` | `beginner` 入门 / Beginner · `animation` 动画 / Animation · `compositing` 合成 / Compositing · `effects` 效果 / Effects · `exercise` 练习工程 / Exercise project |

## 3 清单里写什么 / What goes into the manifest

BAE 0.2.11 的清单还不认这些分类。清单的 `[market]` 里仍然写[指南 2.5.1](market.md#25-分类) 的 11 个词。这张表里的分类填在表单里，由我们记下来。

The manifest of BAE 0.2.11 does not know these categories yet. In `[market]`, still use one of the 11 words of [rule 2.5.1](market.en.md#25-categories). Put the category of this table into the form. We enter it.

# 插件市场提交指南

指南版本 1.0 · 2026-12-30 · 适用于 BAE 0.2.11 和更新的版本 · [English](market.en.md)

这份指南教你把插件交到 BAE 的插件市场。照第 3 节一步一步做。每一步只做一件事，后面写着你应该看到什么。

看不懂某一步，或者照做却得不到写的结果时，去[讨论区](https://github.com/FELIXDAD/BetterEffects/discussions)说出步骤的编号。我们改指南。

| 你要做什么 | 看哪里 |
|---|---|
| 第一次提交插件 | 从[第 1 节](#1-准备什么)开始，做完[第 3 节](#3-步骤) |
| 让你的 AI（agent）来做 | [0.5](#05-让-ai-来做)，把那段话复制给它 |
| 查一条规定 | [第 2 节](#2-规定) |
| 命令报错，或者审核没过 | [第 7 节](#7-出错对照) |
| 发新版本，或者撤下插件 | [第 5 节](#5-更新和撤下) |
| 交字体、皮肤、AE 插件、AE 脚本，或者别的种类 | [0.1](#01-收哪些种类)，再做 [3.4](#34-提交办法-a填表) |
| 给 BAE 加面板，或者换掉一样工具 | [第 8 节](#8-bae-扩展) |
| 提交前最后看一遍 | [附录 A](#附录-a-提交前检查单) |

## 0 范围和用词

### 0.1 收哪些种类

0.1.1 种类决定插件装好以后在哪里。你不可以自己定位置。

0.1.2 下面五种现在能提交，能安装。

| 种类 | 清单里写 | 装好以后在哪里 |
|---|---|---|
| 效果 | `[[effect]]` | 效果 ▸ 〈分类〉 |
| 转场 | `[[effect]]`，`category = "Transition"` | 效果 ▸ 过渡 |
| 动画预设 | `[[preset]]` | 效果和预设 ▸ 动画预设 ▸ 〈插件名〉 |
| 工程模板 | `[[template]]` | 文件 ▸ 新建 ▸ 从模板新建 |
| 脚本工具 | `[[command]]` | 动画 ▸ 脚本工具 |

0.1.3 下面这些现在能登记，还不能安装。我们正在做。

| 种类 | 是什么 |
|---|---|
| 字体 | `.ttf`、`.otf` 文件，只给 BAE 用 |
| 皮肤 | BAE 界面的颜色 |
| AE 插件 | `.aex`、`.plugin` 文件 |
| AE 脚本 | `.jsx` 文件，含脚本面板 |
| AE 扩展面板 | CEP 扩展 |
| BAE 扩展 | 给 BAE 加面板，或者换掉一样工具，见[第 8 节](#8-bae-扩展) |

0.1.4 LUT、缓动曲线、工作区、快捷键、素材这些种类，现在也能登记。全部种类和分类见[种类全表](market-kinds.md)。

0.1.5 “登记”就是填 3.4 的表。我们记下来。能安装的 BAE 版本出来以后，我们在原来的地方告诉你。

0.1.6 只能登记的种类，不可以写进清单。BAE 0.2.11 不认识它们，会拒绝整个插件。

### 0.2 固定意思的词

| 词 | 意思 |
|---|---|
| 必须 | 不这样做，插件不能上架。 |
| 不可以 | 这样做了，插件不能上架。 |
| 可以 | 你自己选，不影响上架。 |
| 建议 | 不照做也能上架，但用户会不方便。 |

提示分三级，都写在那一步的前面：

- **警告**：不照做，会丢东西，或者让别人的工程变样。
- **注意**：不照做，这一步会失败，要重来。
- **说明**：帮你看懂，不用做什么。

### 0.3 词表

| 词 | 意思 |
|---|---|
| 插件 | 你做的东西。一个插件可以含几个效果、预设、模板或命令。 |
| 插件文件夹 | 放插件全部文件的文件夹。清单在它的最上面一层。 |
| 清单 | 文件 `bae-plugin.toml`。它写明插件是什么。 |
| 译文 | 文件 `locales/zh-CN.toml`。它写中文的名字和说明。 |
| 插件编号 | 清单里 `[plugin]` 的 `id`。例如 `com.example.soft-tint`。 |
| 效果编号 | 清单里 `[[effect]]` 的 `id`。例如 `soft-tint`。 |
| 版本号 | 清单里的 `version`。例如 `1.0.0`。 |
| 发布包 | 打包得到的大文件，结尾是 `.baeplugin`。用户装的就是它。 |
| 版本文件 | 打包得到的小文件 `bae-plugin.json`。它写着发布包的大小和指纹。 |
| 你的仓库 | 你自己在 GitHub 上的公开仓库。它放插件的源文件和 Release。 |
| Release | GitHub 上的一次发布。发布包和版本文件放在里面。 |
| Assets | Release 页面上放文件的那一块。 |
| 标签 | Release 的名字，英文叫 tag。例如 `v1.0.0`。 |
| 着色器 | 算画面的一小段程序。效果用它写，语言叫 WGSL。 |
| 指纹 | 从文件内容算出来的一串字，也叫 sha256。文件改了一点，它就变。 |
| 登记 | 填表告诉我们有这个插件。见 0.1.5。 |
| BAE 仓库 | [`FELIXDAD/BetterEffects`](https://github.com/FELIXDAD/BetterEffects)。 |
| 目录文件 | BAE 仓库里的 `market/entries/〈插件编号〉.json`。市场按它列出插件。 |

### 0.4 例子里的名字

例子都用同一个插件“柔和染色”。照着做时，把左边的换成你自己的。

| 例子里写 | 换成 |
|---|---|
| `soft-tint` | 你的插件文件夹的名字 |
| `com.example.soft-tint` | 你的插件编号 |
| `example/soft-tint` | 你的 GitHub 用户名和仓库名 |
| `1.0.0` | 你的版本号 |

### 0.5 让 AI 来做

0.5.1 你可以让自己的 AI（下面叫 agent）做插件。它的电脑上必须装有 BAE，见 1.1。

0.5.2 把下面这段话整段复制给它。先填第一行。

```text
我要的效果：（写清楚画面变成什么样、要哪些参数）

请照《插件市场提交指南》做一个 BAE 的效果插件。先把这一页从头到尾读完：
https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/market.md
写效果以前，再读这两页：
https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/wgsl.md
https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/manifest.md
样例在第 3.1 段的 samples.zip 里，照 soft-tint 那一个做。

动手以前先问我五样，我回答以后再开始：插件编号、插件名字、许可证、作者写谁、仓库地址。
然后做第 3.1 段和第 3.2 段。每一步都要看到指南写的结果，看不到就查第 7 节。
每条命令都写 bae 的完整路径。第 3.2 段的第 7 步不用打开窗口，照指南 0.5.4 画出前后两张图，自己看过。

做完停下来，给我看这些：检查命令的原样输出、前后两张图、每个参数管什么。
没有我同意，不建仓库，不传文件，不按 Publish release，不提交表单。
一次只做一个效果。
```

0.5.3 下面这些事分开做。

| 做什么 | 谁做 |
|---|---|
| 写效果、写译文、做封面（3.1） | agent |
| 检查、打包、试装、看画面、卸载（3.2） | agent |
| 定插件编号、名字、许可证、作者、仓库地址（3.1 第 5 步到第 7 步） | 人 |
| 选 GitHub 账号，建仓库（3.3 第 1 步） | 人 |
| 按 **Publish release**（3.3 第 6 步） | 人看过，自己按 |
| 填表的文字（3.4） | agent 写好，人看过 |
| 提交表单（3.4 第 4 步） | 人看过，自己按 |

0.5.4 agent 不用打开窗口，就能看到画面。先做 3.2 的第 6 步，再下载 [look.py](https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/look.py)，运行：

```sh
python3 look.py "/Applications/BAE.app/Contents/MacOS/bae" com.example.soft-tint/soft-tint pictures
```

Windows：

```powershell
python look.py "C:\BAE\bae.exe" com.example.soft-tint/soft-tint pictures
```

→ 你应该看到文件夹 `pictures` 里有 `before.png` 和 `after.png`。两张图不一样。

`after.png` 可以当封面。把它存成 `images/cover.png`，清单的 `cover` 也改成它，再做 3.2 的第 4 步和第 5 步。

0.5.5 agent 做的插件和人做的一样，必须符合第 2 节和第 6 节。

0.5.6 必须真的做过 3.2。必须把 `bae plugin check` 的原样输出贴进表单。

0.5.7 没有装 BAE，或者电脑没有显卡时，做不完 3.2。这时不可以提交。把插件文件夹交给有 BAE 的人，由他做完 3.2。

0.5.8 不可以仿照收费插件或 Adobe 效果的名字和界面。

0.5.9 不可以抄别人的着色器。许可证允许转发的可以用，但必须写明出处和许可证，照 2.8.5 写。

0.5.10 做好一个，再提交下一个。不可以成批提交没有人看过的插件。

## 1 准备什么

1.1 BAE 0.2.11 或更新的版本。[下载和安装](../user/install.md)。

1.2 一个 GitHub 账号。[免费注册](https://github.com/signup)。

1.3 一个插件。没有插件时，用[附录 B](#附录-b-最小样例) 的样例开始。

1.4 一张封面图。它要用你的插件做出来。

1.5 一份许可证。它要允许别人使用和转发你的插件。

1.6 你不用会 git，也不用装别的软件。

## 2 规定

编号是固定的。检查结果和审核意见会引用它们。

### 2.1 插件、文件夹、仓库

2.1.1 一个插件必须有一个自己的文件夹。清单必须在最上面一层。

2.1.2 一个仓库必须只放一个插件。

2.1.3 仓库必须公开。插件的源文件必须在里面。

2.1.4 一个插件可以含几个种类。市场只按一个种类列出它，次序是：脚本工具、效果、工程模板、动画预设。

2.1.5 装上插件以后，用户必须马上能用。插件不可以要求注册、付费或另外下载。2.13.3 的除外。

### 2.2 清单

2.2.1 清单必须写齐下面这些。

| 段 | 键 | 写什么 |
|---|---|---|
| 最上面 | `schema_version` | 固定写 `1` |
| `[plugin]` | `id` | 插件编号，见 2.3 |
| `[plugin]` | `version` | 版本号，见 2.9 |
| `[plugin]` | `api` | 固定写 `"1.0"` |
| `[plugin]` | `name` | 英文名字，见 2.4 |
| `[plugin]` | `description` | 一句英文说明，显示在列表里 |
| `[plugin]` | `authors` | 作者。名字会公开 |
| `[plugin]` | `license` | 许可证的代号，见 2.8 |
| `[market]` | `category` | 市场里的分类，见 2.5 |
| `[market]` | `cover` | 封面图的位置，见 2.7 |
| `[market]` | `repository` | 你的仓库的地址，以 `https://` 开头 |

2.2.2 `[market]` 里可以再写下面这些。

| 键 | 写什么 |
|---|---|
| `about` | 几句话：它做什么，怎么用 |
| `changes` | 这一版改了什么 |
| `tags` | 别的搜索词 |
| `screenshots` | 更多的图，规定和封面一样 |

2.2.3 清单里不可以有写错的键。BAE 遇到不认识的键，会拒绝整个插件。

2.2.4 全部的键见[清单参考](manifest.md)。

### 2.3 编号

2.3.1 插件编号必须是反写的域名，至少两段。例如 `com.example.soft-tint`。没有域名时，用 `io.github.〈用户名〉.〈插件名〉`，或者短一点的 `〈用户名〉.〈插件名〉`。

2.3.2 编号必须只用小写英文字母、数字和 `-`。段和段之间用 `.` 隔开。

2.3.3 插件编号不可以用 `bae.` 或 `org.bae.` 开头。它们留给 BAE 自己的插件。

2.3.4 编号发布以后不可以改。用户的工程里存的就是编号。要改名字，只改 `name`。

2.3.5 “插件编号/效果编号”的前 31 个字节必须是唯一的。它不可以和自己的别的效果相同，也不可以和市场里别人的效果相同。

**说明**：工程存成 `.aep` 时，效果的内部名最多留 31 个字节，后面的会被截掉。前 31 个字节一样的两个效果，在 `.aep` 里分不开。

2.3.6 “插件编号/效果编号”建议不超过 31 个字节。一个英文字母、数字或符号是 1 个字节。超过时，先去掉 `io.github.`，再把效果编号写短。例如 `example.edge-dim/dim`。

| | 插件编号/效果编号 | `.aep` 里留下的 |
|---|---|---|
| 对 | `com.example.soft-tint/soft-tint`（31 个字节） | 全部 |
| 错 | `com.example.film-looks/film-grain-soft` | `com.example.film-looks/film-gra` |
| 错 | `com.example.film-looks/film-grain-hard` | `com.example.film-looks/film-gra` |

下面两个错在留下的部分一模一样。改法：把效果编号改短，例如 `soft-grain` 和 `hard-grain`。

2.3.7 每个参数的 `id` 必须是唯一的数字。删掉的参数，它的 `id` 不可以再用。

2.3.8 参数的 `id` 必须不超过 `9999999`，就是最多 7 位数。

**说明**：超过 7 位的，工程存成 `.aep` 再打开时，这个参数会变回默认值。

### 2.4 名字和文字

2.4.1 清单里的名字和说明必须是英文。英文界面显示它们。

2.4.2 译文里建议写中文名字和中文说明。中文界面显示它们。没有译文时，我们可以帮你补。

2.4.3 名字不可以和市场里别的插件相同。大小写不同也算相同。

2.4.4 名字不可以是别人的产品名，也不可以含有别人的产品名。例如 Adobe、After Effects、Sapphire、Trapcode、Deep Glow。

2.4.5 说明必须和插件真的能做的事一致。

2.4.6 `description` 建议不超过 70 个英文字母，中文不超过 30 个字。

清单里写的，在市场里这样显示：

<img src="images/card.webp" width="720" alt="市场里的一张卡片。从上到下：封面是 [market] 的 cover，名字是 [plugin] 的 name，说明是 description，作者是 authors，最下面的位置由 BAE 自己写">

### 2.5 分类

2.5.1 市场的分类写在 `[market]` 的 `category`。必须用下面的一个词。

| 写 | 意思 | 写 | 意思 |
|---|---|---|---|
| `stylize` | 风格化 | `text` | 文本 |
| `blur-sharpen` | 模糊和锐化 | `motion` | 动画预设 |
| `color` | 颜色校正 | `template` | 工程模板 |
| `distort` | 扭曲 | `workflow` | 脚本工具 |
| `generate` | 生成 | `other` | 其他 |
| `transition` | 过渡 | | |

2.5.2 [种类全表](market-kinds.md)里还有更细的分类。把它写在 3.4 的表里，不可以写进清单。

2.5.3 效果的分类写在 `[[effect]]` 的 `category`。它决定效果在“效果”菜单的哪一组。必须用下面的一个，写英文。

| 写 | 中文界面显示 | 写 | 中文界面显示 |
|---|---|---|---|
| `3D Channel` | 3D 通道 | `Matte` | 遮罩 |
| `Audio` | 音频 | `Noise & Grain` | 杂色和颗粒 |
| `Blur & Sharpen` | 模糊和锐化 | `Perspective` | 透视 |
| `Channel` | 通道 | `Simulation` | 模拟 |
| `Color Correction` | 颜色校正 | `Stylize` | 风格化 |
| `Distort` | 扭曲 | `Text` | 文本 |
| `Expression Controls` | 表达式控制 | `Time` | 时间 |
| `Generate` | 生成 | `Transition` | 过渡 |
| `Immersive Video` | 沉浸式视频 | `Utility` | 实用工具 |
| `Keying` | 抠像 | | |

### 2.6 文件

2.6.1 发布包里必须只有下面这些文件。有别的文件，就不能打包。

| 用来做什么 | 结尾 |
|---|---|
| BAE 读的 | `.toml` `.json` `.wgsl` `.js` `.mjs` `.jsx` |
| 直接用的 | `.baepreset` `.ffx` `.bae` `.baez` `.cube` `.3dl` |
| 给人看的 | `.png` `.jpg` `.jpeg` `.webp` `.svg` `.md` `.txt` |
| 没有结尾的 | `LICENSE` `COPYING` `NOTICE` `README` `AUTHORS` `CHANGELOG` |

**说明**：名字以 `.` 开头的文件和 `Thumbs.db` 会被跳过，不算错。

2.6.2 发布包必须不超过 64 MB。

2.6.3 文件名不可以有 `< > " | ? * :` 和 `\`，也不可以用 `.` 或空格结尾。

2.6.4 同一个文件夹里，两个文件名不可以只差大小写。

2.6.5 文件里不可以有你电脑上的用户名、路径或密码。

### 2.7 封面和截图

2.7.1 每个插件必须有一张封面。

2.7.2 图必须是 PNG、JPG 或 WebP。每张必须不超过 400 KB。

2.7.3 封面建议是 640 × 360。

2.7.4 封面必须是用这个插件做出来的画面。

2.7.5 图里不可以有别人的标志、素材或人像，除非你有权使用。

### 2.8 许可证

2.8.1 插件文件夹的最上面一层必须有许可证全文。文件名必须是 `LICENSE`，也可以加结尾，例如 `LICENSE.txt`。

2.8.2 `license` 必须写许可证的 SPDX 代号。它必须和许可证全文是同一种。

2.8.3 下面这些许可证可以直接用：

`MIT` `MIT-0` `Apache-2.0` `BSD-2-Clause` `BSD-3-Clause` `0BSD` `ISC` `Zlib` `Unlicense` `CC0-1.0` `CC-BY-4.0` `CC-BY-SA-4.0` `MPL-2.0` `LGPL-3.0-only` `LGPL-3.0-or-later` `GPL-3.0-only` `GPL-3.0-or-later`

2.8.4 写了别的许可证，由人来判断。它必须允许任何人使用和转发。

2.8.5 插件里有别人的东西时，必须写明是谁的、用什么许可证。写在 `NOTICE` 或 `README.md` 里。

**说明**：不知道选哪个时，选 `MIT`。它最短，也最宽松。

### 2.9 版本号

2.9.1 版本号必须是三个数，用 `.` 隔开。例如 `1.0.0`。

2.9.2 Release 的标签必须是 `v` 加版本号。例如 `v1.0.0`。

**警告**：画面变了，却只升后面两个数，别人的旧工程会自己变样。

2.9.3 同样的参数画出的画面变了，必须升第一个数。例如 `1.4.2` 升到 `2.0.0`。

2.9.4 画面没有变，必须只升后面两个数。例如 `1.4.2` 升到 `1.4.3`。

2.9.5 版本号还是 `0.` 开头时，第二个数代替第一个数。画面变了，`0.3.1` 升到 `0.4.0`。

**说明**：BAE 自动装上画面不变的新版。画面会变的新版，用户点了才装。

2.9.6 发布过的版本不可以换文件。要改东西，就发一个新的版本号。

### 2.10 效果

2.10.1 效果必须用 WGSL 着色器写。写法见 [WGSL 参考](wgsl.md)。

2.10.2 着色器里的每个循环必须有固定的上限。例如 `for (var i = 0; i < min(n, 64); i++)`。

2.10.3 效果必须在 Windows 和 Mac 上都能画出来。我们在两种系统上检查。

2.10.4 效果用默认参数时，建议一放上去就看得到变化。

### 2.11 动画预设和工程模板

2.11.1 预设必须是 `.baepreset` 或 `.ffx` 文件。

2.11.2 预设用到别的插件的效果时，必须写在清单的 `[dependencies]` 里。

2.11.3 模板必须是 `.baez` 或 `.bae` 文件。模板带素材时，必须用 `.baez`。

**警告**：直接另存的工程带着编辑历史和作者名，还有你删掉的素材。

2.11.4 模板必须用“文件 ▸ 整理工程(文件) ▸ 打包项目...”做出来。

2.11.5 模板里的图片、视频、声音和字体，你必须有权转发。

2.11.6 预设和模板不可以是 Adobe 或别人做的，除非许可证允许转发。

### 2.12 脚本工具

2.12.1 脚本必须是能读的源代码。不可以压缩、混淆，也不可以用 `.jsxbin`。

2.12.2 脚本要做的事必须写在 `[permissions]` 里。没有写的事，BAE 不让它做。

2.12.3 `[permissions]` 里不可以写用不到的权限。

2.12.4 脚本要上网时，必须写明每一个网址。说明里必须写清楚传什么、为什么传。

2.12.5 每个命令必须有 `schema` 文件。命令没有参数时，照样例写。

2.12.6 每个命令必须写 `menu = "Animation/Script Tools"`。不写这一行，菜单里就没有它。

2.12.7 装插件时不会运行任何东西。插件不可以要求用户另外运行安装脚本。

### 2.13 看不到源码的插件

这一节管 `.aex`、`.plugin`、`.jsxbin`，和压缩过的 CEP 扩展。它们现在只能登记。

2.13.1 必须由作者本人登记，或者许可证写明可以转发。

2.13.2 作者必须证明自己是作者。用作者自己的仓库或官网证明。

2.13.3 收费的，或者要登录的，可以登记。市场里只放一个去官网的按钮，文件不经过我们。

2.13.4 破解的、改过的、绕过授权的，不可以登记。

2.13.5 必须写明支持哪些系统：Windows、Mac，或者两种都支持。

2.13.6 每一个版本都由人放行。市场不会自己收新版本，也不会自己更新。

**说明**：用户安装以前，会看到作者是谁，和“这里面有我们看不到的程序”。用户同意以后才能安装。有源码的插件优先，会标上“源码公开”。

## 3 步骤

只能登记的种类，直接做 3.4。

别的种类一共有五段。第 3.4 段和第 3.5 段只做一段：

- 3.4 填一张表。不会 git 的人用这个。**建议用它。**
- 3.5 自己开 PR。会 git 的人可以用这个。

### 3.1 做插件文件夹

已经有插件文件夹时，从第 4 步开始。

1. 下载 [samples.zip](https://github.com/FELIXDAD/BetterEffects/raw/main/docs/plugins/samples.zip)。
   → 你应该看到一个文件 `samples.zip`。
2. 解压它。
   → 你应该看到四个文件夹：`soft-tint`（效果）、`soft-start`（动画预设）、`plain-title`（工程模板）、`number-layers`（脚本工具）。
3. 把你要的那一个文件夹，复制到一个新建的空文件夹里。
   → 你应该看到空文件夹里只有这一个插件文件夹。
4. 用文字编辑器打开插件文件夹里的 `bae-plugin.toml`。
   → 你应该看到第一行是 `schema_version = 1`。

**警告**：插件编号和效果编号发布以后不可以改。改了，用户的旧工程就找不到你的效果。

5. 把 `id` 改成你的插件编号，照 2.3 写。
6. 改 `name`、`description`、`authors` 和 `license`，照 2.4 和 2.8 写。
7. 改 `[market]` 里的 `category`、`about` 和 `repository`，照 2.2 和 2.5 写。
8. 把你做的效果、预设、模板或脚本放进插件文件夹，替换样例里的那一个。
   - 效果和脚本要写代码。不会写时，让 AI 来做，见 0.5。
   - 预设和模板不用写代码，在 BAE 里做好、存出来就行，见附录 B.2 和 B.3。
9. 改清单里 `[[effect]]`、`[[preset]]`、`[[template]]` 或 `[[command]]` 那一段，写你自己的文件和名字。
10. 保存清单。
    → 你应该在清单里查找不到 `com.example`、`Example Studio` 和 `github.com/example/`。
11. 把你的封面图存成 `images/cover.jpg`，替换样例的图。
    - 还没有封面图时，先留着样例的图。做完 3.2 的第 7 步，你就有画面了。那时换上封面，再从 3.2 的第 4 步做起。
12. 把许可证全文存成 `LICENSE`。用 MIT 时，只改里面的年份和名字。
    → 你应该看到 `LICENSE` 里是你的名字，不是 `Example Studio`。
13. 打开 `locales/zh-CN.toml`，写中文名字和中文说明，然后保存。
    → 你应该看到插件文件夹里有这些：

```text
soft-tint/
  bae-plugin.toml          清单
  LICENSE                  许可证全文
  images/cover.jpg         封面
  locales/zh-CN.toml       译文
  shaders/soft_tint.wgsl   你的内容（这里是效果的着色器）
```

### 3.2 自检和打包

1. 打开终端，进入放着插件文件夹的那个文件夹。
   - Mac：打开“终端”，输入 `cd` 和一个空格，把那个文件夹拖进窗口，按回车。
   - Windows：在资源管理器里打开那个文件夹，在地址栏输入 `powershell`，按回车。

   → 你应该看到一个能输入命令的窗口。

2. 复制下面的一行，粘贴，按回车。它让 `bae` 这个词能用。

   Mac：

   ```sh
   bae() { /Applications/BAE.app/Contents/MacOS/bae "$@"; }
   ```

   Windows（把路径换成你解压 BAE 的地方）：

   ```powershell
   function bae { [Console]::OutputEncoding = [Text.Encoding]::UTF8; & "C:\BAE\bae.exe" @args | Out-Host }
   ```

   → 你应该看到命令没有报错。

   **注意**：关掉窗口以后，这一行就失效了。打开新窗口时，再做一次。

3. 看一下 BAE 的版本。

   ```sh
   bae --version
   ```

   → 你应该看到 `bae 0.2.11`，或者更大的数。

4. 检查插件文件夹。

   ```sh
   bae plugin check soft-tint
   ```

   → 你应该看到 `ok`，下面没有别的话：

   ```text
   soft-tint: ok — com.example.soft-tint 1.0.0 (API 1.0), effects: com.example.soft-tint/soft-tint
   ```

   → 如果看到 `failed`，或者“下面这些要改”，查[第 7 节](#7-出错对照)，改好，再做这一步。

5. 打包。

   ```sh
   bae plugin pack soft-tint
   ```

   → 你应该看到两个新文件的名字：

   ```text
   ./com.example.soft-tint-1.0.0.baeplugin
     size   34392
     sha256 e8a03675d4a0ff8e50b7fb26cf1e553be05b11f6a1798b2bfeca9ac4e434e357
   ./bae-plugin.json
   两个文件一起放进 Release：别人从你的仓库安装，靠的是小的那个。
   ```

   **说明**：`size` 和 `sha256` 后面的数，每个插件都不一样。

   **注意**：不可以改这两个文件的名字，也不可以改里面的内容。

6. 装上你的发布包，试一试。

   ```sh
   bae plugin install com.example.soft-tint-1.0.0.baeplugin
   ```

   → 你应该看到：

   ```text
   已安装 柔和染色 1.0.0。
   BAE 启动时会加载它。BAE 已经开着的，在“首选项 > 插件和脚本文件夹”里点“重新查找”。
   ```

   → 如果插件带脚本，你会先看到它能做什么，和一行带 `--approve` 的命令。复制那一行，粘贴，按回车。

7. 打开 BAE，在 0.1.1 写的地方找到你的插件，用一次。
   → 你应该看到它做出和封面一样的结果。

8. 卸载试装的插件。

   ```sh
   bae plugin remove com.example.soft-tint
   ```

   → 你应该看到：`已卸载 柔和染色。用到它的工程不受影响，参数都还在。`

   **说明**：不卸载的话，以后从 GitHub 或市场安装会被拦下，见 E22。

### 3.3 发布到你的仓库

1. 在 GitHub 上[新建一个仓库](https://github.com/new)。**Repository name** 填 3.1 第 7 步写的那个仓库名，选 **Public**，点最下面的 **Create repository**。
   → 你应该看到新仓库的页面。
2. 在页面上面的 **Quick setup** 那一块里，点 **uploading an existing file**。把插件文件夹**里面**的全部文件拖进去。点 **Commit changes**。
   → 你应该看到 `bae-plugin.toml` 在仓库的最上面一层。
3. 点仓库页面右边的 **Releases**，再点 **Create a new release**。
   → 你应该看到一张发布用的表。
4. 点 **Choose a tag**，输入 `v1.0.0`，点 **Create new tag**。
   → 你应该看到标签的位置写着 `v1.0.0`。

   **注意**：标签里的数必须和清单里的 `version` 一样，见 2.9.2。

5. 把打包得到的**两个文件**一起拖进 **Attach binaries** 那个框。
   → 你应该看到两行：`com.example.soft-tint-1.0.0.baeplugin` 和 `bae-plugin.json`。

   **警告**：发布以后不可以换这两个文件。换了，装过的和没装的用户都会出错。

6. 点 **Publish release**。
   → 你应该看到 **Assets** 下面有那两个文件。
7. 从你的仓库安装一次。`example/soft-tint` 换成你的用户名和仓库名。

   ```sh
   bae plugin install example/soft-tint
   ```

   → 你应该看到 `已安装 柔和染色 1.0.0。`
8. 再卸载一次，命令和 3.2 的第 8 步一样。

第 4 步到第 6 步是这样（示意图，不是截图）：

<img src="images/release-files.webp" width="720" alt="示意图：标签写 v1.0.0；附件里有 com.example.soft-tint-1.0.0.baeplugin 和 bae-plugin.json 两个文件；最后点 Publish release">

**说明**：做到这里，别人已经能用你的仓库地址安装了。要在市场里搜得到，接着做 3.4 或 3.5。

### 3.4 提交，办法 A：填表

1. 打开[提交插件](https://github.com/FELIXDAD/BetterEffects/issues/new?template=submit-plugin.yml)。
   → 你应该看到一张表，标题是“提交插件”。
2. 从上到下填：种类、分类、仓库地址、版本号、许可证、源码。
   - 分类从[种类全表](market-kinds.md)里选，写编号。
   - 版本号写 Release 的标签，例如 `v1.0.0`。
   - 只能登记的种类没有发布包时，仓库地址写介绍它的网页，版本号不用填。
3. 看每一条勾选，符合的就勾上。
4. 点最下面的 **Create**。
   → 你应该看到一个新的 issue，上面有你填的内容。
5. 等我们回复。目录文件由我们来写，你不用再做什么。

表的前半部分是这样：

<img src="images/form.webp" width="720" alt="提交插件的表：种类、分类、仓库地址、版本号、许可证、源码">

### 3.5 提交，办法 B：自己开 PR

做了 3.4，就不要做这一段。只能登记的种类，也不要做这一段。

1. 打开 [BAE 仓库](https://github.com/FELIXDAD/BetterEffects)，点 **Fork**，去掉 **Copy the `main` branch only** 的勾，点 **Create fork**。
   → 你应该看到你名下的 `BetterEffects`。
2. 把你的 fork 取到电脑上，只取 `market` 文件夹。

   ```sh
   git clone --branch dev --depth 1 --filter=blob:none --sparse https://github.com/example/BetterEffects
   cd BetterEffects
   git sparse-checkout set market
   ```

   → 你应该看到文件夹 `market/entries`。
3. 新建一个分支。

   ```sh
   git switch -c market/com.example.soft-tint
   ```

4. 写目录文件。第一个是你电脑上的发布包，第二个是它在 Release 里的下载地址。

   ```sh
   bae plugin release-entry ../com.example.soft-tint-1.0.0.baeplugin --url https://github.com/example/soft-tint/releases/download/v1.0.0/com.example.soft-tint-1.0.0.baeplugin
   ```

   → 你应该看到：`柔和染色 1.0.0 已写进 market/entries/com.example.soft-tint.json`
5. 提交这两处，推上去。

   ```sh
   git add market/entries/com.example.soft-tint.json market/pictures
   git commit -m "market: add Soft Tint"
   git push -u origin market/com.example.soft-tint
   ```

   **注意**：不可以改别的文件。
6. 开 PR，目标分支选 `dev`。用这个地址，把 `example` 换成你的用户名：

   ```text
   https://github.com/FELIXDAD/BetterEffects/compare/dev...example:BetterEffects:market/com.example.soft-tint?expand=1&template=market.md
   ```

   → 你应该看到 PR 的说明里有一张检查单。
7. 填好检查单，点 **Create pull request**。
   → 你应该看到新的 PR。检查结果会出现在它下面。

**说明**：以后的新版本，市场自己到你的仓库来收。不想要时，第 4 步的命令后面加 `--no-follow`。

## 4 怎么审

### 4.1 机器检查什么

4.1.1 目录文件：写齐没有，名字有没有和别人相同。

4.1.2 发布包：大小、指纹、许可证和目录文件是不是一样。

4.1.3 安装：在 Windows 和 Mac 上各装一次、卸一次。

4.1.4 画面：每个效果画一帧，每个预设加到一个图层上，每个模板打开一次。

### 4.2 人看什么

4.2.1 效果、预设、模板：说明和图是不是和它做的事一致。

4.2.2 脚本工具：从头到尾看一遍源代码。写明看的是哪一版。

4.2.3 用表提交的插件，由人先看。在那以前，我们不运行里面的任何东西。

### 4.3 结果有哪几种

| 结果 | 意思 | 你做什么 |
|---|---|---|
| 收下 | 插件上架了。 | 什么都不用做。 |
| 要改 | 有几条不符合规定。回复里写着条号。 | 改好，发一个新版本，在原来的地方回复。 |
| 已登记 | 我们记下了。能装它的 BAE 版本还没有出。 | 等。我们会在原来的地方告诉你。 |
| 不收 | 它在[第 6 节](#6-不收什么)里。回复里写着是哪一条。 | 你仍然可以让别人从你的仓库安装。 |

4.3.1 每一份提交都会得到回复。我们不承诺要几天。

4.3.2 收下以后，我们给市场的目录签名，再发布目录。用户下次打开插件市场时，会看到你的插件。

## 5 更新和撤下

### 5.1 发新版本

1. 改 `version`，照 2.9 写。
2. 改 `changes`，写这一版改了什么。
3. 做 3.2。
4. 把改过的源文件传到你的仓库。
5. 做 3.3 的第 3 步到第 6 步，标签用新的版本号。
   → 你不用再提交。市场每小时到你的仓库看一次。

**说明**：电脑上还装着上一版时，`bae plugin check` 会拿两版来比。效果改过，版本却只升了后面的数，它会提醒你，见 E10。

### 5.2 哪些要等人看

5.2.1 下面全部符合时，市场自己收下新版本：

- 版本号比现在的大。
- 插件编号、名字、分类和许可证没有变。
- 权限没有变多。
- 没有脚本。
- 4.1 的检查全部通过。

5.2.2 新版本带脚本、权限变多，或者改了名字、分类、许可证时，要等人看过才收。你不用再提交。

5.2.3 插件编号变了，就是另一个插件。从 3.4 重新提交。

5.2.4 同一个版本连着三次没有通过，市场就不再试。改好以后，发一个更大的版本号。

### 5.3 撤下

5.3.1 要撤下你的插件，开一个 [issue](https://github.com/FELIXDAD/BetterEffects/issues/new)，写插件编号和原因。

5.3.2 撤下以后，没有人能再从市场安装。已经装了的用户照常使用。

5.3.3 发现插件有害时，我们直接撤下，并在用户的 BAE 里停用它。用户会看到原因。

## 6 不收什么

6.1 BAE 自己的原生插件：`.dll`、`.dylib`、`.so`。

6.2 发布包里的程序和看不懂的脚本：`.exe`、`.jsxbin`、压缩过的、混淆过的。`.aex` 和 `.plugin` 照 2.13 登记。

6.3 破解的插件，或者从收费插件里拆出来的东西。

6.4 Adobe 或别人的图标、素材、字体、预设、模板，除非许可证允许转发。

6.5 没有写许可证的插件，或者许可证不允许转发的插件。2.13.3 的除外。

6.6 名字或样子让人以为是别人产品的插件。

6.7 偷偷收集或传出信息的插件。

6.8 要用户另外运行安装脚本的插件。

## 7 出错对照

左边是 BAE 或检查结果说的话，右边是改法。`…` 的地方是你自己的名字。

### 7.1 检查和打包时

| 编号 | 你看到 | 你做什么 |
|---|---|---|
| E1 | `cannot read the manifest`，或“这不是 BAE 插件：里面没有 bae-plugin.toml” | 命令后面写插件文件夹的名字。清单要在它的最上面一层（2.1.1）。 |
| E2 | `unknown field …, expected one of …` | 这个键写错了。改成后面列出的一个（2.2.3）。前面的两个数是行和列。 |
| E3 | `missing field …` | 补上这个键。 |
| E4 | `file … does not exist in the package` | 把这个文件放进去，或者改清单里的位置。写了封面，图就要在。 |
| E5 | `plugin id segment … must match …` | 编号只用小写字母、数字和 `-`（2.3.2）。 |
| E6 | `invalid version …` | 版本号写三个数，例如 `1.0.0`（2.9.1）。 |
| E7 | `[market]: unknown category …` | 用 2.5.1 的一个词。 |
| E8 | “分类不对，或者没写分类” | 用 2.5.3 的一个词。 |
| E9 | `effect "…": …`，前面是 `.wgsl` 文件和行号 | 着色器写错了。改那一行（2.10.1）。 |
| E10 | “着色器或参数改过（或者没有了），版本却只升了小号” | 用两版画同一帧。画面一样，不用改。画面不一样，改成它写的版本号（2.9.3）。 |
| E11 | `this loop has no limit that can be worked out` | 给循环写固定的上限（2.10.2）。 |
| E12 | “该写英文名的地方写了中文” | 清单里写英文名，译文里写中文名（2.4.1）。 |
| E13 | “没有中文名” | 只是提醒。在译文里补上（2.4.2）。 |
| E14 | “要上架还缺：`license`, `description`, `authors`, `cover`” | 补上列出的键（2.2.1）。 |
| E15 | “这些预设用到了别的插件的效果” | 在 `[dependencies]` 里写那个插件（2.11.2）。 |
| E16 | “写的菜单位置不起作用了” | 只是提醒。把 `menu` 改成 `"Animation/Script Tools"`（2.12.6）。 |
| E17 | “里面的‘…’不是插件可以带的文件” | 从插件文件夹里拿走它（2.6.1）。 |
| E18 | “文件名‘…’在有的系统上不能用” | 改文件名（2.6.3）。 |
| E19 | `it is for a newer BAE than …` | `api` 写 `"1.0"`（2.2.1），或者更新 BAE。 |
| E26 | `param "…": default … is outside range […]` | 改 `default` 或 `range`，让默认值在范围里面。 |

### 7.2 安装和发布时

| 编号 | 你看到 | 你做什么 |
|---|---|---|
| E20 | “GitHub 上看不到 …” | 看名字对不对，仓库是不是公开（2.1.3）。 |
| E21 | “这个 Release 叫 …，里面的插件写的却是 …” | 标签和 `version` 要一样（2.9.2）。发一个新版本。 |
| E22 | “‘…’已经装过，来自 …。请先卸载那一个” | 运行 `bae plugin remove 〈插件编号〉`，再装一次。 |
| E23 | “安装包和它的 Release 里写的不一样” | 两个文件不是同一次打包的。重新打包，发一个新版本（2.9.6）。 |
| E24 | “… 还没有发布过 Release，没有东西可装” | 仓库里还没有 Release。做 3.3。 |
| E25 | “它带有脚本，能够：…” | 这不是错。看完，运行它写的带 `--approve` 的命令。 |

### 7.3 写目录文件和检查 PR 时

| 编号 | 你看到 | 你做什么 |
|---|---|---|
| E30 | “这个包还缺：LICENSE” | 把许可证全文放进插件文件夹（2.8.1）。 |
| E31 | “这个包还缺：[market]” | 清单里加 `[market]` 那一段（2.2.1）。 |
| E32 | “这个包还缺：… with at most 400 KB” | 把图缩小到 400 KB 以内（2.7.2）。 |
| E33 | “这个包还缺：an address that begins with https://” | `--url` 写 Release 里那个文件的下载地址。 |
| E34 | `` `repository`: where its source is …`` | 清单里写 `repository`（2.2.1）。 |
| E35 | `… is called “…”, too` | 市场里有同名的插件。换一个名字（2.4.3）。 |
| E36 | `the name is, or contains, that of somebody else's product` | 换一个名字（2.4.4）。 |
| E37 | `… is published and cannot become another file` | 发一个新版本，不要换旧的（2.9.6）。 |
| E38 | `packages are kept in a release on GitHub` | 发布包要放在你仓库的 Release 里（3.3）。 |
| E39 | `with its first values it changes nothing one could see` | 把默认值调到看得见变化（2.10.4）。 |

改了发布包里的任何东西，都要重新打包，换一个新的版本号，再发布一次。

## 8 BAE 扩展

BAE 扩展给 BAE 本身加功能。它有两种：

| 种类 | 做什么 | 例子 |
|---|---|---|
| 加面板 | 在“窗口 ▸ 扩展”里多一个面板 | 节点图编辑器 |
| 换工具 | 换掉 BAE 自带的一样工具 | 把钢笔换成 B 样条的画法 |

8.1 BAE 扩展现在只登记。能安装扩展的 BAE 版本出来以后，我们再上架。

8.2 清单的写法和接口还没有定。不要先照猜的写法做发布包。

8.3 现在就可以登记。做 3.4，种类选“BAE 扩展：加面板”或“BAE 扩展：换工具”。

8.4 登记时必须写明要用哪些能力。从下面选：

| 能力 | 意思 |
|---|---|
| 读 | 现在的合成、选中的图层和效果、参数、关键帧、时间 |
| 改 | 运行 BAE 的命令。每次改动都能撤销 |
| 看 | 要某个图层或效果的一帧画面 |
| 做效果 | 交一份着色器和参数表，得到一个真的效果 |
| 存 | 把扩展自己的数据存进工程 |

8.5 换工具的，必须写明换哪一处，和画出来的结果存成什么。第一批只开放一处：钢笔和遮罩路径的绘制、编辑。

8.6 第 6 节对扩展一样有效。原生代码不收。

## 附录 A 提交前检查单

- [ ] `bae plugin check` 只说 `ok`，没有别的话（3.2）。
- [ ] 我自己装过、用过一次（3.2）。
- [ ] 编号不会再改，前 31 个字节是唯一的（2.3）。
- [ ] `repository` 是我的公开仓库（2.2.1）。
- [ ] 有 `LICENSE` 文件，和清单里写的是同一种（2.8）。
- [ ] 封面是用这个插件做的，不超过 400 KB（2.7）。
- [ ] 里面的每一样都是我做的，或者许可证允许转发（2.8.5）。
- [ ] 图和文件里没有我的用户名和路径（2.6.5）。
- [ ] Release 的标签是 `v` 加版本号（2.9.2）。
- [ ] 两个文件都在 Release 里（3.3）。
- [ ] 从我的仓库能装上（3.3）。

## 附录 B 最小样例

四个样例都在 [samples.zip](https://github.com/FELIXDAD/BetterEffects/raw/main/docs/plugins/samples.zip) 里，也可以[在网页上看](samples)。它们都用 BAE 0.2.11 检查、打包、安装过。

每个样例都有 `LICENSE`、`images/cover.jpg` 和 `locales/zh-CN.toml`。下面只写不一样的部分。

### B.1 效果：`soft-tint`

`bae-plugin.toml`：

```toml
schema_version = 1

[plugin]
id = "com.example.soft-tint"
version = "1.0.0"
api = "1.0"
name = "Soft Tint"
description = "Tints the picture with one color."
authors = ["Example Studio"]
license = "MIT"

[market]
category = "color"
tags = ["tint", "color", "mood"]
cover = "images/cover.jpg"
about = "Mixes one color into the picture and keeps light and dark as they are."
changes = "First version."
repository = "https://github.com/example/soft-tint"

[[effect]]
id = "soft-tint"
name = "Soft Tint"
category = "Color Correction"
implementation = "wgsl"
shader = "shaders/soft_tint.wgsl"

[[effect.param]]
id = 1
key = "tint"
type = "color"
name = "Tint Color"
default = [1.0, 0.45, 0.2]

[[effect.param]]
id = 2
key = "amount"
type = "float"
name = "Amount"
default = 60.0
range = [0.0, 100.0]
display = "percent"
```

`shaders/soft_tint.wgsl`：

```wgsl
fn soft_tint(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let s = bae_unpremultiply(c);
    let light = dot(s.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let tinted = mix(s.rgb, params.tint.rgb * light * 1.6, params.amount / 100.0);
    return bae_premultiply(vec4<f32>(tinted, s.a));
}
```

`locales/zh-CN.toml`：

```toml
[plugin]
name = "柔和染色"
description = "给画面染上一种颜色。"

[effect.soft-tint]
name = "柔和染色"

[effect.soft-tint.params]
tint = "染色颜色"
amount = "数量"

[market]
about = "把一种颜色混进画面，亮的还是亮，暗的还是暗。"
changes = "第一版。"
tags = ["染色", "调色", "氛围"]
```

### B.2 动画预设：`soft-start`

`[plugin]` 和 `[market]` 照 B.1 写，`category` 写 `"motion"`。`[[effect]]` 那几段换成：

```toml
[[preset]]
id = "soft-start"
name = "Soft Start"
file = "presets/soft-start.baepreset"
description = "The layer fades in from where it begins."
```

`presets/soft-start.baepreset` 是在 BAE 里存出来的：选中做好的图层，用“动画 ▸ 保存动画预设...”。

### B.3 工程模板：`plain-title`

`category` 写 `"template"`。`[[effect]]` 那几段换成：

```toml
[[template]]
id = "plain-title"
name = "Plain Title"
file = "templates/plain-title.baez"
description = "One title, 1920 x 1080, 25 fps."
```

`templates/plain-title.baez` 用“文件 ▸ 整理工程(文件) ▸ 打包项目...”做出来（2.11.4）。

### B.4 脚本工具：`number-layers`

`category` 写 `"workflow"`。`[[effect]]` 那几段换成：

```toml
[script]
entry = "scripts/main.js"

[permissions]
project = "write"

[[command]]
id = "number"
name = "Number Layers"
implementation = "script"
entry = "number"
schema = "schemas/number.json"
menu = "Animation/Script Tools"
description = "Names the selected layers 1, 2, 3 from top to bottom."
```

`scripts/main.js`：

```js
import { app, CompItem } from "bae";

export function number() {
  const comp = app.project.activeItem;
  if (!(comp instanceof CompItem)) throw new Error("Open a composition first.");
  const layers = [...comp.selectedLayers].sort((a, b) => a.index - b.index);
  if (!layers.length) throw new Error("Select a layer first.");
  layers.forEach((layer, n) => { layer.name = String(n + 1); });
  return { named: layers.length };
}
```

`schemas/number.json`，命令没有参数时就这样写：

```json
{
  "type": "object",
  "properties": {},
  "additionalProperties": false
}
```

## 附录 C 改版记录

| 指南版本 | 日期 | 改了什么 |
|---|---|---|
| 1.0 | 2026-12-30 | 第一版。效果、转场、动画预设、工程模板、脚本工具能提交。别的种类先登记。 |

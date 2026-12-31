<p><a href="README.md">← 使用文档</a></p>

# 上手：做一条十秒的日出短片

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-film-1.webp" alt="做好的短片：天还黑着，太阳从山后升起，天慢慢亮了，标题“山那边，天亮了”一个字一个字出现" width="800">
</p>

天还黑着，太阳从山后升起来，标题一个字一个字出现。从空白项目做到能发出去的 mp4，一共 15 步。没用过 AE 也能做，照着点就行。

**先下载练习包：[日出练习.zip](https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/sunrise-practice-1.zip)**（0.2 MB）。解压以后有两样东西：

- `素材`：六张图，马上要用。
- `日出-做好的.bae`：做完的样子。哪一步对不上，打开它看看。

BAE 还没装的，先看[下载和第一次打开](install.md)。截图是 Windows 版。在 Mac 上，按键里的 Ctrl 换成 ⌘，Alt 换成 ⌥；笔记本按 F2、F9 要带上 fn，End 是 fn+→。

**目录**　[搭画面](#搭画面)　·　[让太阳升起来](#让太阳升起来)　·　[天亮](#天亮)　·　[让山动起来](#让山动起来)　·　[加标题](#加标题)　·　[导出](#导出)

## 搭画面

### 1. 新建项目和合成

打开 BAE，点**新建项目**，再按 **Ctrl+N**（合成 ▸ 新建合成…）。

① 名称写“日出”。② 别的都不用改，默认就是 1920×1080、每秒 30 帧、10 秒，点**确定**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-01-comp-2.webp" alt="“合成设置”窗口：名称写着“日出”，下面是默认的 1920×1080、30 帧、10 秒" width="640">

合成是一块带时间的画布，图片和文字都放在它里面。

### 2. 导入素材

按 **Ctrl+I**（文件 ▸ 导入 ▸ 文件…），打开练习包里的“素材”文件夹，六张图全选，点**导入**。它们会列在左边的“项目”面板里。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-02-import-2.webp" alt="“项目”面板里列着合成“日出”和六张图：树林、近山、中山、远山、太阳、天空" width="680">

### 3. 拖进时间轴

① 按住 Ctrl，把“1-树林”到“6-天空”从上到下点一遍，六张都选中。② 松开 Ctrl，按住其中一张往下拖，在时间轴里松手。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-03-layers-1.webp" alt="六张图从“项目”面板拖进了下面的时间轴，画面里出现了日出的山" width="100%">

时间轴里排在上面的，画面里就在前面。文件名编好了号，拖进来顺序正好：树林最近，天空最远。

## 让太阳升起来

### 4. 记下起点

现在时间停在 0 秒。

① 在时间轴里点“5-太阳”，按 **P**，它下面多出一行“位置”。② 点第二个蓝色数字，改成 `700`，按回车，太阳躲到山后面去了。③ 点“位置”前面的秒表。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-04-sun0-1.webp" alt="时间轴：选中“5-太阳”，位置的第二个数字是 700，秒表点亮了，0 秒处有一个菱形" width="820">

右边 0 秒的地方出现一个菱形，这就是**关键帧**：记住这一刻太阳在哪。

### 5. 记下终点

① 点左上角的蓝色时间，输入 `600`，按回车，就到了第 6 秒。② 把刚才的 `700` 改成 `420`。③ 第二个关键帧自己出来了。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-05-sun6-2.webp" alt="时间在 6 秒，位置的第二个数字是 420，太阳升到了山顶上，时间轴里有两个关键帧" width="100%">

左右拖一下时间轴上的蓝色指示器，太阳会跟着升降。中间的每一帧，BAE 都替你算好了。

### 6. 慢慢起步，慢慢停下

① 点“位置”这两个字，两个关键帧一起选中。② 按 **F9**，菱形变成沙漏。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-06-ease-1.webp" alt="时间轴里太阳的两个关键帧变成了沙漏形" width="820">

这叫**缓动**。没有它，太阳像被人一把拽上去的，说走就走，说停就停。

### 7. 给太阳加光

还选着“5-太阳”。

① 点开右边的“效果和预设”，搜 `发光`。② 双击“风格化”下面的**发光**。③ 左边会出现它的参数，改三个：发光半径 `250`，发光强度 `1.5`，合成原始项目选**顶端**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-07-glow-2.webp" alt="左边是搜到的“发光”，中间是“发光”的参数，右边太阳周围多了一圈柔和的光" width="100%">

## 天亮

### 8. 盖一层夜色

点左上角的时间，输入 `0`，回到开头。再点一下时间轴最下面的空白处，什么都别选着，新图层才会放在最上面。

按 **Ctrl+Y**（图层 ▸ 新建 ▸ 纯色…）。① 名称写“夜色”。② 点颜色方块。③ 输入 `21306B`。④ 两个窗口都点**确定**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-08-solid-1.webp" alt="“纯色设置”窗口上面开着选颜色的窗口，颜色是深蓝 21306B" width="640">

### 9. 让山透出来

画面全蓝了，别急。

① 点时间轴底部的“切换开关/模式”，图层名字右边换成了“模式”这一列。② 把“夜色”的**正常**改成**相乘**。山又出来了，像在夜里。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-09-multiply-1.webp" alt="“夜色”的模式是“相乘”，画面变成了夜里的山" width="100%">

### 10. 天慢慢亮起来

① 点“夜色”，按 **T**，出现“不透明度”，点它前面的秒表。② 到第 6 秒（点时间，输入 `600`），把 `100` 改成 `0`。最后点“不透明度”这几个字，按 **F9**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-10-fade-1.webp" alt="第 3 秒：夜色淡了一半，太阳刚从山后露出头" width="100%">

现在拖一下指示器：太阳一边升，天一边亮。图里是第 3 秒。

## 让山动起来

### 11. 近的走得快，远的走得慢

坐车看窗外，近处的树飞快往后退，远处的山几乎不动。让四层走不同的距离，平平的几张图就有了远近。

① 回到 0 秒。点“1-树林”，按住 Shift 再点“4-远山”，按 **Alt+Shift+P**，四层的位置一起打上关键帧。② 按 **F2** 取消选中，按 **End** 跳到最后一帧。③ 四个“位置”的第一个数，从上到下改成 `820`、`870`、`910`、`940`。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-11-drift-2.webp" alt="最后一帧：树林、近山、中山、远山的位置分别是 820、870、910、940，每层都有两个关键帧" width="100%">

时间轴放不下的话，把它上面那条分隔线往上拖。

## 加标题

### 12. 写字

① 到第 6 秒，按 **Ctrl+T**，在画面上方点一下，输入“山那边，天亮了”，再点工具栏左边的箭头，打字就结束了。② 右边的“属性”面板里：字体选**微软雅黑**（Mac 上选苹方），大小 `96`，字距 `200`，点**居中对齐**，位置改成 `960`、`220`。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-12-title-2.webp" alt="画面上方是标题“山那边，天亮了”，右边“属性”面板里是它的字体、大小、字距、对齐和位置" width="100%">

### 13. 一个字一个字出现

① 点标题图层最左边的小箭头展开它，点“文本”右边的**动画**，选**不透明度**。② 依次展开“文本”“动画制作工具 1”“范围选择器 1”，把最下面的“不透明度”改成 `0`，字都看不见了。③ 到第 4 秒（输入 `400`），点“起始”前面的秒表；再到 6 秒 15 帧（输入 `615`），把“起始”的 `0` 改成 `100`。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-13-letters-1.webp" alt="第 5 秒 15 帧：“山那边，”已经出来，“天”正在浮现；时间轴里“起始”有两个关键帧" width="100%">

不透明度 0 是“藏起来”，范围选择器管“藏哪几个字”。起始从 0 走到 100，藏着的字就一个个放出来了。

## 导出

### 14. 看一遍，存一下

按**空格**播放，再按一次停下。第一遍要边画边放，会慢一点。① 时间轴上的绿条铺满以后，就是正常速度。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-14-play-1.webp" alt="做好的短片：画面里太阳升到山顶，标题完整，时间轴上的绿条铺满了" width="100%">

按 **Ctrl+S** 保存。平时也多按几下。

### 15. 导出 mp4

按 **Ctrl+M**（合成 ▸ 添加到渲染队列，Mac 是 ⌃⌘M）。① 点“输出到”后面的蓝字，选存在哪。② 点**渲染**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/start-15-queue-1.webp" alt="“渲染队列”面板：“日出”已加入队列，输出模块是 H.264，右边是“渲染”按钮" width="100%">

默认就是 H.264 的 mp4，微信、B 站都能直接发。进度条走完，你的第一条片子就做好了。

## 接着玩

- 把“夜色”换成别的颜色，或者让太阳晚一点升。
- 双击一下就能用的动画：[动画预设](animation-presets.md)。
- 想要更多效果和预设：[插件市场](plugin-market.md)（0.2.7 起）。
- 让一样东西跟着另一样动：[表达式](expression-reference.md)。
- 手上有 AE 工程：[直接打开 .aep](ae-interop.md)。

---

<p align="center">
  <a href="install.md">← 下载和第一次打开</a>　·　<a href="README.md">使用文档</a>　·　<a href="shortcuts.md">键盘快捷键 →</a>
</p>

<p><a href="online-tutorials.md">← 跟着做</a></p>

# 会呼吸的标志

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-film-1.webp" alt="做好的标志动画：圆环画了一圈，天空、太阳、三层山和雾一层层升起来，出现名字，太阳轻轻地一大一小" width="800">
</p>

标志在 Illustrator 里画好了，想让它动起来。复制、粘贴，每一块自己就是一层，不用拆图、不用描边。一共 6 步。

**先下载练习包：[标志练习.zip](https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-practice-1.zip)**（0.7 MB）。解压以后有：

- `山岚.ai`：标志的原稿。
- `山岚-贴好的.bae`：没装 Illustrator 的，打开它，从第 2 步做起。
- `山岚-做好的.bae`：做完的样子。

第一次用 BAE 的，先做一遍[上手](in-app-tutorials.md)。这篇照 **BAE 0.2.11** 写，更新的版本也一样。截图是 Windows 版。在 Mac 上，按键里的 Ctrl 换成 ⌘，Alt 换成 ⌥；笔记本按 F9 要带上 fn。

**目录**　[拿过来](#拿过来)　·　[动起来](#动起来)　·　[活起来](#活起来)　·　[导出](#导出)

## 拿过来

### 1. 从 Illustrator 粘贴

先在 BAE 里新建项目，按 **Ctrl+N**：① 名称写“山岚”。② 持续时间输入 `600`，就是 6 秒。③ 点背景颜色的色块，输入 `F3EEE4`。④ 两个窗口都点**确定**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-01-comp-1.webp" alt="“合成设置”窗口上面开着选颜色的窗口，背景颜色是米白 F3EEE4" width="640">

再去 Illustrator 打开 `山岚.ai`，按 **Ctrl+A** 全选、**Ctrl+C** 复制。回到 BAE，按 **Ctrl+V**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-02-paste-1.webp" alt="粘贴以后：标志在画面正中，时间轴里有十一层，名字和 Illustrator 里的一样：圆环、雾、近山、中山、远山、太阳、天空" width="100%">

一共十一层，名字就是 Illustrator 里的名字。画面和原稿一样，而且都还能改：① 点“太阳”，它的大小、颜色都在右边。文字也还是文字，双击 SHAN LAN，就能换成你自己的名字。

> [!TIP]
> 装了 FMT 的，用 FMT 传过来也行。它不动剪贴板，一次能传好几块画板，一块画板就是一个合成。

## 动起来

### 2. 圆环，一笔画出来

① 点“圆环”左边的小箭头展开它，点“内容”右边的**添加**，选**修剪路径**。② 依次展开“内容”“修剪路径 1”，把“结束”改成 `0`，再点它前面的秒表。③ 到 1 秒 6 帧（点左上角的时间，输入 `106`），改回 `100`。④ 点“结束”这两个字，按 **F9**，两个关键帧变成沙漏的样子，就有了缓动。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-03-ring-1.webp" alt="圆环画了一半；时间轴里“结束”有两个关键帧" width="100%">

修剪路径管“这条线露出多少”。从 0 走到 100，线就像被人一笔画了出来。

### 3. 十层一起升起来

① 回到 0 秒，把“圆环”收起来。点最下面的“天空”，按住 **Shift** 点最上面一层，再按住 **Ctrl** 点一下“圆环”，把它去掉。**从下往上选**：下一步的“序列图层”按选的先后排，点反了，就是名字先上来、天空最后。

② 右边打开“效果和预设”，搜“升起”。③ 双击**升起进入**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-04-preset-2.webp" alt="十层都选中了，右边搜出“升起进入”" width="100%">

十层都会动了，一个关键帧都没打。这套“入场和出场”从 0.2.8 起自带，更早的版本先在**窗口 ▸ 插件市场**里装。

### 4. 一层接一层

现在它们是一起上来的。十层还选着：**动画 ▸ 关键帧辅助 ▸ 序列图层…**，① 勾上“重叠”，② 持续时间写 `525`，就是 5 秒 25 帧，点**确定**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-05-sequence-1.webp" alt="“序列图层”窗口：勾着“重叠”，持续时间写着 525" width="540">

每一层长 6 秒，和前一层重叠这么多，正好晚 5 帧上来。先有天，再有太阳、山、雾，最后是名字。

## 活起来

### 5. 太阳在呼吸

标志站定以后，留一点点动静，就不像一张图。

① 点“太阳”，按 **S**。② 按住 **Alt** 点“缩放”前面的秒表，把这一行贴进去：

```js
value * (1 + 0.05 * Math.sin(time * 3))
```

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-06-breath-1.webp" alt="太阳的“缩放”下面写着一行表达式，画面里太阳比原来大了一点点" width="100%">

`value` 是它本来的大小，`Math.sin` 让它一大一小来回走。`0.05` 是幅度，`3` 是快慢，改改看。

## 导出

### 6. 选一种带走

按**空格**看一遍，**Ctrl+S** 存一下，再按 **Ctrl+M** 加到渲染队列，① 点“输出到”后面的蓝字，选存在哪。② 点**渲染**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-07-queue-1.webp" alt="渲染队列里有一条“山岚”，标着“输出到”的蓝字和右边的“渲染”按钮" width="100%">

- **发出去看**：什么都不用改，默认就是 mp4。
- **叠在视频上**：点“输出模块”后面的蓝字，格式选 QuickTime；点**格式选项…**，视频编解码器选 Apple ProRes 4444。回来通道选 RGB + Alpha，颜色选**直接（无遮罩）**。背景的米白色不会带进去，只剩标志，放到别的软件里边上也干净。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/logo-08-alpha-1.webp" alt="“输出模块设置”窗口：格式 QuickTime，格式选项下面写着 Apple ProRes 4444，通道 RGB + Alpha，颜色“直接（无遮罩）”" width="560">

导出完了，左下角会说一声，点一下就打开文件在的地方（0.2.7 起）。

## 接着玩

- 换一个现成的动作：“入场和出场”里有 15 个，“弹入”“对焦进入”都合适。
- 把名字改成一个字一个字出来：[文字动画](in-app-tutorials.md#加标题)。
- 粘贴时哪些能改、哪些会变成图片：[从 Illustrator 粘贴图形](illustrator.md)。
- 把做好的标志放进片头：[接手别人的 AE 片头](tutorial-opener.md)。

---

<p align="center">
  <a href="in-app-tutorials.md">← 上手：十秒的日出</a>　·　<a href="online-tutorials.md">跟着做</a>　·　<a href="tutorial-opener.md">接手别人的 AE 片头 →</a>
</p>

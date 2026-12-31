<p><a href="online-tutorials.md">← 跟着做</a></p>

# 接手别人的 AE 片头

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-film-1.webp" alt="做好的片头：黄色的色条扫过，天台的照片展开，出现“08 天台的傍晚”，最后黄色盖满画面，写着“下周一见”" width="800">
</p>

一档节目每周一更新，片头是别人用 AE 做的。到第 8 期，要换颜色、换字、换照片，还想加一个收尾。直接打开那个 .aep 改，改完存回去，一共 9 步。

**先下载练习包：[片头练习.zip](https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-practice-1.zip)**（0.4 MB）。解压以后有：

- `片头.aep`：第 7 期的片头，AE 做的。
- `素材`：第 7 期和第 8 期的照片。
- `片头-做好的.aep`：做完的样子。

第一次用 BAE 的，先做一遍[上手](in-app-tutorials.md)。这篇照 **BAE 0.2.11** 写，更新的版本也一样。截图是 Windows 版。在 Mac 上，按键里的 Ctrl 换成 ⌘，Alt 换成 ⌥。

**目录**　[打开](#打开)　·　[换成第 8 期](#换成第-8-期)　·　[加一个收尾](#加一个收尾)　·　[存回去，导出](#存回去导出)

## 打开

### 1. 打开那个 .aep

按 **Ctrl+O**，选 `片头.aep`。图层、关键帧、表达式都进来了。

这台电脑没有的字体，BAE 会列给你看。点**确定**，先用别的字体顶着。原来的字体名都还记着，存回去给对方，还是他那套字。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-01-fonts-1.webp" alt="打开 .aep 以后，窗口里列出这台电脑缺少的两个字体；后面是读进来的图层和画面" width="100%">

## 换成第 8 期

### 2. 颜色，只改一处

① 点左上角的时间，输入 `400`，到第 4 秒，这时画面最全。② 在时间轴里点第一层“换这里的颜色”，按 **F3**。③ 左边点“颜色”后面的色块，输入 `E9A23B`，点**确定**。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-02-colour-1.webp" alt="选中第一层，左边是它的“颜色”，画面里的竖条、横线和圆点都从红色变成了黄色" width="100%">

竖条、横线、圆点一起变了。它们的颜色都用一行表达式指着这一层，别人搭好的，你接着用就行。

### 3. 换字

① 双击“07”那一层，输入 `08`。② 双击“街角的早晨”，输入 `天台的傍晚`。每次打完，点一下工具栏左边的箭头。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-03-words-1.webp" alt="画面上的数字变成了 08，标题变成了“天台的傍晚”" width="100%">

字体、字号、一个个出来的动画都没动，只换了内容。图层的名字也跟着字走。

### 4. 换照片

① 点回左上角的“项目”。② 按住 **Alt**，把“天台.jpg”拖到时间轴里“街角.jpg”那一层上，松手。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-04-picture-1.webp" alt="“天台.jpg”拖到“街角.jpg”那一层上，画面右边换成了傍晚的天台" width="100%">

照片换了，展开和慢慢推近的动画还是原来的。

## 加一个收尾

片尾缺一个结束的动作：让主色从右边盖过来，写上“下周一见”。

### 5. 铺一层颜色

按 **F2**，什么都别选着。① 双击工具栏里的**矩形**，铺满画面的一层就有了。② 工具栏上，“描边”后面的像素数改成 `0`。

最上面没多出“形状图层 1”？那是选着别的图层画的，画成了它的蒙版。按 **Ctrl+Z** 退回去，再从 **F2** 做起。

它现在是红的，也让它听第一层的：③ 在时间轴的搜索框里打“颜色”。④ 按住 **Alt**，点“填充 1”下面“颜色”前面的秒表。⑤ 把这一行贴进去，再点一下图层名：

```js
thisComp.layer("换这里的颜色").effect("主色")(1)
```

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-05-link-1.webp" alt="时间轴里搜出了“颜色”，填充的颜色下面写着一行表达式，画面变成了主色" width="100%">

以后换主色，这一层也跟着变。

### 6. 让它从右边滑进来

不用自己打关键帧，拿一个现成的。

① 清掉时间轴的搜索框，到 `410`，选中这一层按 **[**，它就从这里开始。② 右边打开“效果和预设”，搜“滑入”，双击**从右滑入**。③ 左边把“数量”下面的 `200` 改成 `1920`，正好一个画面宽。④ 按 **T**，按住 **Alt** 点“不透明度”前面的秒表，去掉淡入，它就是实实在在的一块。

“从右滑入”是自带的（0.2.8 起）。更早的版本，先在**窗口 ▸ 插件市场**里装“入场和出场”。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-06-slide-2.webp" alt="第 4 秒多：主色从右边盖过来一半；左边是预设的“时长”和“数量”" width="100%">

### 7. 下周一见

不用重新设字体。① 点“天台的傍晚”那一层，按 **Ctrl+D** 复制，再按 **Ctrl+Shift+]** 放到最上面。② 到 `313`，按 **[**。③ 到 `515`，双击它，输入 `下周一见`。④ 右边改大小 `190`，点**居中对齐**，位置改成 `960`、`610`。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-07-next-1.webp" alt="主色盖满画面，正中写着“下周一见”；右边是它的大小、对齐和位置" width="100%">

一个个出来的动画也跟着复制过来了。按**空格**从头看一遍。

## 存回去，导出

### 8. 存回 .aep

按 **Ctrl+S**，就存回原来的 `片头.aep`。

- 盖掉之前，BAE 先把要写的东西读一遍，和工程对上了才写。
- 旁边自动多了一份“片头 BAE 备份…”，是你动手之前的样子。

对方用 AE 打开，新加的图层、字体、滑入的动画都在，不用装 BAE，也不用装那个预设。他用的是旧版 AE，就用**文件 ▸ 另存为 ▸ 将副本另存为 25.x…**（测试，0.2.7 起），见[给旧版 AE 存一份](ae-interop.md#给旧版-ae-存一份副本测试)。

### 9. 一边导出，一边接着改

按 **Ctrl+M**。① 点“输出到”后面的蓝字，选存在哪。② 点**渲染**。③ 不用等它：点回“片头”，接着做第 9 期。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/opener-08-render-1.webp" alt="渲染队列正在导出，进度走了一小段；上面的颜色已经换成了第 9 期的绿色" width="100%">

正在导出的，是你点“渲染”那一刻的样子。后面怎么改，都不会跑进这一条里。

## 接着玩

- 第一层的颜色随便换几个，看整条片子跟着变。
- 自己的标志从 Illustrator 拿过来：[会呼吸的标志](tutorial-logo.md)。
- 存回 .aep 时哪些带得过去：[打开和存回 AE 工程](ae-interop.md)。
- 更多现成的动画：[插件市场](plugin-market.md)、[动画预设](animation-presets.md)。

---

<p align="center">
  <a href="tutorial-logo.md">← 会呼吸的标志</a>　·　<a href="online-tutorials.md">跟着做</a>　·　<a href="shortcuts.md">键盘快捷键 →</a>
</p>

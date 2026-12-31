<p><a href="README.md">← 使用文档</a></p>

# 导入导出格式

先看你要交给谁，再选格式。素材能不能直接用，看第二张表。

**目录**　[导出选哪个](#导出选哪个)　·　[怎么改格式](#怎么改格式)　·　[能导入什么](#能导入什么)　·　[素材打不开](#素材打不开)

## 导出选哪个

| 用来做什么 | 选什么 | 出来的文件 |
| --- | --- | --- |
| 发微信、B 站、抖音 | **H.264**，默认就是它 | `.mp4` |
| 同样清楚，文件再小一些 | **H.265 (HEVC)**，或在 **QuickTime** 里选同名编码 | `.mp4` 或 `.mov` |
| 交给剪辑接着用 | **QuickTime**，编码选 Apple ProRes 422 或 422 HQ | `.mov` |
| 带透明，叠在别的片子上 | **QuickTime**，编码选 Apple ProRes 4444 | `.mov` |
| 带透明，一帧一张图 | **PNG 序列** | `.png` |
| 交给三维、合成软件 | **OpenEXR 序列** | `.exr` |
| 只要声音 | **WAV、AIFF**，系统支持时可用 **AAC (M4A)、MP3** | `.wav`、`.aiff`、`.m4a`、`.mp3` |
| 循环播放的动图 | **动态 GIF**，不带声音 | `.gif` |
| 放进网页和 App | 文件 ▸ 导出 ▸ Lottie 动画 | `.json` |
| 只要现在这一帧 | 合成 ▸ 帧另存为 ▸ 文件… | 一张图 |

**动态 GIF** 的格式选项可开关抖动、设置播放次数（0 为无限）。帧率跟随渲染设置，超过每秒 50 帧时等间隔抽帧，例如每秒 60 帧会按 30 帧写。每帧最多 255 种颜色和一种透明色，选 RGB + Alpha 时，透明度按一半为界。命令行例如 `--format gif --compression dither:0`，`plain:1` 关闭抖动、只播一遍。

**H.264 的画质**可以在“格式选项”里调“目标码率”。画面有很多颗粒或快速运动时，可以提高目标码率，文件也会变大。Windows 优先用 High 档，编码器不支持时用设备默认档。还要继续调色或剪辑时，可以选 QuickTime 的 ProRes 422。

**找 H.265** 时，在“格式”或 QuickTime 的“视频编解码器”里搜 `265` 或 `HEVC`。选 MP4 后，点“格式选项”设目标码率、可变码率（VBR）或恒定码率（CBR）。Main 是 8 位，Main 10 是 10 位。

如果 H.265 是灰色的，把鼠标放上去看原因。Windows 有系统软件编码器时也可以导出 8 位。能播放 H.265 的电脑不一定能编码。

还能导出 JPEG、TIFF、Targa（0.2.7 起）序列，和无损的 QuickTime 动画。

调色交接选 **DPX/Cineon 序列**（`.dpx`）或 **Cineon 序列**（`.cin`）。两种都写 10 位 RGB，保留输出码值，不自动套用胶片对数曲线。导入 CIN 支持每个 32 位字存一个 RGB 像素的左对齐 10 位正片。

**Photoshop 序列**每帧一份 8 位 PSD，合并成一层，可以带透明。Windows 的 **AVI** 写未压缩的 24 位 RGB 和 16 位 PCM 声音，大文件用 OpenDML 分段。音频输出默认“自动”，合成有声音才写音轨。选“开”时即使合成无声也有静音轨，选“关”只写画面。命令行对应 `--format dpx`、`cin`、`psd`、`avi`。

AIFF 保存未压缩整数音频。AAC 和 MP3 可选 44.1 或 48 kHz。在音频“格式选项”里选码率，MP3 立体声默认 320 kb/s，单声道仅 128 kb/s，AAC 默认 192 kb/s（Mac 单声道 128 kb/s）。命令行例如 `--format m4a --compression 128`。Mac 上 MP3 是灰色的，可用 AAC (M4A) 导出压缩音频。需要精确对齐首尾时用 WAV 或 AIFF，压缩音频可能有编码延迟或尾部填充。

实测每声道 48,001 个采样、48 kHz 的片段，解码 WAV 和 AIFF 后采样数相同。AAC 起点没变，Mac 结尾多 63 个采样，Windows 多 127 个。Windows MP3 起点延后 1,201 个采样，尾部多 1,486 个。极短的 MP3 会先补静音到至少 4,096 个交错采样。其他时长、编码器或播放器的结果可能不同。

## 怎么改格式

按 **Ctrl+M**（Mac 是 ⌃⌘M）把合成加到渲染队列。① 点“输出模块”后面的蓝字。② 在“格式”里选。选 QuickTime 的，再点“格式选项”挑编码。③ 带透明的，把“通道”改成 RGB + Alpha，“颜色”改成**直接（无遮罩）**，放到别的软件里边上才不会发黑。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/docs-formats-module-1.webp" alt="“输出模块设置”窗口：格式 QuickTime、格式选项、通道 RGB + Alpha、颜色“直接（无遮罩）”都标着号" width="640">

常用的设一次就行：**编辑 ▸ 模板 ▸ 输出模块…** 里存成自己的模板（0.2.7 起）。

## 能导入什么

| | 直接能用 | 要先装解码组件 |
| --- | --- | --- |
| 视&NoBreak;频 | mp4、mov 里的 H.264、H.265、ProRes、QuickTime 动画；GIF、动态 WebP | MKV、WebM、AVI、MXF、FLV、WMV、MPG、TS、M2T；AV1、VP9、DNxHR、CineForm、MJPEG |
| 图&NoBreak;片 | PNG、JPG、TIFF、PSD、EXR（含 MXR、SXR）、HDR（含 RGBE、XYZE）、DPX、CIN、系统支持的 HEIC、HEIF 和 AVIF 静图；TGA、BMP（0.2.7 起） | |
| 矢&NoBreak;量 | AI、PDF、SVG（导入为形状图层） | |
| 声&NoBreak;音 | WAV、BWF、MP3、M4A、AAC、AIFF、FLAC、WMA | Ogg、Opus、杜比（AC-3） |
| 三&NoBreak;维 | glTF、GLB、OBJ、FBX | |
| 数&NoBreak;据 | JSON、CSV | |
| 工&NoBreak;程 | `.aep`、`.mogrt`、`.bae`、`.baez` | |

**一串编了号的图片，要当成一段视频用**：在“导入文件”里选其中一张，勾上“JPEG 序列”（别的格式也一样），或者把整个文件夹拖进来。直接拖一张图，得到的就是一张图（0.2.7 起；以前会变成整段序列）。

从“文件 ▸ 导入”选择 SVG，会新建合成和可编辑的形状图层。支持路径、基本图形、分组、变换、填充、描边、线性和径向渐变、viewBox、文件内 use、简单样式和顶层组的单一剪切形状。文字、滤镜、嵌套剪切、蒙版、图案、动画等不能转换时会列在导入提示里。外部文件、脚本和实体不会载入。文件上限 2 MiB，嵌套过深或展开后图形过多也会停止。

Windows 上常见的 H.264 4:2:0 8 位视频优先用系统解码。H.264 4:2:2 10 位相机素材需要解码组件，装好后可以直接导入。

解码组件只要装一次：BAE 读不了某个视频时，会给一个“下载解码组件”的按钮，点一下就好。怎么在没有网的电脑上装，看[H.265 和别的视频格式](h265.md)。

> [!NOTE]
> 一键下载只有 Windows 上有。Mac 上要自己把 FFmpeg 放进提示里写的文件夹；嫌麻烦，先转成 ProRes 或 H.264。

## 素材打不开

- **提示要解码组件**：点“下载”，装好以后画面自己出来，工程不用重开。
- **手机照片**用系统解码，取主图，按 8 位静图导入。Windows 读不了 HEIC、HEIF 时，在 Microsoft Store 检查“HEIF 图像扩展”和“HEVC 视频扩展”。AVIF 需要“HEIF 图像扩展”和“AV1 视频扩展”，也能用已装的解码组件。Mac 遇到系统不支持的照片，可先转成 PNG。
- **相机 RAW 照片**暂时不能读。照片转成 JPG 或 PNG。
- **R3D、BRAW、ARRIRAW**：读不了，先用厂家的软件转成 ProRes。
- **动态 WebP** 导入一次完整动画，保留每帧的停留时间。文件把某帧时长写为零时，这一帧显示 0.1 秒。
- **一边超过 16384 像素的长图**：先缩小或者切成几段。
- 不是上面这些的，把文件格式和日志一起[告诉我们](forums.md)。

---

<p align="center">
  <a href="shortcuts.md">← 键盘快捷键</a>　·　<a href="README.md">使用文档</a>　·　<a href="preview.md">播放和预览 →</a>
</p>

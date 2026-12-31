# ProRes（`.mov`）

BAE 在 Windows 和 macOS 上都能导出 ProRes：

| 格式 | 透明 | 1080p、29.97 fps 时的码率 | 常见用途 |
|---|---|---|---|
| Apple ProRes 422 Proxy | 没有 | 45 Mbps | 代理 |
| Apple ProRes 422 LT | 没有 | 102 Mbps | 省空间的中间文件 |
| Apple ProRes 422 | 没有 | 147 Mbps | 交片、剪辑 |
| Apple ProRes 422 HQ | 没有 | 220 Mbps | 交片、调色 |
| Apple ProRes 4444 | 可以带，16 位 | 330 Mbps，透明另算 | 带透明的动效、合成 |
| Apple ProRes 4444 XQ | 可以带，16 位 | 500 Mbps，透明另算 | 要求最高的画面 |

码率跟着画面大小和帧速率走：4K 是 1080p 的四倍，60 fps 是 30 fps 的两倍。画面简单时会更小。

## 导出（渲染队列）

- 输出模块里选模板：**高品质** 是 ProRes 422，**具有 Alpha 的高品质** 是 ProRes 4444。
- 或者把格式设为 QuickTime，在“格式选项”里选编码。
- 要透明，“通道”选 RGB + Alpha；“颜色”选直接（无遮罩）或预乘（有遮罩），和 AE 一样。ProRes 文件里不记是哪一种，AE 导入时当成“直接”。所以要拿去别的软件用，最好导出“直接”；模板默认是预乘（和 AE 一样），照默认导出的，在 AE 的“解释素材”里要改成预乘，颜色选黑，不然半透明的边会发黑。Premiere 也认不出是哪一种，导入以后在“修改 ▸ 解释素材”里看一下 Alpha 通道。选了 4444 加预乘时，“颜色”下面有一行小字提醒。

命令行：`bae render 工程.bae --comp 合成 --frames all -f prores4444 --alpha straight -o out.mov`。名字有 `prores-proxy`、`prores-lt`、`prores422`、`prores`（422 HQ）、`prores4444`、`prores4444-xq`。

## Windows 上的编码器

macOS 用系统自带的 ProRes 编码器。Windows 没有，用的是 BAE 自己写的，按公开的规格（SMPTE RDD 36）做，没有经过苹果认证。

- 逐行画面，不写隔行（场）。
- 声音是不压缩的 PCM。

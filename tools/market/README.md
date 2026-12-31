# 插件市场用的工具

| 文件 | 做什么 |
|---|---|
| `scene/` | 画封面用的底图（一个只给自己用的效果，不放进市场）：傍晚的山和湖，亮暗、软硬边、各种颜色都有 |
| `lower-thirds.jsx` | 重新做出 `plugins/market/lower-thirds` 里的工程模板 |
| `pictures.sh` | 不开窗口画出市场面板的截图：本机架一个临时目录，用临时钥匙签名 |
| `check.py` | 上架检查：登记文件对不对，在真的 BAE 里装上、画一帧、再卸掉（`.github/workflows/market.yml` 用它） |
| `follow.py` | 每小时去登记过的仓库看有没有新版（`.github/workflows/market-follow.yml` 用它），测试在 `test_follow.py` |
| `rehearse.sh` | 把发布目录的整个过程演练一遍：假的远端、假的作者、临时钥匙，看它收什么、拒什么。改了发布命令就跑它 |
| `bae.sh` | 在 GitHub 的机器上取最新发布的 BAE |

## 发布目录

```sh
cargo xtask market --publish --look   # 只看：有哪些新的、哪些不收、为什么。什么都不推
cargo xtask market --publish          # 重新核对、签名、推到 `market-catalog` 分支；要人看的新版开 PR
```

- 在自己的 clone 里跑，不碰工作区里的文件。取的是 GitHub 上的 `dev` 和 `market-catalog`，不是本机的。
- 要 0.2.7 或更新的 BAE，默认用 `/Applications/BAE.app`，别处的加 `--bae <程序>`。它只拆开安装包、读清单，不安装也不运行插件。
- 签名用 `~/.config/bae-release/market-ed25519`。上次推的目录留在旁边的 `market-last.signed`，和远端对不上就停下来：先弄清是谁推的，再决定删掉哪一份。
- 没有新东西就什么都不做，可以放进定时任务，一小时一次。
- 带脚本的、改了名字或许可证的，开 PR 到 `dev`，一个插件一个；关掉就是不要这一版。
- 撤下有害的：在 `market/withdrawn.json` 写 `{"插件 ID 或 github:作者/仓库": {"versions": "<1.3", "why": {"en": "…", "zh-CN": "…"}}}`，合进 `dev`，再跑一次。

## 随安装包带一份

发布目录以后，把同一份放进仓库，下一个安装包就带着它：

```sh
cp ~/.config/bae-release/market-last.signed market/catalog.signed
```

`cargo xtask dist` 把它和里面我们自己那些插件的安装包放进安装包的 `market` 文件夹（macOS 在 `Contents/Resources`）。改了 `plugins/market` 里的插件而没有重新发布、重新拷过来，`what_bae_comes_with_was_signed` 这条测试和 `dist` 都会说。

我们自己放进市场的插件在 `plugins/market/`，目录在 `market/`，格式和规矩见 `docs/spec/plugin-market.md`。

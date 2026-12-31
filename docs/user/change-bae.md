# 让 AI 改 BAE

[English](change-bae.en.md)

把这一页的网址发给你的 AI（Claude Code、Codex、Cursor 都行），再说你想改什么。下面是写给它看的。

## 先看用不用改 BAE 自己

多数想法不用动 BAE，做成插件或脚本就行。这样的东西放在 BAE 外面，BAE 更新时不动它，发给别人也能直接用。

| 想要的 | 做成 | 从这里开始 |
| --- | --- | --- |
| 新的画面效果、转场 | 效果插件，一份清单加一段着色器 | [快速开始](../plugins/quickstart.md) |
| 批量改图层、自动做重复的事、菜单里加命令 | 脚本，写法和 AE 的一样 | [脚本](../plugins/scripting.md) |
| 一个有按钮的小面板 | 脚本面板，或者网页做的扩展面板 | [脚本](../plugins/scripting.md)、[扩展面板](../plugins/cep.md) |
| 常用的一套动画 | 动画预设 | [动画预设](animation-presets.md) |
| 换界面的颜色 | 皮肤 | [皮肤](../ui/skins.md) |
| 让 AI 直接操作工程 | 不用写代码，接上就行 | [连接 AI](../agent-guide/connect-claude-code.md) |

要改的是 BAE 本来就有的界面、播放、导出、读写文件，插件够不着，才往下看。

## 改 BAE 自己

1. 在 GitHub 上把 [BetterEffects](https://github.com/FELIXDAD/BetterEffects) fork 一份，从**装着的那一版**的标签开分支。版本在“关于 BAE”里看。

   ```sh
   git clone https://github.com/<你的账号>/BetterEffects
   cd BetterEffects
   git remote add upstream https://github.com/FELIXDAD/BetterEffects
   git fetch upstream --tags
   git switch -c my-bae v0.2.12
   ```

2. 先读仓库里的 [AGENTS.md](../../AGENTS.md)，再按[编译和运行](../BUILDING.md)装好 Rust。
3. 改动尽量小，一件事一个提交。以后接到新版上要靠它。
4. 试的时候用单独的文件夹，不碰平时的设置和工程：

   ```sh
   BAE_HOME=/tmp/bae-try cargo run -p bae                      # Mac
   $env:BAE_HOME="D:\bae-try"; cargo run -p bae                # Windows，PowerShell
   ```

5. 打包：`cargo xtask dist`。做好的在 `target/dist/` 里。不要加 `--official`，那是给发布的人用的。

## 装上，换回来

- **装**：退出 BAE。Windows 把 zip 解压到 BAE 的文件夹，覆盖；自己放的插件和脚本都在。Mac 把 `BAE.app` 拖进“应用程序”，替换。
- **换回官方版**：到[发布页](https://github.com/FELIXDAD/BetterEffects/releases/latest)下载，照样覆盖。或者在 BAE 里点“换成官方版”。
- 工程文件两边都能开。

## BAE 出了新版

从 0.2.12 起，BAE 认得出你这份是改过的，不会自己盖掉。它会问：

- **保留我的**：这一版不再问，下一版再问。
- **换成官方版**：装上新版，你那份整个留着。Windows 在 BAE 的文件夹里，Mac 在 `BAE.app` 旁边，叫“BAE 0.2.12（改过的）”。里面写着怎么换回去。BAE 不会删它。

用命令更新的，`bae update` 只说一句，不换；`bae update --official` 才换。

程序、着色器、自带的插件和预设改过，才算改过。许可证和说明文字不算。

0.2.11 和更早的不会问。改过的，先关掉“首选项 → 更新 → 自动检查新版本”。

## 把改动接到新版上

```sh
git fetch upstream --tags
git rebase --onto v0.2.13 v0.2.12 my-bae      # 新版在前，原来那版在后
cargo xtask dist
```

有冲突，让 AI 看两边各改了什么再合，不要整段丢掉一边。接好先试一遍，再装。

## 想给大家用

修好了毛病，或者某处和 AE 不一样你改对了，欢迎交回来：先看 [CONTRIBUTING.md](../../CONTRIBUTING.md)，从 `dev` 开分支，PR 也交到 `dev`。

AE 里没有的新功能现在先不收。做成插件大家马上就能用；也可以先放在自己的 fork 里，到讨论区的 [Ideas](https://github.com/FELIXDAD/BetterEffects/discussions/categories/ideas) 说一声。

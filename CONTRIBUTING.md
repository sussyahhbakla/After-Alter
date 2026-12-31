# 怎么参与 BAE

[English below](#contributing-to-bae)

谢谢你愿意花时间。先看下面这一段，免得白做。

## 什么样的改动会收

**正式版出来之前，BAE 要先保证和 After Effects、`.aep` 工程兼容。**拿不准时就问一句：AE 是不是这样？

| 会收 | 现在先不收 |
| --- | --- |
| 修毛病：打不开、崩溃、画错、丢东西 | AE 没有的新功能 |
| 照着 AE 补齐：AE 有、BAE 还没有，或者做法、画面不一样 | 和 AE 做法不一样的改动，哪怕更好用 |
| 更快、更省，画面不变 | 会让 AE 打不开 `.aep`，或者打开以后画面变样的改动 |
| 测试、文档、翻译 | 一次挪动很多代码的整理，除非先商量过 |

先不收的，欢迎先在自己的 fork 里做出来、给大家用，再到讨论区的 [Ideas](https://github.com/FELIXDAD/BetterEffects/discussions/categories/ideas) 说一声。等正式版做完善、社区起来以后，我们会开放更多功能，到时很想请你一起接回来。

**提交插件**不走这里的规矩，照[插件市场提交指南](docs/plugins/market.md)做。

## 动手之前

- 先搜一下 [Issues](https://github.com/FELIXDAD/BetterEffects/issues) 和 PR，看有没有人在做。大一点的改动，先开个 issue 商量好再写。
- 怎么编译、怎么测，见 [docs/BUILDING.md](docs/BUILDING.md)。代码的规矩在 [AGENTS.md](AGENTS.md)。
- 从最新的 `dev` 拉分支，PR 也开向 `dev`，不是 `main`。

## 一个 PR 里要有什么

- **一个 PR 只做一件事**，写明以前怎样、现在怎样。
- **对着 AE 量过**：哪一版、什么系统、怎么量的、结果是什么。没有 AE 也可以交，写明“没量过”，我们来量。
- **`.aep` 有没有影响**：存出来的 AE 打不打得开，从 AE 来的工程画面变不变。
- **测试**：新功能、修好的毛病都带一条测试，写明在哪个系统上跑过、哪些没试。
- 改了界面、画面的，附改前、改后的图。
- 会每帧跑到的地方，写改前、改后的快慢，用 release 版量。

这几处要改，请先开 issue 说一声：`.github`、`Cargo.toml` 和 `Cargo.lock`、`build.rs`、`xtask`、`tools`、`vendor`，还有图片这类二进制文件、下载地址。

不要放进来：Adobe 的图标、图片、工程、SDK 代码和头文件；别人的插件；你电脑上的用户名、路径、邮箱。

用 AI 写的也欢迎，但是要自己读过、试过，说明里写真实跑过的结果。

## 交上来以后

- 每一行都会看，三个系统都会测，碰到界面的还会在真窗口里走一遍。
- 会等多久说不准，不过每一个都会回。
- 有时我们会改几处再合，或者只取一部分。提交里留着你的名字，更新记录里也会写。
- 交上来的代码按本仓库的许可证（[Apache-2.0](LICENSE)）发布。

---

# Contributing to BAE

Thank you for giving BAE your time. Please read the next section first, so that no work goes to waste.

## What we merge

**Until the stable release, compatibility with After Effects and `.aep` projects comes first.** When in doubt, ask: does AE do it this way?

| Welcome now | Not yet |
| --- | --- |
| Fixes: something won't open, crashes, looks wrong or loses work | New features that AE doesn't have |
| Matching AE: what AE has and BAE lacks, or does or draws differently | Changes that work differently from AE, even if they are nicer |
| Faster or lighter, with the same picture | Changes that keep AE from opening an `.aep`, or change how it looks there |
| Tests, documentation, translations | Large refactors, unless we agreed on them first |

If your idea is on the right-hand side, please build it in your own fork, share it, and tell us in [Ideas](https://github.com/FELIXDAD/BetterEffects/discussions/categories/ideas). Once the stable release is solid and the community has grown, we'll open up to more features, and we'd love to bring yours back in with you.

**To submit a plug-in**, follow the [plug-in market submission guide](docs/plugins/market.en.md) instead of this page.

## Before you start

- Search the [issues](https://github.com/FELIXDAD/BetterEffects/issues) and pull requests to see whether someone is already on it. For anything larger, open an issue first so we can agree on the approach.
- [docs/BUILDING.md](docs/BUILDING.md) explains how to build and test. The code rules are in [AGENTS.md](AGENTS.md).
- Branch from the latest `dev`, and open the pull request against `dev`, not `main`.

## What a pull request needs

- **One thing per pull request**, saying what happened before and what happens now.
- **Checked against AE**: which version and system, how you checked, and what you found. You can contribute without AE. Just say it wasn't checked, and we'll do it.
- **Effect on `.aep`**: whether AE still opens what BAE saves, and whether projects from AE look the same.
- **Tests**: one for each new behavior or fix. Say which systems you ran them on and what you didn't try.
- Before and after pictures for changes to the interface or the rendered picture.
- Before and after timings, from a release build, for code that runs on every frame.

Please open an issue before changing any of these: `.github`, `Cargo.toml` and `Cargo.lock`, `build.rs`, `xtask`, `tools`, `vendor`, binary files such as images, or download addresses.

Please leave out: Adobe's icons, images, projects, SDK code and headers; other people's plug-ins; user names, paths and email addresses from your computer.

Code written with AI is welcome, as long as you have read it and tried it, and the description reports what you really ran.

## After you submit

- We read every line. It is tested on all three systems, and interface changes are also tried in a real window.
- We can't say how long it will take, but every pull request gets an answer.
- Sometimes we change a few things before merging, or take only part of it. Your name stays on the commits and appears in the changelog.
- Contributions are released under this repository's license ([Apache-2.0](LICENSE)).

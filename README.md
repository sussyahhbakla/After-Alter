# After Alter

A private After Effects replacement for **CachyOS Linux**. It opens, edits and saves After Effects projects, applies
animation presets, runs After Effects scripts and draws After Effects' effects on the graphics card.

It is a port of [BetterEffects](https://github.com/FELIXDAD/BetterEffects) ("BAE", by FELIXDAD and contributors,
Apache-2.0), which its authors publish for macOS and Windows only. The program still carries that name. It has nothing to do with Adobe;
After Effects is a trademark of Adobe.

> **Still being built.** There is nothing to download yet. The steps below are how it will work once the first version is
> here. [What works so far](docs/linux/STATUS.md).

## Install it on CachyOS

1. Open the [releases of this repository](https://github.com/sussyahhbakla/After-Alter/releases) (you have to be signed in to GitHub, the
   repository is private) and download the newest file that ends in `.pkg.tar.zst`.
2. Install it. In a terminal:

   ```bash
   sudo pacman -U ~/Downloads/bettereffects-cachyos-*-x86_64.pkg.tar.zst
   ```

   If it cannot download something, bring the system up to date with `sudo pacman -Syu` and try again.

3. Start **BetterEffects** from the application menu, or double-click an `.aep` file.

The first time, go through [the first ten minutes](docs/linux/first-look.md): it is a list of what to try, because yours is the first computer with a
real graphics card that the program runs on.

A newer version is installed the same way, over the old one. If older packages are still in `Downloads`, move or delete them first: the `*` matches all of them.
Your settings, plug-ins and projects are not touched.
To remove the program:

```bash
sudo pacman -R bettereffects-cachyos
```

## How to use it

[The manual](docs/user/en/index.md): installing and graphics drivers, a first project, After Effects projects and presets, effects, expressions,
keyboard shortcuts, exporting, and what to do when something goes wrong. In the program `F1` opens it, without the internet.

## What works and what does not

[docs/linux/STATUS.md](docs/linux/STATUS.md) says it honestly, point by point.

## Change something

Ask Claude in a session with this repository. [CLAUDE.md](CLAUDE.md) tells a new session everything it needs: where what is, how to
build and test, and how to make a new package for you.

## More

- [What the original can do](README.en.md) (the pictures and numbers there are from macOS and Windows)
- Licence: [Apache-2.0](LICENSE); the licences of what is inside: `ThirdPartyNotices/` in the installed package

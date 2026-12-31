# (text of the first release; the number comes from package.sh)

The first version of the After Effects replacement for CachyOS.

**Install it:** download the file that ends in `.pkg.tar.zst`, then in a terminal:

```bash
sudo pacman -U ~/Downloads/bettereffects-cachyos-*-x86_64.pkg.tar.zst
```

Start **BetterEffects** from the application menu. `F1` in the program opens the manual.

**The first ten minutes:** go through [this short list](https://github.com/sussyahhbakla/After-Alter/blob/main/docs/linux/first-look.md). Your computer is the first one with a real graphics card that it runs on, so something may be wrong that could not be seen before. Tell Claude what you see.

**What works:** After Effects projects (`.aep`, `.aepx`, `.aet`), presets (`.ffx`), scripts, 300 of the 303 effects, H.264, HEVC and ProRes export, and After Effects' menus and keys as far as [this page](https://github.com/sussyahhbakla/After-Alter/blob/main/docs/linux/STATUS.md) says.

**What does not work yet:** After Effects plug-ins (`.aex`). They come with a later version.

The file `.debug` is not for you: with it Claude can read a crash report of this version. Please leave it here.

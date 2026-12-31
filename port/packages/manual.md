# Package `manual`: an English manual inside the program

The Help menu opens BetterEffects' manual on GitHub: Chinese only, and written for macOS and Windows. The owner reads English, knows After Effects from Windows, is not a programmer, and sits at CachyOS with KDE Plasma.

What the owner must get: Help opens an English manual on their own computer, without the internet, that is right for this version: keys as on Windows, the Linux folders, what KDE does, what works and what does not here.

## Step 1: the pages (now; no building needed)

`docs/user/en/*.md`, from the Chinese pages in `docs/user/` and `docs/plugins/scripting.md`, one subject per page:

| Writer | Pages (from) |
| --- | --- |
| start | `index.md` (README.md: what there is, in the order one needs it), `linux.md` (install.md and new: see below), `first-project.md` (in-app-tutorials.md), `project-files.md`, `trouble.md` (trouble.md, crash-recovery.md), `tutorial-logo.md`, `tutorial-opener.md` |
| after-effects | `after-effects.md` (ae-interop.md), `animation-presets.md`, `plug-ins.md` (ae-plugins.md, plugin-market.md), `essential-graphics.md`, `illustrator.md`, `scripting.md` (docs/plugins/scripting.md) |
| reference | `shortcuts.md`, `effect-reference.md`, `expression-reference.md` |
| media | `formats.md` (formats.md, prores.md, h265.md, lossless-mov.md), `preview.md`, `proxies.md`, `working-together.md` (collab.md) |

- Plain English, short sentences, American spelling as in After Effects ("Color"). No marketing, no history of the project, no talk about the authors, forums, QQ groups, downloads for macOS and Windows, the updater. Say "you". The program is called BetterEffects; its window says BAE. Not a word-for-word translation: keep what helps somebody at Linux, drop the rest.
- Every name of a menu, panel, button, preference, effect is written exactly as the English interface shows it. Look it up in the code (`crates/bae-catalog/src/{menu,keys}.rs`, the crates' English strings) or in the running program (`BAE=/home/user/tmp/bae-now tools/linux/window.sh start …` with `window-slot`), never guess. Menus as `File > Save As`, keys as `Ctrl+Alt+T` (never the Mac's keys).
- Check what a page claims against the code. What you cannot confirm, leave out, and put it on the list in your answer.
- Everything that is special on Linux stands in `linux.md` and nowhere else; other pages link to it in one sentence ("On Linux: see [BetterEffects on Linux](linux.md#extension-panels)"). It changes as the port goes on, so one place must be enough to keep it right.
- `linux.md`: installing and removing the package (`sudo pacman -U …`, `sudo pacman -R bettereffects-cachyos`; the commands of the repository's `README.md`), graphics drivers (Vulkan: `vulkan-radeon`, `vulkan-intel`, `nvidia-utils`), what the first start looks like, fonts (Microsoft's fonts, where to put own ones), where the program keeps its settings, plug-ins, scripts, logs and
  recovery copies (`crates/bae-platform/src/dirs.rs`), the shortcuts KDE takes for itself and how to free them, XWayland and `BAE_DISPLAY` (decided in `docs/linux/audit/windowing.md`), movies, sound, After Effects plug-ins and extension panels (state: `docs/linux/STATUS.md`), projects from Windows or a Mac. Headings short and stable: other pages point at them.
- Links between pages are relative (`shortcuts.md#timeline`). No pictures yet; where one would really help write `<!-- picture: what it shows -->` on a line of its own.

## Step 2: in the program (later, when the packages `desktop`, `window`, `input` are merged)

- `cargo xtask manual` makes plain HTML pages of them (one small style sheet, light and dark, a list of pages at the side, working links, no scripts, no web fonts), into the folder that `xtask dist` packs (`share/doc/bettereffects-cachyos/html` in the package, `manual/` beside the program otherwise). A Markdown reader is already in the lock file, look first. Pictures of the real program (small WebP, under 150 KB each).
- Help > … opens the local page when it is there, else the GitHub page as today; Chinese interface: as today.
- A test that every page the Help menu names exists, that all links between the pages work, and that every shortcut named in `shortcuts.md` is in `crates/bae-catalog/src/keys.rs`.

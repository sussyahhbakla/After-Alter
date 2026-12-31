# BetterEffects on Linux

This page covers everything that is particular to CachyOS with KDE Plasma: how to install the program, which graphics driver it needs, where your files are, which shortcuts KDE keeps for itself, and what does not work here yet. The other pages are about the program itself.

For a few things you need a terminal, a window in which you type commands. On KDE it is called Konsole. Paste a command there with `Ctrl+Shift+V` and press `Enter`. A command that begins with `sudo` asks for your password. Nothing appears while you type it. That is normal.

On this page: [Install](#install), [Graphics drivers](#graphics-drivers), [First start](#first-start), [What does not work yet](#what-does-not-work-yet), [Where things are](#where-things-are), [Fonts](#fonts), [Import files](#import-files), [Movies](#movies), [Sound](#sound), [Shortcuts that KDE uses](#shortcuts-that-kde-uses), [Window system](#window-system), [When you log out](#when-you-log-out), [Projects from Windows or a Mac](#projects-from-windows-or-a-mac), [After Effects plug-ins](#after-effects-plug-ins), [Extension panels](#extension-panels), [Scripts](#scripts), [Start from a terminal](#start-from-a-terminal).

## Install

1. Open the [releases page](https://github.com/sussyahhbakla/After-Alter/releases) and sign in to GitHub: the page is private.
2. Download the newest file that ends in `.pkg.tar.zst`.
3. If older BetterEffects packages are still in the folder `Downloads`, move or delete them: the `*` in the next command matches all of them.
4. Install the package in a terminal:

   ```bash
   sudo pacman -U ~/Downloads/bettereffects-cachyos-*-x86_64.pkg.tar.zst
   ```

   When it asks whether to go on, press `Enter`. The installer of CachyOS, pacman, also fetches everything else that BetterEffects needs. If it asks which `vulkan-driver` you want, choose the one for your graphics card: see [Graphics drivers](#graphics-drivers).
5. Start **BetterEffects** from the application menu.

If pacman cannot download something, bring the system up to date and try again:

```bash
sudo pacman -Syu
```

### A newer version

Save your work and close BetterEffects. Then install the new file in the same way, over the old version. Your settings, plug-ins, presets and projects stay as they are.

BetterEffects does not look for new versions by itself, and the CachyOS updates do not include it. `Help > About BAE...` shows which version you have; the file you downloaded has the same number in its name. If a new version causes trouble, install the file of the old one again in the same way.

### Remove it

```bash
sudo pacman -R bettereffects-cachyos
```

Your own files stay. To delete these, too, see [Where things are](#where-things-are).

### Open files with a double-click

Projects (`.bae`, `.baez`, `.aep`, `.aepx`, `.aet`), animation presets (`.ffx`), Motion Graphics templates (`.mogrt`) and plug-ins for BetterEffects (`.baeplugin`) open in BetterEffects. If another program opens your `.aep` files, choose `Edit > Preferences > Startup & Repair...` and click **Set to BAE**.

## Graphics drivers

The graphics card draws everything. For this, BetterEffects needs the Vulkan driver for your card:

| Graphics card | Package |
| --- | --- |
| AMD | `vulkan-radeon` |
| Intel | `vulkan-intel` |
| NVIDIA | `nvidia-utils` |

CachyOS installs the right driver together with the system. If BetterEffects says that it found no graphics card, let CachyOS look for the card again:

```bash
sudo chwd -a
```

Or install the package yourself, for example with `sudo pacman -S vulkan-radeon`. Then restart the computer.

- **After an update** of the driver or the kernel, restart the computer. Until then, BetterEffects may not find the card.
- **If an effect or a layer is drawn wrong, or the card stopped responding,** update the system with `sudo pacman -Syu` and restart the computer. A newer driver often helps.
- **If the computer has two graphics cards,** for example a laptop, BetterEffects uses the faster one. To use the other one, choose it in `Edit > Preferences > Memory & CPU...` at **Graphics Card:** and restart BetterEffects.
- **If there is no graphics card,** for example in a virtual machine, install `vulkan-swrast`. The processor then does the drawing. That is much slower, and previews are hardly usable.

`Help > System Compatibility Report...` shows which card and which driver are in use.

## First start

The first start can take a little longer than later ones.

BetterEffects asks once for a performance level. Leave it at **Automatic (recommended)** and click **Start Using BAE**. The level decides how much graphics memory previews may use. Exports look the same with every level. You can change it later in `Edit > Preferences > Memory & CPU...` at **Performance Level:**.

<!-- picture: the window "Choose a Performance Level" -->

Then you see the Home screen. **New project** starts a project, **Open project** opens one. `Esc` closes the Home screen, and the house at the left of the toolbar brings it back.

- The window is called BAE. This is short for BetterEffects.
- The language follows your system: Chinese on a Chinese system, English on all others. To change it, choose `Edit > Preferences > Appearance...` and set **Language / 语言**.
- If you have used After Effects on Windows, bring your preferences, shortcuts and workspaces along: see [Bring your settings over](after-effects.md#bring-your-settings-over).
- If everything is too small or too large, close BetterEffects and change the scale in KDE: `System Settings > Display & Monitor`. BetterEffects follows it.

## What does not work yet

| What | What happens |
| --- | --- |
| After Effects plug-ins (`.aex`) | [They do not run yet](#after-effects-plug-ins). The project keeps their settings |
| Extension panels (`.zxp`) | [They are not shown yet](#extension-panels) |
| Movies on the graphics card | The processor reads and writes them: see [Movies](#movies) |
| HDR on the screen | The picture always has the normal range of brightness, whatever you choose in `Edit > Preferences > Video...` |

Some other things of After Effects are missing in BetterEffects on every system: see [What BetterEffects does not have](after-effects.md#what-bettereffects-does-not-have).

BetterEffects for Linux is new. It has not been tested yet with a real graphics card or on a real CachyOS desktop. If something goes wrong that no page explains, see [Report a problem](trouble.md#report-a-problem).

## Where things are

`~` is your home folder. Folders that begin with a dot are hidden. In Dolphin, KDE's file manager, choose **Show Hidden Files** in the menu to see them.

| What | Folder |
| --- | --- |
| Preferences, and shortcut presets that you saved under a name | `~/.config/bae` |
| Plug-ins | `~/.local/share/bae/Plug-ins` |
| Scripts | `~/.local/share/bae/Scripts`. Scripts with a panel go into the folder `ScriptUI Panels` in it |
| Animation presets that you save | `~/.local/share/bae/Presets` |
| Copies of projects that were never saved | `~/.local/share/bae/Auto-Save` |
| Copies after a crash | `~/.local/share/bae/Crash Recovery` |
| Workspaces, the shortcuts in use now, recent files, Frame Gallery | `~/.local/state/bae` |
| Logs | `~/.local/state/bae/logs`. Crash reports are in the folder `crashes` in it |
| Prepared frames that make previews faster | `~/.cache/bae` |

- The automatic copies of a project that you saved are not here, but beside the project: see [Automatic copies](project-files.md#automatic-copies).
- If your documents folder contains `Adobe/After Effects 2026/User Presets` (any version counts), your presets are saved there instead: see [Animation presets](animation-presets.md#add-presets).
- To bring everything to another computer, close BetterEffects and copy the folders `bae` from `~/.config`, `~/.local/share` and `~/.local/state`.
- You can delete `~/.cache/bae` at any time while BetterEffects is closed. The program makes it again.
- The program itself is in `/usr/lib/bae`. Put nothing there: every new version replaces it.

You can also open these folders from BetterEffects:

- Plug-ins and scripts: `Edit > Preferences > Plug-in & Script Folders...`, **Open Folder** beside the folder
- Preferences: `Edit > Preferences > Startup & Repair...`, **Show Preferences in Folder**
- Logs: `Help > Reveal Logging File`

## Fonts

BetterEffects uses all fonts that are installed on the computer.

**Your own fonts.** Copy the files (`.ttf`, `.otf`, `.ttc`) into the folder `~/.local/share/fonts`. Make this folder if it is not there. Or double-click the file in the file manager and click **Install...**. BetterEffects notices new fonts by itself after a few seconds. Only if one does not appear, restart BetterEffects.

**Windows fonts.** Arial, Times New Roman, Calibri and others belong to Microsoft and do not come with Linux.

- The package `ttf-ms-fonts` has Arial, Comic Sans, Courier New, Georgia, Impact, Times New Roman, Trebuchet and Verdana. It comes from the AUR, a collection of packages made by users. pacman does not fetch from there, but paru does:

  ```bash
  sudo pacman -S --needed paru
  paru -S ttf-ms-fonts
  ```

- Calibri, Cambria, Segoe UI and other newer ones are not in it. If you have Windows, too, copy them from its folder `Windows/Fonts` into `~/.local/share/fonts`.

**Missing fonts.** If a project uses a font that you do not have, BetterEffects draws the text with a similar one. For the most common fonts there is a substitute whose letters have the same widths, so the lines break in the same places:

| Missing | Drawn with | Package |
| --- | --- | --- |
| Arial, Helvetica | Liberation Sans, or one like it | `ttf-liberation`, comes with BetterEffects |
| Times New Roman | Liberation Serif | the same |
| Courier New | Liberation Mono | the same |
| Calibri | Carlito | `ttf-carlito` |
| Cambria | Caladea | `ttf-caladea` |

Install the last two with `sudo pacman -S ttf-carlito ttf-caladea`.

- When you open a project, a window lists its missing fonts. If all of them have such a substitute, no window appears, because the text looks nearly the same. To see what a text is drawn with, point at the name of the font in the Character panel. It then says, for example, "ArialMT (drawn with LiberationSans)".
- The project keeps the name of the missing font. On a computer that has it, for example in After Effects, the text looks as before.
- `File > Dependencies > Find Missing Fonts` shows where such fonts are used.

**Empty boxes instead of letters.** Emoji and the letters of East Asia need fonts of their own:

```bash
sudo pacman -S noto-fonts-emoji noto-fonts-cjk
```

**Fonts for one project only.** To use fonts without installing them, start BetterEffects from a terminal and name their folder: `BAE_FONTS=~/Fonts bae`

**When you give a project away.** A `.baez` file includes the fonts from `~/.local/share/fonts`, if their license allows it. Fonts that you installed with pacman are not included: the other person has to install them, too.

## Import files

BetterEffects uses KDE's own file windows. They have no room for the check boxes and the **Import Folder** button that After Effects has there, so you find these elsewhere:

- **Numbered pictures:** choose one of them with `File > Import > File...`, for example `shot_0001.png`. A second window asks how to import it. **PNG Sequence** is already turned on: click **Import**, and the whole sequence comes in as one movie. Turn it off to get only this picture. The window also comes for photos such as `IMG_0012.jpg`: turn **JPEG Sequence** off there.
- **Force alphabetical order** in this window uses all pictures of this type in the folder, in the order of their names, whatever their numbers are. **Create Composition** also makes a composition from what you import.
- **A whole folder:** choose `File > Import > Folder...`, or drag the folder from the file manager onto the Project panel.

A single file that you drag onto the Project panel always comes in as one picture. BetterEffects does not ask then.

**Footage on a network drive (NAS).** You can choose files on a Windows share (`smb://`) in the file window. After the next log-in the share is not connected at first. If it needs a password, click it once in the left column of Dolphin before you open the project. Its footage then appears by itself, even when the project is already open.

- A drive that is asleep can need a while. Until it answers, BetterEffects shows its footage as missing.
- Files in an `sftp://` folder are missing again after the next log-in. Copy them to your own disk before you use them.

## Movies

BetterEffects reads most movies with the help of FFmpeg, and it writes H.264, H.265, AAC and MP3 with it. FFmpeg is installed together with BetterEffects. All other formats, for example ProRes, it writes itself.

If a window says "This computer has no decoder for these files:", or an export says that FFmpeg is not installed, install it:

```bash
sudo pacman -S ffmpeg
```

Then click **Retry** in the window, or render again. Or click **Download the Decoder** there: this needs no password.

The processor reads and writes movies, not the graphics card, so H.265 in 4K can play slowly. If it does, use [proxies](proxies.md). The setting **Enable Hardware Accelerated Decoding (Requires Restart)** in `Edit > Preferences > Import...` does nothing here yet.

**Photos from an iPhone** (`.heic`) and `.avif` pictures need one more package:

```bash
sudo pacman -S libheif
```

## Sound

BetterEffects plays to the device that you chose in KDE. To change it, click the loudspeaker in the taskbar at the bottom of the screen.

If you hear nothing:

1. Click the loudspeaker in the taskbar. Check that the right device is chosen, and that BetterEffects is not muted. It is called BAE there.
2. In `Edit > Preferences > Audio...`, check **Default Output:**. **System Default** is right in most cases. If you choose a device there, the sound stays on it, whatever you choose in KDE.
3. If that does not help, install the sound packages, which CachyOS normally has from the start: `sudo pacman -S pipewire-alsa pipewire-pulse`. Then log out and in again.

If the preview shows the picture but plays no sound, the sound may be turned off in the preview itself: see [Settings in the Preview panel](preview.md#settings-in-the-preview-panel).

## Shortcuts that KDE uses

KDE keeps a few shortcuts for itself. They never reach BetterEffects.

| Shortcut | In BetterEffects | What KDE does | Do this instead |
| --- | --- | --- | --- |
| `Ctrl+Alt+T` | `Layer > Time > Enable Time Remapping` | Opens a terminal | Press `Ctrl+Alt+X`, or use the menu |
| `` Alt+` ``, `` Alt+Shift+` `` | Next and previous mask | Changes between the windows of one program | Click the mask in the Timeline |

A few seconds after the start, BetterEffects tells you once if KDE keeps such shortcuts. Click **Show Which** to see them. **Open System Settings** there leads to the page where you can change them.

To use these shortcuts in BetterEffects, free them in KDE:

1. Open `System Settings > Keyboard > Shortcuts`.
2. For `Ctrl+Alt+T`, search for `Konsole` and open it. For the other two, search for `Walk Through Windows of Current Application`.
3. Turn off the shortcut at **Default shortcut** and click **Apply**.

Or leave KDE as it is, and give the command another shortcut in BetterEffects: see [Change a shortcut](shortcuts.md#change-a-shortcut).

The Windows key belongs to KDE. BetterEffects does not use it.

## Window system

You do not need to do anything here. BetterEffects shows its windows through XWayland, a part of KDE. Only in this way can you drag panels out of the window and dock them again, and drop files from other programs onto it.

One thing you may notice: if two monitors use different scales, for example 150 % and 100 %, the picture looks a little soft on the one with the smaller scale.

**To try Wayland,** KDE's own way to show windows, choose `Edit > Preferences > Appearance...`, set **Window System:** to **Wayland** and restart BetterEffects. All panels then stay inside the main window, and you cannot drop files from other programs. To try it for one start only, type this in a terminal:

```bash
BAE_DISPLAY=wayland bae
```

**To go back,** set **Window System:** to **Automatic**. If BetterEffects does not start any more, type `BAE_DISPLAY=x11 bae` in a terminal.

**If floating panels cause trouble:** a panel that you drag out of the main window is a window of its own. To keep all panels inside the main window, turn off **Floating Panels Are Separate Windows That Can Go to Another Screen (After Restart)** on the same page. For one start only, type `BAE_NATIVE_FLOATING=0 bae` in a terminal.

## When you log out

If something is not saved when you log out, restart or shut down, BetterEffects asks what to do with it, as it does when you close the window. **Cancel** stops the log-out, and everything stays open.

With **Window System:** set to **Wayland**, KDE does not let a program bring its own window to the front. If BetterEffects is minimized or on another virtual desktop when you log out, KDE marks it in the taskbar and waits. Click it there to see the question.

BetterEffects can also be closed without a question: you click **Log Out Anyway** in KDE, you end it in the system monitor, or the desktop itself crashes. Then it quickly makes a copy of your work, and offers it at the next start: see [It closed before you saved](trouble.md#it-closed-before-you-saved).

KDE Plasma asks its programs before it ends. Other desktops may not: save your work there before you log out.

## Projects from Windows or a Mac

A project remembers where its footage was, for example `D:\Footage\clip.mov`. Linux has no drive letters. BetterEffects looks for the file

- beside the project, and in the folders below it,
- on every disk and network drive that is connected,
- in your own folders, if it was in `Videos`, `Documents` or another folder of a user.

It also finds a file whose name is written with other capital letters. If several files have the name, it uses the one with the right file size. If it cannot tell them apart, it uses none of them, and you choose the file yourself.

**Connect the disk first.** Click it once in the left column of Dolphin. Then open the project.

Footage that is still missing is shown as color bars. Double-click it in the Project panel and choose the file. Other files that moved along with it are then found, too: see [Missing footage](after-effects.md#missing-footage). BetterEffects remembers the folder, so other projects from the same computer find their footage there by themselves.

- An `.aep` keeps the old places of its footage when you save it. On Windows it opens as before.
- If you cannot write to a Windows disk, Windows was not fully shut down: normally it keeps the disk for a faster start. Start Windows, hold `Shift` while you click Shut down, then start Linux again.
- Fonts are often missing in such projects: see [Fonts](#fonts).
- The safest way to bring a project along: in After Effects, choose `File > Dependencies > Collect Files...` and copy the folder that it creates.

**Your settings from After Effects.** If the Windows disk is in this computer, you do not need to copy anything. Connect the disk and choose `File > Import from After Effects...`: BetterEffects finds the settings on it. What it brings over: see [Bring your settings over](after-effects.md#bring-your-settings-over).

## After Effects plug-ins

Effects that you install in After Effects (`.aex` files, for example Sapphire, Element 3D or Trapcode) are Windows programs. They do not run in BetterEffects on Linux yet.

Projects that use them open all the same. The effect stays on its layer with all its settings, the picture is drawn without it, and After Effects finds it again. What you can use instead: see [Plug-ins](plug-ins.md#plug-ins-made-for-after-effects).

## Extension panels

Panels that are installed as an extension (`.zxp` files, for example Bodymovin) are not shown on Linux yet.

- For Lottie files you do not need an extension: choose `File > Export > Lottie (.json)...`.
- Panels made as a script (`.jsx` files) work: see [Scripts](scripting.md#install-a-script).

## Scripts

Scripts made for After Effects run here. If a script asks which system it runs on, the answer is Mac, because file paths look the same there. Scripts that start a Windows program (`.exe`, `.bat`, `cmd`) cannot do so here.

## Start from a terminal

You do not need this for your work. It helps when something goes wrong, because BetterEffects writes its messages into the terminal.

| Command | What it does |
| --- | --- |
| `bae` | Starts BetterEffects |
| `bae ~/Videos/Film.aep` | Opens this project |
| `bae --safe-mode` | Starts without the plug-ins that you installed |
| `bae gpu-info` | Lists the graphics cards that BetterEffects finds |
| `bae report` | Prints your version, your system and the last errors: see [Report a problem](trouble.md#report-a-problem) |
| `BAE_HOME=~/bae-test bae` | Starts with new settings in a folder of their own. Your settings are not touched |
| `bae --help` | Shows all commands, for example the one that renders without a window |

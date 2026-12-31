# BetterEffects on Linux

Everything that is special on CachyOS with KDE Plasma stands on this page: how to install the program, which graphics driver it needs, where your files are, which keys KDE keeps for itself, and what does not work here yet. The other pages are about the program itself.

A few things are done in a terminal. KDE's terminal is called Konsole. Paste a command there with `Ctrl+Shift+V` and press `Enter`. A command that begins with `sudo` asks for your password. You see nothing while you type it.

## Install

1. Open the GitHub page of your copy of the program and sign in: the page is private. Click **Releases**.
2. Download the newest file that ends in `.pkg.tar.zst`.
3. Install it in a terminal:

   ```bash
   sudo pacman -U ~/Downloads/bettereffects-cachyos-*-x86_64.pkg.tar.zst
   ```

   Answer the question with `Enter`. pacman, the installer of CachyOS, also gets everything else that BetterEffects needs. If it asks which `vulkan-driver` you want, choose the one of your card: see [Graphics drivers](#graphics-drivers).
4. Start **BetterEffects** from the application menu.

Are there older packages of BetterEffects in the folder `Downloads`? Delete them first, because the `*` in the command takes them, too.

If pacman cannot download something, bring the system up to date and try again:

```bash
sudo pacman -Syu
```

### A newer version

Save your work and close BetterEffects. Then install the new file in the same way, over the old version. Your settings, plug-ins, presets and projects stay as they are.

BetterEffects does not look for newer versions by itself, and the updates of CachyOS do not bring any.

### Remove it

```bash
sudo pacman -R bettereffects-cachyos
```

Your own files stay. To delete these, too, see [Where things are](#where-things-are).

### Open files with a double-click

Projects (`.bae`, `.baez`, `.aep`, `.aepx`, `.aet`), animation presets (`.ffx`), Motion Graphics templates (`.mogrt`) and plug-ins for BetterEffects (`.baeplugin`) open in BetterEffects. If another program opens your `.aep` files, choose `Edit > Preferences > Startup & Repair...` and click **Set to BAE**.

## Graphics drivers

The graphics card draws everything. For this, BetterEffects needs the Vulkan driver of your card:

| Graphics card | Package |
| --- | --- |
| AMD | `vulkan-radeon` |
| Intel | `vulkan-intel` |
| NVIDIA | `nvidia-utils` |

CachyOS installs the right driver together with the system. If BetterEffects says that it found no graphics card, let CachyOS look for the card again:

```bash
sudo chwd -a
```

Or install the package yourself, for example `sudo pacman -S vulkan-radeon`. Then restart the computer.

- **After an update** of the driver or the kernel, restart the computer. Before that, BetterEffects may not find the card.
- **An effect or a layer is drawn wrong, or the card stopped responding:** update the system with `sudo pacman -Syu` and restart. A newer driver often helps.
- **Two graphics cards,** for example in a laptop: BetterEffects takes the stronger one. To take the other one, choose it in `Edit > Preferences > Memory & CPU...` at `Graphics Card:` and restart BetterEffects.
- **No graphics card,** for example in a virtual machine: install `vulkan-swrast`. Then the processor draws, which is much slower. Previews are hardly usable with it.

`Help > System Compatibility Report...` shows which card and which driver are in use.

## First start

The first start can take a little longer than the later ones.

BetterEffects asks once for a performance level. Leave it at **Automatic (recommended)** and click **Start Using BAE**. The level says how much graphics memory the previews may take. Exports look the same with every level. You can change it later: `Edit > Preferences > Memory & CPU...`, `Performance Level:`.

<!-- picture: the window "Choose a Performance Level" -->

Then you see the Home screen. **New project** begins a project, **Open project** opens one. `Esc` closes the Home screen, and the house at the left of the toolbar brings it back.

- The window is called BAE. This is the short name of BetterEffects.
- The language follows your system: Chinese on a Chinese system, English on all others. To change it: `Edit > Preferences > Appearance...`, `Language / 语言`.
- You have used After Effects on Windows? Take your preferences, shortcuts and workspaces with you: [Bring your settings over](after-effects.md#bring-your-settings-over).

Is everything too small or too large? BetterEffects takes the size from KDE: System Settings > Display & Monitor. Close BetterEffects before you change it there.

## Where things are

`~` is your home folder. Folders that begin with a dot are hidden. In Dolphin, KDE's file manager, choose **Show Hidden Files** in the menu to see them.

| What | Folder |
| --- | --- |
| Preferences and sets of keyboard shortcuts | `~/.config/bae` |
| Plug-ins | `~/.local/share/bae/Plug-ins` |
| Scripts | `~/.local/share/bae/Scripts`. Scripts with a panel go into `ScriptUI Panels` in it |
| Animation presets that you save | `~/.local/share/bae/Presets` |
| Copies of projects that were never saved | `~/.local/share/bae/Auto-Save` |
| Copies after a crash | `~/.local/share/bae/Crash Recovery` |
| Workspaces, shortcuts you changed, recent files, frame gallery | `~/.local/state/bae` |
| Logs | `~/.local/state/bae/logs`. Reports about crashes are in `crashes` in it |
| What is kept so that previews are quick | `~/.cache/bae` |

- The automatic copies of a project that you saved are not here, but beside the project: see [Automatic copies](project-files.md#automatic-copies).
- Do you have the folder `Adobe/After Effects 2026/User Presets` in your documents folder, of any version? Then your presets are saved there: see [Animation presets](animation-presets.md#add-presets).
- To take everything to another computer, copy the folders `bae` from `~/.config`, `~/.local/share` and `~/.local/state`. Close BetterEffects first.
- You can delete `~/.cache/bae` at any time while BetterEffects is closed. It is made again.
- The program itself is in `/usr/lib/bae`. Put nothing there: every new version replaces it.

The easy way to these folders: `Edit > Preferences > Plug-in & Script Folders...`, **Open Folder**, for plug-ins and scripts; `Edit > Preferences > Startup & Repair...`, **Show Preferences in Folder**; and `Help > Reveal Logging File`.

## Fonts

BetterEffects uses all fonts that are installed on the computer.

**Add fonts of your own.** Copy the files (`.ttf`, `.otf`, `.ttc`) into the folder `~/.local/share/fonts`. Make this folder if it is not there. Or double-click the file in the file manager and click **Install...**. If a new font does not appear in BetterEffects, restart BetterEffects.

**Fonts of Windows.** Arial, Times New Roman, Calibri and others belong to Microsoft and do not come with Linux.

- The package `ttf-ms-fonts` has Arial, Comic Sans, Courier New, Georgia, Impact, Times New Roman, Trebuchet and Verdana. It is in the AUR, a collection of packages made by users, so another program fetches it:

  ```bash
  sudo pacman -S --needed paru
  paru -S ttf-ms-fonts
  ```

- Calibri, Cambria, Segoe UI and other newer ones are not in it. If you have Windows, too, copy them from its folder `Windows/Fonts` into `~/.local/share/fonts`.

**When a font is missing.** BetterEffects draws the text with a similar font. For the most usual ones there is one with letters of the same width, so that the lines break where they did:

| Missing | Drawn with | Package |
| --- | --- | --- |
| Arial, Helvetica | Liberation Sans, or one like it | `ttf-liberation`, comes with BetterEffects |
| Times New Roman | Liberation Serif | the same |
| Courier New | Liberation Mono | the same |
| Calibri | Carlito | `ttf-carlito` |
| Cambria | Caladea | `ttf-caladea` |

Install the last two with `sudo pacman -S ttf-carlito ttf-caladea`.

The project keeps the name of the missing font. On a computer that has it, for example in After Effects, the text looks as before. `File > Dependencies > Find Missing Fonts` shows where such fonts are used.

**Empty boxes instead of letters?** Emoji and the letters of East Asia need fonts of their own:

```bash
sudo pacman -S noto-fonts-emoji noto-fonts-cjk
```

**Fonts for one project only.** Start BetterEffects in a terminal and name their folder. They need not be installed then: `BAE_FONTS=~/Fonts bae`

**When you give a project away.** A `.baez` file takes fonts along, but none that pacman installed: they count as part of the system. It takes those from `~/.local/share/fonts`, if their license allows it.

## Import files

The windows in which you choose files are those of KDE. So the check boxes and the button **Import Folder**, which After Effects has in that window, are in other places here.

- **Numbered pictures:** choose one of them with `File > Import > File...`, for example `shot_0001.png`. A second window then asks how it comes in. With `PNG Sequence`, the whole row comes in as one movie. Without it, you get only this picture.
- In the same window, `Force alphabetical order` takes all pictures of this kind in the folder, sorted by name, whatever their numbers are. `Create Composition` also makes a composition from what comes in.
- **A whole folder:** choose `File > Import > Folder...`, or drag the folder from the file manager onto the Project panel.

## Movies

BetterEffects reads most movies with the help of FFmpeg, and it writes H.264, H.265 and ProRes with it. The package brings what is needed.

If a window says `This computer has no decoder for these files:`, or an export says that FFmpeg is not installed, then install it:

```bash
sudo pacman -S ffmpeg
```

Click **Retry** in the window, or render again. **Download the Decoder** in that window works, too, without a password.

The processor reads and writes the movies, not the graphics card. So H.265 in 4K can be slow to play. Work with [Proxies](proxies.md) then. `Enable Hardware Accelerated Decoding (Requires Restart)` in `Edit > Preferences > Import...` does nothing here yet.

## Sound

BetterEffects plays to the device that you chose in KDE: click the loudspeaker in the panel at the bottom of the screen.

You hear nothing?

1. Look there whether the right device is chosen and whether BetterEffects is muted.
2. Look in `Edit > Preferences > Audio...` at `Default Output:`. `System Default` is right in most cases.
3. Is the package for sound there? CachyOS has it from the start. If not: `sudo pacman -S pipewire-alsa pipewire-pulse`, then log out and in again.

If the preview shows the picture but plays no sound, the sound may be switched off in the preview itself: see [Settings in the Preview panel](preview.md#settings-in-the-preview-panel).

## Shortcuts that KDE uses

KDE keeps a few keys for itself. They never reach BetterEffects.

| Keys | In BetterEffects | What KDE does | Do this instead |
| --- | --- | --- | --- |
| `Ctrl+Alt+T` | `Layer > Time > Enable Time Remapping` | Opens a terminal | Press `Ctrl+Alt+X`, or use the menu |
| `` Alt+` ``, `` Alt+Shift+` `` | Next and previous mask | Changes between the windows of one program | Click the mask in the Timeline |

A few seconds after the start, BetterEffects tells you once if KDE keeps such keys. Click **Show Which** to see them. The button **Open System Settings** there leads to the page where you can change them.

You want them in BetterEffects? Take them from KDE:

1. Open System Settings > Keyboard > Shortcuts.
2. For `Ctrl+Alt+T`, search for `Konsole` and open it. For the other two, search for `Walk Through Windows of Current Application`.
3. Switch off the key at "Default shortcut" and click **Apply**.

Or leave KDE as it is and give the command another key in BetterEffects: [Change a shortcut](shortcuts.md#change-a-shortcut).

The Windows key belongs to KDE. BetterEffects does not use it.

## Window system

Linux has two ways to show windows: Wayland, the new one, and X11, the old one. KDE uses Wayland. BetterEffects uses X11, through a helper called XWayland that is part of KDE. You need not do anything for it. Only with X11 can you drag a panel out of the window and dock it again, and drop files from other programs onto BetterEffects.

There is one thing you may notice. With two monitors of different scale, for example 150 % and 100 %, the picture is a little soft on the one with the smaller scale.

**Try Wayland:** choose `Edit > Preferences > Appearance...`, set `Window System:` to `Wayland` and restart BetterEffects. The panels then stay inside the main window, and you cannot drop files from other programs. For a single start, type this in a terminal:

```bash
BAE_DISPLAY=wayland bae
```

**Back again:** set `Window System:` to `Automatic`. If BetterEffects does not start any more, type `BAE_DISPLAY=x11 bae`.

**Trouble with floating panels?** A panel that you drag out of the main window is a window of its own. To keep all panels inside the main window, turn off `Floating Panels Are Separate Windows That Can Go to Another Screen (After Restart)` on the same page. For a single start: `BAE_NATIVE_FLOATING=0 bae`

## Before you log out

Save your work before you log out or shut down the computer. KDE can close BetterEffects without asking you about changes that are not saved. If it happened: [It closed before you saved](trouble.md#it-closed-before-you-saved).

## Projects from Windows or a Mac

A project remembers where its footage was, for example `D:\Footage\clip.mov`. Linux has no drive letters. BetterEffects looks for the file

- beside the project, and in the folders below it,
- on every disk and network drive that is connected,
- in your own folders, if it was in `Videos`, `Documents` or another folder of a user.

It also finds a file whose name is written with other capital letters. If two files could be meant, it takes none of them.

**Connect the disk first.** Click it once in the left column of Dolphin. Then open the project.

What is still missing shows color bars. Double-click it in the Project panel and choose the file. The others that moved along with it are found, too: see [Missing footage](after-effects.md#missing-footage).

- An `.aep` keeps the old places of its footage when you save it. On Windows it opens as before.
- You cannot write to a disk of Windows? Then Windows has only gone to sleep. Start Windows, hold `Shift` while you click Shut down, and it lets go of the disk.
- Fonts are often missing in such projects: see [Fonts](#fonts).
- The safest way to bring a project along: in After Effects choose `File > Dependencies > Collect Files...` and copy the folder that this makes.

**Your settings from After Effects.** Is the disk with Windows in this computer? Then you need not copy anything. Connect the disk and choose `File > Import from After Effects...`: BetterEffects finds the settings on it. What comes over: [Bring your settings over](after-effects.md#bring-your-settings-over).

## After Effects plug-ins

Effects that you install in After Effects (`.aex` files, for example Sapphire, Element 3D or Trapcode) are Windows programs. They do not run in BetterEffects on Linux yet.

Projects that use them open all the same. The effect stays on its layer with all its settings, the picture is drawn without it, and After Effects finds it again. What you can take instead: [Plug-ins](plug-ins.md#plug-ins-made-for-after-effects).

## Extension panels

Panels that are installed as an extension (`.zxp` files, for example Bodymovin) are not shown on Linux yet.

- For Lottie files you need no extension: `File > Export > Lottie (.json)...`.
- Panels made as a script (`.jsx` files) work: see [Scripts](scripting.md#install-a-script).

## Scripts

Scripts made for After Effects run here. A script that asks for the system is told that this is a Mac, because the names of files are written in the same way there. Scripts that start a Windows program (`.exe`, `.bat`, `cmd`) cannot do so here.

## What does not work yet

| What | What happens |
| --- | --- |
| After Effects plug-ins (`.aex`) | [They do not run yet](#after-effects-plug-ins). The project keeps their settings |
| Extension panels (`.zxp`) | [They are not shown yet](#extension-panels) |
| The effects Cineware, Mocha AE, mocha shape and Camera-Shake Deblur | They do nothing: see [Effects](effect-reference.md#effects-that-do-nothing-here) |
| Movies on the graphics card | The processor reads and writes them: see [Movies](#movies) |
| HDR on the screen | The picture always has the normal range of brightness, whatever you choose in `Edit > Preferences > Video...` |

Some things are missing on every system, not only here:

- `Layer > New > Content-Aware Fill Layer...`. The panel `Window > Content-Aware Fill` works.
- `Layer > Time > Align Video to Data`
- The two looks of Kodak film in `View > Simulate Output`
- `Face Tracking (Outline Only)` and `Face Tracking (Detailed Features)` at `Method:` in the Tracker panel. They are gray.
- A few keys: see [Shortcuts that do nothing here](shortcuts.md#shortcuts-that-do-nothing-here)

BetterEffects for Linux is new. It was tried on a computer without a graphics card and without a real CachyOS desktop. So you may meet a fault that nobody has seen yet. Then see [Report a problem](trouble.md#report-a-problem).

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

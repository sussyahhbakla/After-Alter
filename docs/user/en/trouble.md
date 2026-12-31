# When something goes wrong

Find the line that matches your problem and do what it says. If nothing matches, see [Report a problem](#report-a-problem).

On this page: [It closed before you saved](#it-closed-before-you-saved), [Safe mode](#safe-mode), [It does not start](#it-does-not-start), [The picture is not right](#the-picture-is-not-right), [It plays slowly](#it-plays-slowly), [A plug-in or a script does nothing](#a-plug-in-or-a-script-does-nothing), [The exported movie](#the-exported-movie), [Panels and shortcuts](#panels-and-shortcuts), [Start with fresh settings](#start-with-fresh-settings), [Report a problem](#report-a-problem).

## It closed before you saved

Your work is most likely still there. Before you get it back, do not move or delete anything beside the project: the changes are in a hidden folder there.

1. Start BetterEffects again.
2. If a window comes up and has the button **Open Project** or **Open Copy**, click it. If it says that the folder of the copy is not there, connect the disk or network drive that it is on, and open the project then.
3. If there is no such button, or no window at all, open the project you worked on. The changes come back by themselves, and the message at the lower left says "Changes that were not saved last time are back."
4. Check that everything is there, and save.

| Button | What it does |
| --- | --- |
| **Open Project**, **Open Copy** | Opens your work as it was when the program closed. A copy has no file yet, and its name ends in "(recovered)". When you save it, you choose a name, so nothing is overwritten |
| **Continue** | Goes on without opening the copy |
| **Not Now** | Asks again at the next start |
| **Not Needed** | Does not ask again |
| **Start in Safe Mode** | Starts without the plug-ins that you installed: see [Safe mode](#safe-mode) |

For an `.aep`, and for a project that you never saved, you may get the last automatic copy. Then the last few minutes are missing.

If BetterEffects does not ask, and the project is as it was at your last save, look for the copies yourself. The folder `BAE Auto-Save` beside the project holds `Film crash recovery.bae` and `Film auto-save 1.bae`. If the disk or network drive of the project could not be reached when the program closed, look in `Crash Recovery` and `Auto-Save`, two folders of the program: see [Where things are](linux.md#where-things-are). More about the copies: see [Automatic copies](project-files.md#automatic-copies).

## Safe mode

Use safe mode to find out whether a plug-in is to blame. If everything that crashed before works there, it is one of the plug-ins that you installed. Turn them off one at a time, the newest first: see [Update, turn off, remove](plug-ins.md#update-turn-off-remove).

To start it, choose `Edit > Preferences > Startup & Repair...` and click **Start in Safe Mode...**. After a crash, the window **Crash Repair Options** offers it, too. If BetterEffects does not start at all, see [Start from a terminal](linux.md#start-from-a-terminal).

To leave safe mode, quit and start as usual.

## It does not start

| What you see | What to do |
| --- | --- |
| A message about the graphics card or its driver | See [Graphics drivers](linux.md#graphics-drivers) |
| "BAE stopped while it was starting:", or it closes again at once | Start it in [safe mode](#safe-mode) |
| "BAE is running already … and does not answer." | An earlier BetterEffects has not ended. Wait a minute and try again. If that does not help, restart the computer |
| Nothing happens | Start it from a terminal and read the messages there: see [Start from a terminal](linux.md#start-from-a-terminal) |
| "BAE cannot open a window:", or the window looks broken | See [Window system](linux.md#window-system) |
| Another program opens when you double-click a project | See [Open files with a double-click](linux.md#open-files-with-a-double-click) |

## The picture is not right

| What you see | Why, and what to do |
| --- | --- |
| Color bars | The footage is not where it was. Double-click it in the Project panel and choose its file: see [Missing footage](after-effects.md#missing-footage) |
| Text in another font | The font is not on this computer. The project keeps its name: see [Fonts](linux.md#fonts) |
| "This computer has no decoder for these files:" | The part that reads most movies is missing: see [Movies](linux.md#movies) |
| An effect does nothing | BetterEffects does not have this effect: see [Missing effects](after-effects.md#missing-effects) |
| "BAE found no graphics card it can use: the processor draws, …" | Nothing is lost, but everything is much slower. If the computer has a graphics card, its driver is missing: see [Graphics drivers](linux.md#graphics-drivers) |
| "Not enough graphics memory: …" | Close other programs that use a lot of graphics memory. Or set the resolution below the picture from **Full** to **Half**. This does not change the exported movie |
| "The graphics card stopped responding. …" | The last value you changed was probably too high for the graphics card. Lower it: see [Preview](preview.md#the-graphics-card-stopped-responding) |
| "The graphics card stopped responding and did not come back. …" | BetterEffects goes on with another card or with the processor. Save your project and start BetterEffects again: see [Preview](preview.md#the-graphics-card-stopped-responding) |
| Colors differ a little from After Effects | See [How close to After Effects](effect-reference.md#how-close-to-after-effects) |

## It plays slowly

- **The first time** is always slow. Every frame is drawn before it is shown. When the line above the layers is green, it plays at the right speed.
- **If it stays slow,** there is not enough memory for all frames. Set **Resolution** in the Preview panel to **Half**. Or play only a part: `B` sets the beginning, `N` the end.
- **To see whether one layer is to blame,** click the eye in front of it to hide it, and check whether it plays better. For the usual reasons, see [Values that slow everything down](preview.md#values-that-slow-everything-down).
- **For movies in 4K or H.265,** work with a small copy: see [Proxies](proxies.md).

More about all this: see [Preview](preview.md).

## A plug-in or a script does nothing

- `Edit > Preferences > Plug-in & Script Folders...` lists what BetterEffects found. Below **Found, but not used:** it says what it does not use, and why.
- If a message says that a plug-in could not be loaded, click **Show Why**.
- For plug-ins and extension panels made for After Effects, see [After Effects plug-ins](linux.md#after-effects-plug-ins) and [Extension panels](linux.md#extension-panels).
- For scripts, see [If a script does not work](scripting.md#if-a-script-does-not-work).

## The exported movie

| What is wrong | What to do |
| --- | --- |
| You cannot find it | If you chose no place, it is in your Videos folder, in a folder with the name of the composition. Or open the item in the Render Queue with its small arrow, and click the path after **Output To:**. The folder opens |
| Its name ends in "(rendering)" | The render did not get to the end. The red text under the item in the Render Queue says why. Click **Render Again** there, then **Render** |
| It has no sound | Check that there is a layer with sound and that its loudspeaker is on. Then click the blue name after **Output Module:**. At the bottom of the window, choose **Audio Output Auto** |
| The background is black, not transparent | H.264 and H.265 cannot be transparent: see [Transparent background](formats.md#transparent-background) |
| It is too large, or too blurred | See [H.264 and H.265](formats.md#h264-and-h265) |
| A message says that FFmpeg is missing | See [Movies](linux.md#movies) |
| After Effects cannot open the `.aep` | Use the copy in the folder `BAE Backups` beside it: see [Backups](after-effects.md#backups). And please [report it](#report-a-problem) |

## Panels and shortcuts

- **If a panel is gone,** open it again in the menu `Window`.
- **If everything is in the wrong place,** choose `Window > Workspace > Reset “Default” to Saved Layout`. The name in it is the one of your workspace.
- **If a panel in a window of its own** is lost, or does not go back into the main window, see [Window system](linux.md#window-system).
- **If a shortcut does nothing,** you may be typing text: in a field or a text layer, letters are only letters. Finish the text first with `Ctrl+Enter`, or click an empty place in another panel, for example in the Timeline. Do not press `Esc`: it throws away what you typed.
- **Some shortcuts belong to the desktop:** see [Shortcuts that KDE uses](linux.md#shortcuts-that-kde-uses).

## Start with fresh settings

`Edit > Preferences > Startup & Repair...` has two buttons for this:

- **Empty All Caches...** deletes the frames that were kept to make previews faster. Nothing of your work is lost.
- **Reset All Preferences to Default...** puts all preferences back to their defaults.

## Report a problem

1. Choose `Help > Report a Problem...`. The window has already filled in your version, your system, your graphics card and the last errors. The names of your folders and files are left out. Names of compositions and layers can still be in it, so read the text before you send it.
2. Write three things: what you did, what you expected, and what happened instead.
3. Click **Copy All**, and paste the text into a message to the person who maintains this version for you.

Nothing is sent automatically. If you can, include the project, or a small one that shows the same problem. A picture of the window often helps, too.

If it happens every time, choose `Help > Enable Logging` and do it once more. BetterEffects then writes down more of what it does. `Help > Reveal Logging File` shows the file, so that you can include it.

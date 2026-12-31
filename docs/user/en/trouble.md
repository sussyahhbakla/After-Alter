# When something goes wrong

Look for the line that fits, and do what it says. Nothing fits? Then see [Report a problem](#report-a-problem).

## It closed before you saved

Your work is most likely still there. Before you get it back, do not move or delete anything beside the project: the changes are in a hidden folder there.

1. Start BetterEffects again.
2. If a window says that BAE did not quit normally, click **Open Copy** or **Open Project**.
3. If it does not ask, open the project you worked on. The changes come back by themselves. The message at the lower left says `Changes that were not saved last time are back.`
4. Look whether everything is there, and save.

- **Open Copy** opens a project that has no file yet. Its name ends in `(recovered)`. When you save it, you choose a place and a name, so nothing is written over.
- **Not Now** asks again at the next start. **Not Needed** does not ask again.
- For an `.aep`, and for a project that you never saved, you may get the last automatic copy. Then the last few minutes are missing.

BetterEffects does not ask, and the project is as old as your last save? Look for the copies yourself: in the folder `BAE Auto-Save` beside the project, `Film crash recovery.bae` and `Film auto-save 1.bae`. More about them: [Automatic copies](project-files.md#automatic-copies).

## After a crash

The window **Crash Repair Options** comes at the next start.

| Button | What it does |
| --- | --- |
| **Continue** | Goes on as usual |
| **Open Project** | Opens the copy that BetterEffects made when it crashed. The window says where this copy is |
| **Start in Safe Mode** | Starts without the plug-ins that you installed |

### Safe mode

Use safe mode to find out whether a plug-in is to blame. Does everything work there that crashed before? Then it is one of the plug-ins that you installed. Turn them off one after the other, the newest first: see [Update, turn off, remove](plug-ins.md#update-turn-off-remove).

You can start it yourself, too: `Edit > Preferences > Startup & Repair...`, **Start in Safe Mode...**. If BetterEffects does not start at all, see [Start from a terminal](linux.md#start-from-a-terminal). To leave safe mode, quit and start as usual.

## It does not start

| What you see | What to do |
| --- | --- |
| A message about the graphics card or its driver | See [Graphics drivers](linux.md#graphics-drivers) |
| `BAE stopped while it was starting:`, or it closes again at once | Start it in [safe mode](#safe-mode) |
| `BAE is running already … and does not answer.` | An earlier BetterEffects has not ended. Wait a minute and try again. If that does not help, restart the computer |
| Nothing happens | Start it in a terminal and read what it writes there: see [Start from a terminal](linux.md#start-from-a-terminal) |
| `BAE cannot open a window:`, or the window looks broken | See [Window system](linux.md#window-system) |
| Another program opens when you double-click a project | See [Open files with a double-click](linux.md#open-files-with-a-double-click) |

## The picture is not right

| What you see | Why, and what to do |
| --- | --- |
| Color bars | The footage is not where it was. Double-click it in the Project panel and choose its file: see [Missing footage](after-effects.md#missing-footage) |
| Text in another font | The font is not on this computer. The project keeps its name: see [Fonts](linux.md#fonts) |
| `This computer has no decoder for these files:` | The part that reads most movies is missing: see [Movies](linux.md#movies) |
| An effect does nothing | BetterEffects does not have this effect: see [Missing effects](after-effects.md#missing-effects) |
| `No graphics card: some layer styles are not drawn.` | The layers are all right. The styles are drawn on a computer with a graphics card: see [Graphics drivers](linux.md#graphics-drivers) |
| `Not enough graphics memory: …` | Close other programs that need much graphics memory. Or set the resolution below the picture from `Full` to `Half`. It does not change the exported movie |
| `The graphics card stopped responding. …` | A value was too large for the card. Make the last one smaller: see [Preview](preview.md#the-graphics-card-stopped-responding) |
| Colors differ a little from After Effects | See [How close to After Effects](effect-reference.md#how-close-to-after-effects) |

## It plays slowly

- **The first time** is always slow. Every frame is drawn before it is shown. When the line above the layers is green, it plays at the right speed.
- **It is slow again and again?** Then the memory is too small for all frames. Set `Resolution` in the Preview panel to `Half`. Or play only a part: `B` sets the beginning, `N` the end.
- **One layer is to blame?** Click the eye in front of a layer to switch it off, and look whether it plays better. The usual reasons: [Values that slow everything down](preview.md#values-that-slow-everything-down).
- **Movies in 4K or H.265?** Work with a small copy: see [Proxies](proxies.md).

More about all this: [Preview](preview.md).

## A plug-in or a script does nothing

- `Edit > Preferences > Plug-in & Script Folders...` lists what BetterEffects found. Below `Found, but not used:` it says what it does not use, and why.
- A message says that a plug-in could not be loaded? Click **Show Why**.
- Plug-ins and extension panels made for After Effects: see [After Effects plug-ins](linux.md#after-effects-plug-ins) and [Extension panels](linux.md#extension-panels).
- Scripts: see [If a script does not work](scripting.md#if-a-script-does-not-work).

## The exported movie

| What is wrong | What to do |
| --- | --- |
| You cannot find it | If you chose no place, it is in your folder for videos, in a folder with the name of the composition. Or look at `Output To:` in the Render Queue. The whole path is there when you open the item with its small arrow. Click the path, and the folder opens |
| It has no sound | Is there a layer with sound, and is its loudspeaker on? Then click the blue name after `Output Module:`. At the bottom of the window, choose `Audio Output Auto` |
| The background is black, not transparent | H.264 and H.265 cannot be transparent: see [Transparent background](formats.md#transparent-background) |
| It is too large, or too blurred | See [H.264 and H.265](formats.md#h264-and-h265) |
| A message says that FFmpeg is missing | See [Movies](linux.md#movies) |
| After Effects cannot open the `.aep` | Take the copy in the folder `BAE Backups` beside it: see [Backups](after-effects.md#backups). And please [report it](#report-a-problem) |

## Panels and keys

- **A panel is gone.** Open it again in the menu `Window`.
- **Everything is in the wrong place.** Choose `Window > Workspace > Reset “Default” to Saved Layout`. The name in it is the one of your workspace.
- **A panel in a window of its own** is lost, or does not go back into the main window: see [Window system](linux.md#window-system).
- **A shortcut does nothing.** While you type into a field or write text, letters are only letters. Press `Esc` first. Some keys belong to the desktop: see [Shortcuts that KDE uses](linux.md#shortcuts-that-kde-uses).

## Begin with fresh settings

`Edit > Preferences > Startup & Repair...` has two buttons for this:

- **Empty All Caches...** deletes what was kept to make previews quick. Nothing of your work is lost.
- **Reset All Preferences to Default...** sets all preferences back.

## Report a problem

1. Choose `Help > Report a Problem...`. The window has already filled in your version, your system, your graphics card and the last errors. The names of your folders and files are not in it.
2. Write three things: what you did, what you expected, and what happened instead.
3. Click **Copy All** and give the text to whoever looks after this copy of BetterEffects.

Nothing is sent from there by itself. If you can, give the project along, or a small one in which the same thing happens. A picture of the window often helps, too.

Does it happen every time? Then choose `Help > Enable Logging` and do it once more. BetterEffects then writes down more of what it does. `Help > Reveal Logging File` shows the file, so that you can give it along.

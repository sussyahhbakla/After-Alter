# Projects and settings from After Effects

BetterEffects opens After Effects projects and saves your changes back into them. You can start a project in After Effects, go on here, and open it in After Effects again. You can bring your preferences, shortcuts and workspaces along, too.

## Open a project

Choose `File > Open Project...` and pick the file.

| File | What happens |
| --- | --- |
| `.aep`, `.aepx` | The project opens. `File > Save` writes into the same file |
| `.aet` (template) | A new project opens with the content of the template. The template stays as it is |
| `.mogrt` | See [Motion Graphics templates](#motion-graphics-templates) |

Compositions, layers, keyframes, expressions, masks, shapes, text, effects, layer styles, markers, time remapping, tracking data, paint strokes, puppet pins and Essential Graphics come over. The compositions that were open in After Effects are open here again.

If a file is missing or something could not be read, a window tells you after opening. Its list names the composition and the layer. **Copy** puts the list on the clipboard.

A project saved by After Effects 2025 or older opens as "(converted)". `File > Save` then asks for a new name. The old file stays as it is, so the older After Effects can still open it.

For projects from another computer, see also [BetterEffects on Linux](linux.md#projects-from-windows-or-a-mac).

## Missing footage

Footage that is not found is shown as color bars.

1. Double-click it in the Project panel. Or right-click it and choose **Link Missing Footage...**.
2. Choose the file.

Other missing files that moved along with it are then found, too.

`File > Dependencies > Find Missing Footage` shows only the missing files in the Project panel. Clear the search field to see everything again.

## Missing effects

An effect that BetterEffects does not have stays on its layer, with all its settings and keyframes. The picture is drawn without it. When you save the project, After Effects finds the effect there again.

- `File > Dependencies > Find Missing Effects` shows the compositions with such effects.
- For the effects of After Effects itself, see [Effects](effect-reference.md#all-effects).
- For effects of plug-ins that you installed in After Effects, see [Plug-ins](plug-ins.md#plug-ins-made-for-after-effects).

## Add a project to the open one

`File > Import > After Effects Project...` puts another project into a folder in your Project panel. One `Ctrl+Z` removes it again.

You can also drag the file onto the window. If you drop it on the Project panel, it is added to the open project. If you drop it anywhere else, it opens instead.

Only After Effects projects can be added in this way, not `.bae` files.

## Save as an After Effects project

- If you opened the project from an `.aep` file, `File > Save` writes your changes into that file. What you did not change stays exactly as After Effects wrote it.
- If you made the project here, choose `File > Save As > Save As...` and the type **After Effects Project (.aep)**.

The files are made for After Effects 2026 (version 26). For older versions: see [A copy for an older After Effects](#a-copy-for-an-older-after-effects).

Before BetterEffects overwrites a file, it reads the new one back and compares it with your project. If something is missing, it does not save, and tells you. It also does not overwrite a file that another program changed after you opened it.

Before you give an important project to somebody, open it once in After Effects and look at it.

If you go back to After Effects later, keep the `.aep`. If you work only here, BetterEffects' own `.bae` is better, because it keeps everything: see [Project files](project-files.md).

### Backups

Each time you save over an `.aep`, the old file goes into the folder `BAE Backups` beside your project, with date and time in its name. The very first one and the last ten are kept. To go back, open the backup and save it somewhere else.

In rare cases BetterEffects cannot put a change into the old file and writes the whole file again. What it does not understand of the old file is then only in the backup. The status bar tells you when this happens, and what the backup is called.

### What an After Effects project cannot hold

Sometimes a project has something for which After Effects has no place. Before saving, a list shows what it is and where. If you click **Save Anyway**, the file is written without these things. They stay in your open project until you close it. To keep them, save a second copy as `.bae`.

These things are on the list most often:

- the effects Apply Color LUT, Numbers and Object Matte (Roto Brush in older versions), when you added them here
- color spaces and displays that you chose from an OCIO file
- LUTs in the formats `.spi1d` and `.spi3d` in Lumetri Color

Some things are in the file, but do not work at once in After Effects:

- Effects that only BetterEffects has, for example those from the [Plug-in Market](plug-ins.md#plug-in-market). After Effects shows them as missing.
- Fonts that are not on this computer. Their names stay in the file.
- Missing footage. You can link it again in After Effects.

### LUTs in Lumetri Color

A `.cube` file that you chose in Lumetri Color is saved in a folder beside the project. The folder has the name of the project with `LUT` after it. Move this folder along with the project. If After Effects does not find the LUT after a move, choose the file there again.

### A copy for an older After Effects

`File > Save As` has three commands for this:

- `Save a Copy As 25.x... (Test)`
- `Save a Copy As 24.x... (Test)`
- `Save a Copy As 23.x... (Test)`

The open project does not change. If your project has something that the older version does not support, a list tells you first. In a copy for 23.x, 3D models, 3D shapes such as Cube and Sphere, and environment lights become empty layers with the same names.

"Test" means that nobody has opened such copies in these older versions yet. Try the copy there before you rely on it.

`Save a Copy As XML...` writes an `.aepx` file.

## Motion Graphics templates

`File > Open Project...` opens a `.mogrt` file, too. BetterEffects unpacks it into a folder beside the template and opens the project in it. `File > Save` writes into this folder. The template itself never changes.

- Only templates made in After Effects can be opened. Those made in Premiere Pro have no project inside.
- BetterEffects cannot make `.mogrt` files. Save the project as `.aep`, open it in After Effects, and export the template there.

More about the controls inside such templates: see [Essential Graphics](essential-graphics.md).

## Bring your settings over

BetterEffects can import your preferences, keyboard shortcuts, workspaces and templates from After Effects. It only reads After Effects' files and changes nothing in them.

If the Windows disk is in this computer, you do not need to copy anything: see [BetterEffects on Linux](linux.md#projects-from-windows-or-a-mac).

On the computer with After Effects:

1. Quit After Effects. It writes the newest settings when it quits.
2. Open File Explorer, type `%APPDATA%\Adobe` into its address bar and press `Enter`.
3. Copy the folder `After Effects` to a USB stick or a shared folder.

Here:

1. Choose `File > Import from After Effects...`.
2. Click **Choose Folder...** and choose the copied folder. If it has the settings of several versions, choose one at **Settings of:**.
3. On the left, check what you want. On the right you see for each part how it is now and how it will be.
4. Click **Import**.

<!-- picture: the window Import from After Effects, with the parts at the left and the old and new values at the right -->

| Part | What comes over |
| --- | --- |
| Preferences | What you changed in After Effects is checked. What still has After Effects' default is listed below, unchecked |
| Keyboard Shortcuts | Your own set. It becomes a preset in `Edit > Keyboard Shortcuts` and is used at once |
| Workspaces | The one you used last and those you made. They are in `Window > Workspace`, beside the ones that were there |
| Where Script Panels Are | Script panels open in the same places. Install the scripts first: see [Scripts](scripting.md#install-a-script) |
| Render Templates | The Render Settings and Output Module templates that you made |
| Recent Projects | Unchecked at first. Only projects whose files are on this computer |

Afterwards the window lists what was not imported, and why. Click **Done** to keep everything, or **Put Back** to undo the import. You can also undo it later: open the window again and click **Put Back**. What you have changed since then stays as it is.

Two things do not come over: your favorite fonts, and the data that plug-ins and scripts store for themselves, because it can contain licenses.

The same window opens from `Edit > Preferences > Startup & Repair...`.

## What looks different

- **`wiggle()` and `random()`** move as much and as fast as in After Effects, but the values of single frames differ. If a position matters, turn the expression into keyframes in After Effects first (`Animation > Keyframe Assistant > Convert Expression to Keyframes`).
- **Mercury Software Only.** A project made with this setting in After Effects keeps it (`File > Project Settings...`, tab **Video Rendering and Effects**). BetterEffects uses the graphics card either way. The setting only changes how colors are rounded in 8 and 16 bits. Leave it as it is.
- **Roto Brush** is called Object Matte now. The strokes that you drew in After Effects are kept for the file, but BetterEffects does not use them, and the list after opening says so. Draw new strokes here with the Object Matte Tool: see [Cut out a person](everyday.md#cut-out-a-person). Or render the clip with transparency in After Effects and use that movie here.
- **Puppet.** If you add or delete pins here, After Effects makes a new mesh. The edges can differ a little.
- **Fonts.** A font that is missing here is replaced on the screen: see [BetterEffects on Linux](linux.md#fonts).
- **One person at a time.** Several people cannot work in one `.aep` together. They can in a `.bae` project: see [Working together](working-together.md).

Some effects do not match After Effects to the last pixel: see [Effects](effect-reference.md#how-close-to-after-effects).

## What BetterEffects does not have

| In After Effects | In BetterEffects |
| --- | --- |
| Other programs and services of Adobe: Bridge, Media Encoder, Premiere Pro, Audition, Dynamic Link, Libraries, Adobe Fonts, Team Projects | Their commands are in the menus, but they stay gray. For movies, use the [Render Queue](formats.md#export-a-movie). To work with others, see [Working together](working-together.md) |
| Plug-ins (`.aex`) and extension panels (`.zxp`) | See [BetterEffects on Linux](linux.md#what-does-not-work-yet) |
| Export of `.mogrt` files | See [Motion Graphics templates](#motion-graphics-templates) |
| Cinema 4D files | Import 3D models as `.glb`, `.gltf`, `.obj` or `.fbx` |
| Mocha | The Tracker panel follows points, masks and the camera |
| A few effects | They do nothing: see [Effects](effect-reference.md#effects-that-do-nothing-here) |
| A few shortcuts | See [Shortcuts that do nothing here](shortcuts.md#shortcuts-that-do-nothing-here) |

These commands are gray as well:

- `File > Watch Folder...`
- `Layer > New > Content-Aware Fill Layer...`. The panel `Window > Content-Aware Fill` works.
- `Layer > Time > Align Video to Data`
- the two looks of Kodak film in `View > Simulate Output`
- **Face Tracking (Outline Only)** and **Face Tracking (Detailed Features)** at **Method:** in the Tracker panel

## Export a script or a web animation

- `File > Export > AE Script (.jsx)...` writes the whole project as a script. Run it in After Effects, and it builds the project there. This is a second way for the rare case that an `.aep` file causes trouble. Paint strokes are not included.
- `File > Export > Lottie (.json)...` writes the open composition as a Lottie animation for web pages and apps. Text becomes shapes, and expressions become keyframes. A list shows what Lottie does not support.

## From a terminal

This makes an `.aep` file without opening a window:

```sh
bae export-aep Film.bae -o Film.aep
bae export-aep Film.bae -o Film-24.aep --for 24.x
```

`--for` can be `26.x`, `25.x`, `24.x` or `23.x`. The new file must not exist yet. The command prints what had no place in it.

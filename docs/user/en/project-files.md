# Project files

This page shows how to save a project, how to give it to somebody else, and how to get back to an earlier state.

## Three kinds of file

| File | What is in it | Use it for |
| --- | --- | --- |
| `.bae` | Only the project. The footage stays where it is | Your daily work |
| `.baez` | The project with all its footage, and the fonts whose license allows it, but not those of the system | Another computer, the archive, [working together](working-together.md) |
| `.aep` | A project of After Effects | People who use After Effects: see [Save as an After Effects project](after-effects.md#save-as-an-after-effects-project) |

`File > Save As > Save As...` turns one kind into another. Choose the kind in the window where you type the name.

A `.bae` remembers where its footage is, starting from the project file. Keep both in one folder, and you can move or copy that folder: everything is still found. For footage on another disk, or in a distant folder, it remembers the full path.

## Save

`Ctrl+S` saves. You can go on working while it does so. `Ctrl+Alt+Shift+S` saves into a new file with the next number, for example `Film 2.bae` after `Film.bae`.

- **Saving as `.baez` for the first time** takes longer, because all footage is copied into the file. The status bar at the lower left shows the progress. You can cancel. The old file then stays as it was. After that, only what has changed is written.
- **If a `.baez` stays large** after you removed footage, close the project: once more than a quarter of the file is unused, the space is freed then.
- **If the power fails while you save,** open the project again. You get it as it was at the save before that one, and a message says so. Save once more, and everything is in order.

## While the project is open

While a `.bae` or `.baez` is open, there is a hidden folder beside it. It holds the changes that are not in the file yet. When you close the project, the folder goes away.

- Do not delete this folder.
- Save and close the project before you move or copy it.
- You may rename the project in the file manager. BetterEffects notices.

## Automatic copies

BetterEffects saves a copy of your project every 5 minutes, if you changed something. The project itself is not touched.

| Project | Where its copies are |
| --- | --- |
| You saved it at least once | In the folder `BAE Auto-Save` beside the project. The last 3 are kept: `Film auto-save 1.bae` and so on |
| You never saved it | In a folder of the program: see [Where things are](linux.md#where-things-are). They are kept for 30 days |

To go back to a copy, open it with `File > Open Project...`. It opens as a new, unsaved project, so saving it overwrites nothing.

`Edit > Preferences > Project...` has the settings:

- **Save Every:** is the time between two copies.
- **Maximum Project Versions:** is how many are kept.
- **Save When Starting Render Queue** makes one more before each render.
- **Auto-Save Location** lets you choose another folder, for example on a second disk.

If a copy cannot be written, a message tells you why. BetterEffects tries again every minute.

## Give a project to somebody

| For whom | What to do |
| --- | --- |
| Somebody outside, for example a client | `File > Dependencies > Package Project...` |
| Your own archive, or another disk: a folder with the project and its footage | `File > Dependencies > Collect Files...` |
| A colleague who works on it with you | Save it as `.baez` |
| Somebody with After Effects | Save it as `.aep` and send the footage along |

**Package Project** writes a fresh copy of the project. Earlier states, the names of the people who worked on it and the folders of your computer are not in it. An ordinary `.baez` does contain earlier states and names, and may contain footage that you have deleted, so do not send it to people outside.

- **Collect Source Files:** says which footage is included: all of it, or only what certain compositions need.
- **Consolidate and Trim** keeps only the parts of long movies that you use. The number below it sets how many extra frames are kept at both ends.
- **Transcode Exact Frames** cuts these movies to the frame, but compresses them once more. Without it, a little more is kept, without any loss.
- **Collect Fonts** includes the fonts whose license allows it, but not those of the system.
- **Save As:** makes one file (**Single Package (.baez)**) or a folder (**Folder with Project and Footage**).

At the end, a list names what is missing, and the fonts that could not be included. The other person has to install these.

**Collect Files** makes a folder. In it are a `.bae`, the footage in the folder `assets`, and a report as a text file. The fonts are not in it, but the report names them. You can move the folder wherever you like. **Generate Report Only** writes only the report, for example to see which fonts and effects a project needs.

**Reduce Project** in both windows leaves out what the chosen compositions do not use. It is gray as long as **Collect Source Files:** says **All**.

## Missing footage and fonts

When you open a project, a window names what is not there.

- **Footage** that is missing is shown as color bars. Double-click it in the Project panel and choose its file. Other files that moved along with it are then found, too: see [Missing footage](after-effects.md#missing-footage).
- **Fonts** that are missing are replaced on the screen. The project keeps their names. Install them, and the text looks right again: see [Fonts](linux.md#fonts).

## Go back

| What you want | How |
| --- | --- |
| Undo the last steps | `Ctrl+Z`. `Window > History` lists the steps |
| Get everything back as you saved it last | `File > Revert` |
| Keep a named version that you can return to at any time | `File > Save Version...`, later `Window > Version History`. You can get back a single layer from it, too: see [Versions](working-together.md#versions) |
| Find out what was changed, and undo only that | `Window > Activity Log`: see [Who changed what](working-together.md#who-changed-what) |
| Get the state of a few minutes ago | [Automatic copies](#automatic-copies) |
| Get an `.aep` back as it was before you saved it here | The folder `BAE Backups` beside it: see [Backups](after-effects.md#backups) |
| Get back work that was not saved when the program closed | [It closed before you saved](trouble.md#it-closed-before-you-saved) |

Versions are kept in `.bae` and `.baez` files only.

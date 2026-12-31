# Project files

How to save a project, how to give it to somebody else, and how to get back to an earlier state.

## Three kinds of file

| File | What is in it | Take it for |
| --- | --- | --- |
| `.bae` | Only the project. The footage stays where it is | Your daily work |
| `.baez` | The project with all its footage, and the fonts whose license allows it, but not those of the system | Another computer, the archive, [working together](working-together.md) |
| `.aep` | A project of After Effects | People who use After Effects: see [Save as an After Effects project](after-effects.md#save-as-an-after-effects-project) |

`File > Save As > Save As...` turns one kind into another. Choose the kind in the window where you type the name.

A `.bae` remembers where its footage is as seen from the project. So keep both in one folder. You can then move or copy this folder, and everything is found again. Only for footage on another disk, or in a folder far away, it remembers the whole path.

## Save

`Ctrl+S` saves. You can go on working while it does so. `Ctrl+Alt+Shift+S` saves into a new file with the next number, for example `Film 2.bae` after `Film.bae`.

- **The first time as `.baez`** takes longer, because all footage is copied into the file. The status bar at the lower left shows how far it is. You can cancel; the old file then stays as it was. Later, only what has changed is written.
- **A `.baez` stays large** after you removed footage from the project? The space is freed when the project is closed, as soon as more than a quarter of the file is not used any more.
- **The power failed while saving?** Open the project again. You get the state of the last save, and a message says so. Save once more, then all is well.

## While the project is open

While a `.bae` or `.baez` is open, a hidden folder lies beside it. In it are the changes that are not in the file yet. When you close the project, the folder goes away.

- Do not delete this folder.
- Do not move the project into another folder, and do not copy it. Save and close it first.
- You may rename the project in the file manager. BetterEffects goes along.

## Automatic copies

BetterEffects saves a copy of your project every 5 minutes, if you changed something. The project itself is not touched.

| Project | Where its copies are |
| --- | --- |
| You saved it at least once | In the folder `BAE Auto-Save` beside the project. The last 3 are kept: `Film auto-save 1.bae` and so on |
| You never saved it | In a folder of the program, see [Where things are](linux.md#where-things-are). They are kept for 30 days |

To go back to a copy, open it with `File > Open Project...`. It opens as a project that is not saved yet. So nothing is written over when you save it.

`Edit > Preferences > Project...` has the settings:

- `Save Every:` is the time between two copies.
- `Maximum Project Versions:` is how many are kept.
- `Save When Starting Render Queue` makes one more before each render.
- `Auto-Save Location` lets you choose another folder, for example on a second disk.

If a copy cannot be written, a message tells you why. BetterEffects tries again every minute.

## Give a project to somebody

| For whom | What to do |
| --- | --- |
| Somebody outside, a client | `File > Dependencies > Package Project...` |
| Your own archive, or another disk: a folder with the project and its footage | `File > Dependencies > Collect Files...` |
| A colleague who works on it with you | Save it as `.baez` |
| Somebody with After Effects | Save it as `.aep` and send the footage along |

**Package Project** writes the project anew, as it is now. Earlier states, names of authors and the folders of your computer are not in it. A plain `.baez` does hold earlier states and names, and may hold footage that you have deleted. So do not send that one to people outside.

- `Collect Source Files:` says which footage goes along: all of it, or only what certain compositions need.
- `Consolidate and Trim` keeps only the parts of long movies that you use. The number below it says how many frames more stay at both ends.
- `Save As:` makes one file (`Single Package (.baez)`) or a folder (`Folder with Project and Footage`).

At the end, a list names what is missing, and the fonts that could not be put in. The other person has to install these.

**Collect Files** makes a folder. In it are a `.bae`, the footage in the folder `assets`, and a report as a text file. The fonts are not in it, but the report names them. You can move the folder wherever you like. `Generate Report Only` writes only the report, for example to see which fonts and effects a project needs.

`Reduce Project` in both windows leaves out what the chosen compositions do not use. It is gray as long as `Collect Source Files:` says `All`.

## Footage or fonts are missing

When you open a project, a window names what is not there.

- **Footage** that is missing shows color bars. Double-click it in the Project panel and choose its file. The others that moved along with it are found by themselves. More: [Missing footage](after-effects.md#missing-footage).
- **Fonts** that are missing are replaced on the screen. The project keeps their names. Install them, and the text looks right again: see [Fonts](linux.md#fonts).

## Go back

| You want | How |
| --- | --- |
| Take back the last steps | `Ctrl+Z`. `Window > History` lists the steps |
| Everything as you saved it last | `File > Revert` |
| A state with a name, to which you can return any time | `File > Save Version...`, later `Window > Version History`. You can get back a single layer from it, too: see [Versions](working-together.md#versions) |
| Find out what was changed, and undo only that | `Window > Activity Log`: see [Who changed what](working-together.md#who-changed-what) |
| The state of a few minutes ago | [Automatic copies](#automatic-copies) |
| An `.aep` as it was before you saved it here | The folder `BAE Backups` beside it: see [Backups](after-effects.md#backups) |
| Work that was not saved when the program closed | [It closed before you saved](trouble.md#it-closed-before-you-saved) |

Versions are kept in `.bae` and `.baez` files only.

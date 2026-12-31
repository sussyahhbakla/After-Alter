# Working together

Several people can change one project at the same time, each at their own computer. Everybody sees what the others do about a second later. You need no account and no server, only a folder that all of you can open.

This works with BetterEffects' own project files, `.bae` and `.baez`. An After Effects project is for [one person at a time](#after-effects-projects).

You work alone? Then only [Versions](#versions) and [Branches](#branches) are of use to you.

## Open the same project

1. Save the project as `.bae` or `.baez` into a folder that everybody can reach, for example on a network drive.
2. Everybody opens this file with `File > Open Project...`.

That is all. There is nothing to switch on, and nobody has to invite anybody.

- Take `.baez` if you are not sure. The footage is inside the file. If somebody imports a new movie or picture, it is put into the file by itself, and the others have it, too.
- With `.bae`, the footage stays outside. Put it into the shared folder as well.
- Everybody should have the same version of BetterEffects.

More about the two kinds of file: [Project files](project-files.md).

## Your name and color

The others see the name of your user account. For another name, choose `Edit > Preferences > Project...` and type it at `Your Name for Collaborators:`. BetterEffects gives everybody a color of their own.

In the same place you can switch off that you see the mouse pointers of the others (`Show Collaborators' Pointers`) or that they see yours (`Share My Pointer Position`).

## What you see of the others

- **Faces.** At the top, left of the workspaces, there is a colored circle for each person, with the first letter of the name. After the fifth one a number says how many more there are. Point at a face to read who it is and where they work.
- **Marks.** What somebody has selected gets a frame in their color, in the Timeline and in the Composition panel. You also see their mouse pointer and a thin line at their current time.
- **Dots.** In the Project panel, a dot beside a composition shows who has it open.
- **Values.** While somebody changes a value, a small colored square stands behind it.

<!-- picture: the toolbar with two faces and the word Online, and a layer with somebody's frame in the Timeline -->

Nothing is locked. You can work on the same layer as somebody else.

### Follow somebody

Click a face, and you go where this person goes: the same composition, the same time. This is good for showing something. `Esc` stops it, and so does moving the time yourself.

`Window > Collaborators` lists everybody. One click on a name goes there once. The button `Follow` follows.

## When two people change the same thing

You move a layer, somebody else changes its color: both stay. Only when two people change the very same value, one of them counts, for everybody the same. A message says whose: it begins with the name of the other person and ends with `their value is used.` or `your value is used.`

`Ctrl+Z` takes back only your own steps, never those of the others.

## Is everything all right?

The word at the top, left of the workspaces, tells you. It only speaks of the project file, not of the internet, so you also see it when you work alone. Click it for more.

| Word | Meaning |
| --- | --- |
| `Online` (green) | All is well. The others get your changes |
| `Reconnecting…` (amber) | The shared folder does not answer. Go on working: see [below](#when-the-connection-breaks) |
| `Read-only` (amber) | You may look, but not change anything: see [below](#people-who-may-only-look) |
| `Single-user editing` (gray) | An After Effects project |
| `Another BAE on this computer is already connected to this project.` (red) | The project is open in a second window on your computer. Close one of them |
| `The shared folder cannot be used.` (red) | The project's folder is gone or cannot be read |

A star after the file name in the title of the window means: something is not saved yet, or has not reached the others.

## When the connection breaks

Go on working. Your changes stay on your computer and are sent as soon as the folder answers again. BetterEffects tries this by itself. To see what is wrong, click `Reconnecting…`. `Retry` there tries at once.

When it is back, a message says so. If somebody changed the same values in the meantime, it also says how many of your changes were replaced. Click `Show Changes` to see them.

If the folder does not come back, auto-save puts a copy of the project on your own computer. The status bar names the place. The next time you open the project, BetterEffects asks whether you want to open this copy.

## Save, close, quit

- The others get your changes without saving. `File > Save` writes the present state of everybody into the file. Do this now and then, and before you copy the file.
- When you close the project while others are in it, BetterEffects sends what is still missing and closes without a question. It asks only if something could not be sent.
- If nobody else is there, it asks whether to save, as with any other file.
- `File > Save As > Save As...` makes a new project of your own. The others go on in the old one.
- You cannot save over a project that others have open. Choose another name.

While somebody has `Film.bae` open, a hidden folder `.Film.bae-team` lies beside it. It carries the changes between the computers. Leave it alone: the last one who closes the project writes everything into the file, and the folder goes away. If a computer crashed, the folder stays, and nothing in it is lost: the changes are back when the project is opened again.

## People who may only look

Somebody who may read the file but not write it can open it, too. `Read-only` stands at the top, and the commands that change something are gray.

They can play it, look around, watch the others work and look at older versions. They cannot change, save or restore anything.

## Versions

A version is a state of the project to which you can go back. This works for a project you edit alone, too.

- Every 10 minutes BetterEffects keeps one by itself, if something was changed. After an hour it keeps one per hour, after a day one per day, for 30 days.
- `File > Save Version...` keeps one with a name, for example "Sent to the client". It stays until you delete it. Save the project afterwards (`Ctrl+S`), so that the version gets into the file.

**Versions need a `.bae` or `.baez` file.** An After Effects project cannot hold them. In an `.aep` you can make versions and branches, but they are gone when you close the project.

`File > Collaborate > Version History` shows them all. If the buttons of the panel are cut off, make the column wider: drag its left edge.

<!-- picture: the Version History panel with a version selected, the changes since then, and the buttons below -->

| What you want | How |
| --- | --- |
| Look at an old version | Double-click it. `Return` brings you back to the present |
| See what has changed since then | Click it and read the list below, `Changes since this version:` |
| Go back to it | `Restore...` |
| Get back only one layer, also a deleted one | `Restore This Layer...` in that list |
| Keep an automatic version for good | Right-click it, `Keep Snapshot...` |

Restoring is one step: `Ctrl+Z` takes it back. In a shared project it counts for everybody, so tell the others first.

How often versions are made and how long they stay: `Edit > Preferences > Project...`, `Version History`.

## Branches

A branch is a second line of the same project. You can try something there while the main line stays as it is. Later you take the changes over, or you throw the branch away. The title of the window names the branch you are on.

1. Choose `File > Branches > New Branch...` and give it a name. You are on the branch now.
2. Work as usual. The others can go to the branch, too.
3. With `File > Branches > Switch To` you change between `Main Line` and the branches.
4. To take the changes over, choose `File > Branches > Merge...`. If the same value was changed on both lines, you choose which one counts. BetterEffects keeps a version from before the merge, so you can go back.
5. To throw the branch away, choose `File > Branches > Delete Branch...` while you are on it. This cannot be undone.

## Who changed what

`File > Collaborate > Activity Log` lists the changes, the newest first. At `Show:` you can choose one person. Click a line to go to the place.

Right-click a line for `Go Back to Before This...` or `Undo Only This...`. Both ask first, count for everybody, and can be undone with `Ctrl+Z`.

## After Effects projects

An `.aep` or `.aepx` is always edited by one person. At the top stands `Single-user editing`.

If several of you want to work on it, save it as `.bae` or `.baez` first (`File > Save As > Save As...`). When you are done, save it as an After Effects project again for those who use After Effects.

Versions and branches do not stay in such a file. What you have there are the copies that BetterEffects makes at each save: see [Backups](after-effects.md#backups).

## What not to do

- **No cloud folders** (Nextcloud, Dropbox, OneDrive, Syncthing). Each computer has a copy of its own there, so you do not see each other, and changes can get lost. Take a network drive, where all of you open the same file.
- **Do not move the project** to another folder while somebody has it open. Renaming it in its folder is fine.
- **Do not copy the file** while others work on it, unless you have just saved.
- **Do not open a project twice** on the same computer.
- **Do not touch the hidden folder** beside the project.

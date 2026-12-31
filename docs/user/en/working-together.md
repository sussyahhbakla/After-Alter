# Working together

This page shows how several people change one project at the same time, each at their own computer. Everybody sees what the others do about a second later. You need no account and no server, only a folder that all of you can open.

If you work alone, only [Versions](#versions) and [Branches](#branches) matter to you.

This works with BetterEffects' own project files, `.bae` and `.baez`. An After Effects project is for [one person at a time](#after-effects-projects).

## Open the same project

1. Save the project as `.bae` or `.baez` into a folder that everybody can reach, for example on a network drive.
2. Everybody opens this file with `File > Open Project...`.

That is all. There is nothing to turn on, and nobody has to invite anybody.

- Use `.baez` if you are not sure. The footage is inside the file. If somebody imports a new movie or picture, it is added to the file automatically, and the others get it, too.
- With `.bae`, the footage stays outside. Put it into the shared folder as well.
- Everybody should have the same version of BetterEffects.

More about the two kinds of file: see [Project files](project-files.md).

## Your name and color

The others see the name of your user account. To use another name, choose `Edit > Preferences > Project...` and type it at **Your Name for Collaborators:**. BetterEffects gives everybody a color of their own.

There you can also hide the mouse pointers of the others (**Show Collaborators' Pointers**) or your own (**Share My Pointer Position**).

## What you see of the others

- **Circles.** At the top, left of the workspaces, there is a colored circle for each person, with the first letter of the name. Point at it to read who it is and where they work. There is room for five circles. If there are more people, the last circle says how many more, for example "+3". Click it to see all of them.
- **Marks.** What somebody has selected gets a frame in their color, in the Timeline and in the Composition panel. You also see their mouse pointer and a thin line at their current time.
- **Dots.** In the Project panel, a dot beside a composition shows who has it open.
- **Values.** While somebody changes a value, a small colored square appears beside it.

<!-- picture: the toolbar with two circles and the word Online, and a layer with somebody's frame in the Timeline -->

Nothing is locked. You can work on the same layer as somebody else.

### Follow somebody

Click a circle, and you go where this person goes: the same composition, the same time. This is handy when somebody wants to show you something. `Esc` stops it, and so does moving the time yourself.

`Window > Collaborators` lists everybody. One click on a name goes there once. The button **Follow** follows.

## When two people change the same thing

If you move a layer while somebody else changes its color, both changes stay. Only when two people change the very same value does one of them win, and it is the same one for everybody. A message tells you which: it begins with the name of the other person and ends with "their value is used." or "your value is used."

`Ctrl+Z` undoes only your own steps, never those of the others.

## Check the connection

The word at the top, left of the workspaces, tells you whether everything is all right. It is about the project file, not about the internet, so you see it even when you work alone. Click it for more.

| Word | Meaning |
| --- | --- |
| "Online" (green) | All is well. The others get your changes |
| "Reconnecting…" (amber) | The shared folder does not answer. Go on working: see [When the connection breaks](#when-the-connection-breaks) |
| "Read-only" (amber) | You may look, but not change anything: see [People who may only look](#people-who-may-only-look) |
| "Single-user editing" (gray) | An After Effects project |
| "Another BAE on this computer is already connected to this project." (red) | The project is open in a second window on your computer. Close one of them |
| "The shared folder cannot be used." (red) | The project's folder is gone or cannot be read |

A star after the file name in the title of the window means: something is not saved yet, or has not reached the others.

## When the connection breaks

Go on working. Your changes stay on your computer and are sent as soon as the folder answers again. BetterEffects tries this by itself. To see what is wrong, click "Reconnecting…". The button **Retry** there tries at once.

When it is back, a message says so. If somebody changed the same values in the meantime, it also says how many of your changes were replaced. Click **Show Changes** to see them.

If the folder does not come back, auto-save puts a copy of the project on your own computer. The status bar names the place. The next time you open the project, BetterEffects asks whether you want to open this copy.

## Save, close, quit

- The others get your changes without saving. `File > Save` writes everybody's work so far into the file. Do this now and then, and before you copy the file.
- When you close the project while others are in it, BetterEffects sends what is still missing and closes without a question. It asks only if something could not be sent.
- If nobody else is there, it asks whether to save, as with any other file.
- `File > Save As > Save As...` makes a new project of your own. The others go on in the old one.
- You cannot save over a project that others have open. Choose another name.

While somebody has `Film.bae` open, there is a hidden folder `.Film.bae-team` beside it. It carries the changes between the computers. Leave it alone: when the last person closes the project, everything is written into the file, and the folder goes away. If a computer crashed, the folder stays, and nothing in it is lost: the changes are back when the project is opened again.

## People who may only look

Somebody who may read the file but not write it can open it, too. They see "Read-only" at the top, and the commands that change something are gray.

They can play it, look around, watch the others work and look at older versions. They cannot change, save or restore anything.

## Versions

A version is a state of the project that you can go back to. This works for a project you edit alone, too.

- Every 10 minutes BetterEffects keeps a version by itself, if something was changed. From the last hour it keeps all of them, from the last day one per hour, and from the last 30 days one per day.
- `File > Save Version...` keeps one with a name, for example "Sent to the client". It stays until you delete it. Save the project afterwards (`Ctrl+S`), so that the version gets into the file.

**Versions need a `.bae` or `.baez` file.** An After Effects project cannot hold them. In an `.aep` you can make versions and branches, but they are gone when you close the project.

`Window > Version History` shows them all. If the buttons of the panel are cut off, make the panel wider: drag its left edge.

<!-- picture: the Version History panel with a version selected, the changes since then, and the buttons below -->

| What you want | How |
| --- | --- |
| Look at an old version | Double-click it. **Return** brings you back to the present |
| See what has changed since then | Click it and read the list below, **Changes since this version:** |
| Go back to it | **Restore...** |
| Get back only one layer, also a deleted one | **Restore This Layer...** in that list |
| Keep an automatic version for good | Right-click it and choose **Keep Snapshot...** |

Restoring is one step: `Ctrl+Z` undoes it. In a shared project it affects everybody, so tell the others first.

To set how often versions are made and how long they stay, choose `Edit > Preferences > Project...` and look below **Version History**.

## Branches

A branch is a second version of the project in the same file. You can try something there while the main version (**Main Line**) stays as it is. Later you bring the changes into the main version, or you throw the branch away. The title of the window names the branch you are on.

1. Choose `File > Branches > New Branch...` and give it a name. You are on the branch now.
2. Work as usual. The others can go to the branch, too.
3. With `File > Branches > Switch To` you change between **Main Line** and the branches.
4. To bring the changes into the main version, choose `File > Branches > Merge...`. If the same value was changed in both, you choose which one stays. BetterEffects keeps a version from before the merge, so you can go back.
5. To throw the branch away, choose `File > Branches > Delete Branch...` while you are on it. This cannot be undone.

## Who changed what

`Window > Activity Log` lists the changes, the newest first. At **Show:** you can choose one person. Click a line to go to the place.

Right-click a line for **Go Back to Before This...** or **Undo Only This...**. Both ask first, affect everybody, and can be undone with `Ctrl+Z`.

## After Effects projects

An `.aep` or `.aepx` is always edited by one person. At the top you see "Single-user editing".

If several of you want to work on it, save it as `.bae` or `.baez` first (`File > Save As > Save As...`). When you are done, save it as an After Effects project again for those who use After Effects.

Versions and branches do not stay in such a file. What you have there are the copies that BetterEffects makes at each save: see [Backups](after-effects.md#backups).

## What not to do

- **No cloud folders** (Nextcloud, Dropbox, OneDrive, Syncthing). Each computer has a copy of its own there, so you do not see each other, and changes can get lost. Use a network drive on which all of you open the same file.
- **Do not move the project** to another folder while somebody has it open. Renaming it in its folder is fine.
- **Do not copy the file** while others work on it, unless you have just saved.
- **Do not open a project twice** on the same computer.
- **Do not touch the hidden folder** beside the project.

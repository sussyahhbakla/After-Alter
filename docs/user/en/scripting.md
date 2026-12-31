# Scripts

A script does a series of steps for you, for example renaming 100 layers. BetterEffects runs scripts that were made for After Effects. Their files end in `.jsx`, `.jsxbin` or `.js`. Most of them work without changes.

Scripts are not expressions. An expression belongs to a property and calculates its value for each frame: see [Expressions](expression-reference.md).

## Run a script

1. Many scripts work with what is selected. So open the composition and select the layers first.
2. Choose `File > Scripts > Run Script File...` and pick the file.

Run only scripts from people you trust. A script can read all your files and change the whole project.

`File > Scripts > Recent Script Files` keeps the last ten. `Ctrl+Alt+Shift+D` runs the last one again.

## Install a script

An installed script is always in the menu.

- **A script that does its work and ends:** choose `File > Scripts > Install Script File...` and pick the file. It is in `File > Scripts` at once.
- **A script with a panel of its own:** choose `File > Scripts > Install ScriptUI Panel...` and pick the file. The panel is at the bottom of the `Window` menu at once. You can dock it like every other panel.

If you do not know which kind it is, look into the instructions of the script. "Copy it into the folder ScriptUI Panels" means the second kind.

If a script comes as a folder with several files, copy it by hand, because the menu accepts only one file:

1. Choose `Edit > Preferences > Plug-in & Script Folders...`. In the list, click the folder `Scripts` whose path begins with your home folder. Then click **Open Folder**. The file manager shows the folder. Open it.
2. Copy the script into it, with everything that belongs to it. If the script has a panel, its `.jsx` file must be directly in a folder with the name `ScriptUI Panels` there, not one folder deeper. Make this folder if it is missing.
3. Click **Search Again** in BetterEffects.

If you keep your scripts somewhere else, add that folder on the same page with **Add Folder...**. This also works with a copy of the folder `Scripts` from After Effects.

Two script panels of After Effects are built in, at the bottom of the `Window` menu: `Create Nulls From Paths.jsx` connects nulls with the points of a path, and `VR Comp Editor.jsx` is for 360-degree video.

To remove a script, delete its file in this folder and click **Search Again**.

Where the folder is: see [BetterEffects on Linux](linux.md#where-things-are).

## Stop a script

After a second, a small window "Running Script" shows the name of the script. Click **Cancel** or press `Esc` to stop it. What it did until then stays. `Ctrl+Z` undoes it.

There is no time limit. A long step, such as the import of a large file, is finished before the script stops.

## Undo

Everything that a script did is one step. One `Ctrl+Z` undoes it all. In a script panel, every click on a button is one step.

This applies only to the project. Files that a script wrote or deleted on your disk do not come back.

## Let scripts write files

A script may read files, but it may not write, delete or rename them, start other programs or use the internet. If a script needs this, for example to export a list, allow it:

1. Choose `Edit > Preferences > Scripting & Expressions...`.
2. Turn on **Allow Scripts to Write Files and Access Network**.

This applies to all scripts. Saving the project and rendering are always allowed.

## If a script does not work

| Message | What it means |
| --- | --- |
| "Permission denied (is Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network enabled?)" | See [Let scripts write files](#let-scripts-write-files) |
| "Unable to execute script at line …" | The script stopped there. Often nothing was selected, or no composition was open. What it did before stays. `Ctrl+Z` undoes it |
| "… is not supported by BAE scripting yet" | The script needs something that BetterEffects does not have |
| "This script needs a native library of its own, …" | The script includes a program part for Windows or the Mac (`.dll`). It cannot run here |
| "The script uses more memory than a script may (2 GB)." | Use it on fewer layers at a time |

Scripts that were made for Windows only: see [BetterEffects on Linux](linux.md#scripts).

## Write your own (for programmers)

`File > Scripts > Open Script Editor...` opens a panel where you can type or paste a script. Click **Run Script**. The panel keeps the text.

This example fades in the selected layers, from the current time on, for half a second:

```js
app.beginUndoGroup("Fade In");
var comp = app.project.activeItem;
for (var i = 0; i < comp.selectedLayers.length; i++) {
  var opacity = comp.selectedLayers[i].opacity;
  opacity.setValueAtTime(comp.time, 0);
  opacity.setValueAtTime(comp.time + 0.5, 100);
}
app.endUndoGroup();
```

The objects and commands are those of After Effects. A guide to all of them is on the web: <https://ae-scripting.docsforadobe.dev/>.

What is good to know when you write or change a script:

- Lists start with 1: `comp.layers[1]` is the layer at the top. Times are in seconds.
- `alert()` does not stop the script. All its messages come together in one window when the script has ended. `confirm()`, `prompt()` and dialogs wait for your answer.
- The language is the old JavaScript of After Effects' scripts. Write `var` and `function`. The newer `let`, `=>` and template strings are errors ("Expected: ;", "Illegal character").
- `#include "other.jsx"` loads a second file.
- For effects and properties, use their match name (`matchName`). It is the same in every language. To see the match name of an effect, right-click the effect's name in the Effect Controls panel and choose **About...**.
- `bae.commands.invoke(name, values)` runs any command of BetterEffects. `item.primPath` and `layer.primPath` give the names these commands need.
- Tasks with `app.scheduleTask()` stop after 30 seconds.
- `Socket` connects without encryption. For an `https` address, use `system.callSystem("curl …")`.

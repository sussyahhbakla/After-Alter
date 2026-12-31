# Change somebody's After Effects project

Somebody made an opener in After Effects. Now it needs another title, another color and another photo, and a new ending. This page shows how to change an `.aep` file here and how to give it back.

Take any After Effects project you have. You have none at hand? Open your [sunrise](first-project.md), choose `File > Save As > Save As...`, take the kind **After Effects Project (.aep)**, and go on with that one. If your project does not have what a step is about, for example a photo, leave the step out.

## Open it

### 1. Open the file

1. Press `Ctrl+O` and choose the `.aep` file.
2. If files or fonts are missing, a window names them. Close it and go on. How to bring them back: [Missing footage](after-effects.md#missing-footage) and [Fonts](linux.md#fonts).

You cannot spoil the file: before BetterEffects saves over an `.aep`, it puts the old one into the folder `BAE Backups` beside it.

### 2. Find your way

- The compositions that were open in After Effects are open here, too. None is open? Double-click the main one in the Project panel. `Composition > Composition Flowchart` shows which composition lies in which.
- Go to a moment when everything can be seen: click the blue time at the left of the Timeline, type for example `400`, and press `Enter`. This is 4 seconds.
- A layer can be a composition of its own. Double-click it to go into it. The names above the picture show where you are, and lead back.
- So many layers? Type a part of the name into the search field above them.

## Change it

### 3. The words

1. Double-click the text layer in the Timeline. All its text is selected.
2. Type the new text and press `Numpad Enter`.

Font, size and animation stay as they are.

### 4. The color

Many projects have one layer that holds the settings for all the others. It is often the first one, and is called Control, Settings or something like it.

1. Click this layer and press `F3`. Its settings appear in the Effect Controls panel at the left.
2. Click the color, choose another one, and click **OK**.

Everything that follows this layer changes along with it.

There is no such layer? Then change the color where it is: of a text or a shape in the Properties panel, of a solid with `Ctrl+Shift+Y`, of an effect in the Effect Controls panel.

A red number comes from an expression, often from such a layer. Change it there, not where it is red.

### 5. The photo

1. Press `Ctrl+I` and choose the new photo or movie. It appears in the Project panel. You see Effect Controls there? Click `Project` beside it.
2. Hold `Alt` and drag it from there onto the layer in the Timeline that is to show it.

It takes the place of the old one. Keyframes, effects and masks stay. If the new photo has another size, press `S` and change the scale until it fits.

The old photo is used in many places? Select it in the Project panel, press `Ctrl+H` and choose the new file. Then it changes everywhere.

## Add an ending

A sheet of color slides over the picture, and new words appear on it.

### 6. A sheet of color

1. Press `F2`, so that no layer is selected.
2. Double-click the rectangle in the toolbar. A new layer covers the whole picture.
3. Click the word `Stroke:`, choose the first button, which means none, and click **OK**.

There is no new layer? Then another layer was selected, and the rectangle has become its mask. Press `Ctrl+Z` and begin again with `F2`.

### 7. One color for everything

The sheet can take its color from the layer with the settings. Next time you change one color only.

1. Your project has no such layer? Make one: press `F2`, then `Ctrl+Alt+Shift+Y`. Choose `Effect > Expression Controls > Color Control` and set the color at the left.
2. Click the small arrow in front of the sheet. Open `Contents`, `Rectangle 1` and `Fill 1`, until you see the line `Color`.
3. Click the layer with the settings. Its color appears in the Effect Controls panel.
4. In the line `Color` of the sheet, there is a small spiral in the column `Parent & Link`. Drag it onto the name of the color in the Effect Controls panel. You do not see this column? Press `Shift+F4`.

The sheet now has the color of the other layer, and follows it.

### 8. Let it slide in

1. Go to the time when it is to come, for example `410`. Click the sheet and press `[`. Now it begins here.
2. Press `Ctrl+5` and type `from the right` into the search field. Double-click **From the Right**.
3. In the Effect Controls panel, set the second slider to `1920`. This is the width of the picture, so the sheet comes from outside.
4. The preset also lets the layer appear softly. To switch this off, press `T`, hold `Alt`, and click the stopwatch in front of `Opacity`.

### 9. The last words

Take a text that is there already. So the font and the animation fit.

1. Click the text layer. Press `Ctrl+D`, then `Ctrl+Shift+]`. The copy lies on top of everything.
2. Go to a time shortly after the sheet has come, and press `[`.
3. Go on until you see the text. Double-click its layer, type the new words, and press `Numpad Enter`.
4. Change the size and the position in the Properties panel.

Press `Space` and watch it from the beginning.

## Give it back

### 10. Save it

Press `Ctrl+S`. BetterEffects writes your changes into the `.aep` file.

The other person opens it in After Effects as always. New layers, texts and the movement from the preset are all there. BetterEffects is not needed for that. Only the few effects that After Effects does not have are missing: see [What an After Effects project cannot hold](after-effects.md#what-an-after-effects-project-cannot-hold).

- They have an older After Effects: `File > Save As` has copies for older versions. See [A copy for an older After Effects](after-effects.md#a-copy-for-an-older-after-effects).
- You used a new photo: send it along with the project.

### 11. Make the movie

1. Press `Ctrl+M`. Click the blue file name after `Output To:` and choose where the movie goes.
2. Click **Render**.

You need not wait. Go on with the next version: the movie shows the project as it was when you clicked **Render**.

## What to try next

- Your own logo in the opener: [A logo that comes alive](tutorial-logo.md).
- Let others change only a few things, without the Timeline: [Essential Graphics](essential-graphics.md).
- What else goes from one program to the other: [Projects and settings from After Effects](after-effects.md).

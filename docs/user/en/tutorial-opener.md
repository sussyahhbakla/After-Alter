# Change somebody's After Effects project

An opener is the short title sequence at the start of a video. Somebody made one in After Effects, and now it needs a new title, a new color, a new photo and a new ending. This page shows how to change an `.aep` file here and how to give it back.

Use any After Effects project you have. If you have none, open your [sunrise](first-project.md), choose `File > Save As > Save As...`, choose **After Effects Project (.aep)**, and work with that file. If your project does not have what a step is about, for example a photo, skip the step.

## Open it

### 1. Open the file

1. Press `Ctrl+O` and choose the `.aep` file.
2. If files or fonts are missing, a window names them. Close it and go on. How to bring them back: [Missing footage](after-effects.md#missing-footage) and [Fonts](linux.md#fonts).

You cannot damage the original: before BetterEffects saves over an `.aep`, it puts the old one into the folder `BAE Backups` beside it.

### 2. Find your way

- The compositions that were open in After Effects are open here, too. If none is open, double-click the main one in the Project panel. `Composition > Composition Flowchart` shows which composition is inside which.
- Go to a time at which you can see everything: click the blue time at the left of the Timeline, type for example `400`, and press `Enter`. This is 4 seconds.
- A layer can be a composition of its own. Double-click it to go into it. The names above the picture show where you are, and lead back.
- If there are many layers, type part of a name into the search field above them.

## Change it

### 3. The words

1. Double-click the text layer in the Timeline. All its text is selected.
2. Type the new text and press `Ctrl+Enter` or `Numpad Enter`.

Font, size and animation stay as they are.

### 4. The color

Many projects have one layer that holds the settings for all the others. It is often the first one, and is called Control, Settings or something like it.

1. Click this layer. Its settings are in the Effect Controls panel at the left. If you do not see the panel, press `F3`.
2. Click the color, choose another one, and click **OK**.

Everything that follows this layer changes along with it.

If there is no such layer, change the color where it is used: for a text or a shape in the Properties panel, for a solid with `Ctrl+Shift+Y`, for an effect in the Effect Controls panel.

A red number is calculated by an expression, which often reads it from such a layer. Change the number on that layer, not where it is red.

### 5. The photo

1. Press `Ctrl+I` and choose the new photo or movie. If a window asks about a sequence, turn off its check box and click **Import**: see [Import files](linux.md#import-files).
2. The photo appears in the Project panel. If the Effect Controls panel covers it, click the tab **Project**.
3. Hold `Alt` and drag the photo from there onto the layer in the Timeline that should show it.

It takes the place of the old one. Keyframes, effects and masks stay. If the new photo has another size, press `S` and change the scale until it fits.

If the old photo is used in many places, select it in the Project panel, press `Ctrl+H` and choose the new file. It then changes everywhere.

## Add an ending

A block of color slides over the picture, and new words appear on it.

### 6. A block of color

1. Press `F2`, so that no layer is selected.
2. Double-click the rectangle in the toolbar. A new layer covers the whole picture.
3. Click the word **Stroke:**, choose the first button, which means none, and click **OK**.

If no new layer appears, another layer was selected and the rectangle became its mask. Press `Ctrl+Z` and start again with `F2`.

### 7. One color for everything

The block can take its color from the layer with the settings. Then, next time, you change only one color.

1. If your project has no such layer, make one: press `F2`, then `Ctrl+Alt+Shift+Y`. Choose `Effect > Expression Controls > Color Control` and set the color at the left.
2. Click the small arrow in front of the block. Open **Contents**, **Rectangle 1** and **Fill 1**, until you see the row **Color**.
3. Click the layer with the settings. Its color appears in the Effect Controls panel.
4. In the row **Color** of the block, there is a small spiral in the column **Parent & Link**. Drag it onto the name of the color in the Effect Controls panel. If you do not see this column, press `Shift+F4`.

The block now has the color of the other layer, and follows it.

### 8. Let it slide in

1. Go to the time at which it should appear, for example `410`. Click the block and press `[`. Now it begins here.
2. Open the Effects & Presets panel at the right: click its name, or press `Ctrl+5`. Type `from the right` into its search field and double-click **From the Right**.
3. In the Effect Controls panel, set the slider **Amount 数量** to `1920`. This is the width of the picture, so the block comes from outside.
4. The preset also fades the layer in. To switch this off, press `T`, hold `Alt`, and click the stopwatch in front of **Opacity**.

### 9. The last words

Copy a text that is already there, so that the font and the animation match.

1. Click the text layer. Press `Ctrl+D`, then `Ctrl+Shift+]`. The copy is now on top of everything.
2. Go to a time shortly after the block has come in, and press `[`.
3. Go on until you see the text. Double-click its layer, type the new words, and press `Ctrl+Enter` or `Numpad Enter`.
4. Change the size and the position in the Properties panel.

Press `Space` and watch it from the beginning.

## Give it back

### 10. Save it

Press `Ctrl+S`. BetterEffects writes your changes into the `.aep` file.

If the project was made with After Effects 2025 or older, its name ends in "(converted)", and BetterEffects asks for a new file name instead. The old file stays as it is. The new one is for After Effects 2026.

The other person opens it in After Effects as usual. New layers, texts and the animation from the preset are all there. They do not need BetterEffects. Only the few effects that After Effects does not have are missing: see [What an After Effects project cannot hold](after-effects.md#what-an-after-effects-project-cannot-hold).

- If they use an older After Effects, save a copy for it: see [A copy for an older After Effects](after-effects.md#a-copy-for-an-older-after-effects).
- If you used a new photo, send it along with the project.

### 11. Make the movie

1. Press `Ctrl+M`. Click the blue file name after **Output To:** and choose where the movie should go.
2. Click **Render**.

You do not have to wait. Go on with the next version: the movie shows the project as it was when you clicked **Render**.

## What to try next

- Put your own logo into the opener: [A logo that comes alive](tutorial-logo.md).
- Let others change only a few things, without the Timeline: [Essential Graphics](essential-graphics.md).
- See what else goes from one program to the other: [Projects and settings from After Effects](after-effects.md).

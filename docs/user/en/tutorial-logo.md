# A logo that comes alive

In this tutorial you draw a small logo: a ring, three bars and a name. Then you bring it to life. The ring draws itself, the bars and the name rise one after the other, and at the end the ring breathes a little. For most of it you need no keyframes.

If you are new here, start with [Your first project](first-project.md). It explains the steps in more detail.

If you already have a logo, read this page once, then see [Your own logo](#your-own-logo).

<!-- picture: the finished logo: a green ring with three orange bars in it, the name below -->

## Draw it

### 1. A composition

1. Press `Ctrl+N` and type `Logo` as the name.
2. Set **Duration:** to `600`. This means 6 seconds.
3. Click the color beside **Background Color:**, type `F3EEE4`, and click **OK** in both windows.

### 2. The ring

1. In the toolbar, hold the mouse button on the rectangle until a list opens. Choose **Ellipse Tool**.
2. Click the word **Fill:**. Choose the first of the four small buttons, which means none, and click **OK**.
3. Click the word **Stroke:**. Choose the second button, which means one color, and click **OK**. Set the number beside it to `24` px. Click the color, type `2F5D50` and click **OK**.
4. Hold `Ctrl+Shift` and drag outward from a point a little above the middle of the picture. `Ctrl` lets the shape grow from this point, `Shift` keeps it round. Make the ring about half as high as the picture.
5. In the Timeline, click the new layer, press `Enter`, type `Ring` and press `Enter`.
6. Press `Ctrl+Alt+Home`. This puts the anchor point into the middle of the ring. A layer grows and turns around this point.

### 3. Three bars

1. Press `F2`. From the same list in the toolbar, choose **Rounded Rectangle Tool**.
2. Click **Stroke:** and choose none. Click **Fill:** and choose one color. Click the color beside **Fill:** and type `E07A3F`.
3. Draw a low bar inside the ring, at the left. Press `F2`. Draw a higher one beside it. Press `F2`. Draw the highest one at the right. Line up all three at the bottom.

`F2` deselects everything. In this way each bar gets a layer of its own, and can move on its own later.

### 4. The name

1. Press `F2`, then `Ctrl+T`. Click below the ring, type a name, and press `Ctrl+Enter` or `Numpad Enter`.
2. In the Properties panel at the right, set the size to `110` px. Under **Paragraph**, click the second button: centered. Click the color beside **Fill**, type `2F5D50` and click **OK**.
3. Set **Position** to `960` and `800`.

## Let it move

### 5. The ring draws itself

1. Click the small arrow in front of `Ring`. In the row **Contents**, click **Add:** and choose **Trim Paths**.
2. Open **Contents**, then **Trim Paths 1**. Press `Home`. Change **End** to `0` and click the stopwatch in front of it.
3. Click the blue time at the left, type `106` and press `Enter`. You are at 1 second and 6 frames. Change **End** to `100`.
4. Click the word **End** and press `F9`, for a soft start and a soft end.

**Trim Paths** says how much of a line you see. From 0 to 100, the ring is drawn as if with a pen.

### 6. The rest rises

1. Close `Ring` with its small arrow and press `Home`.
2. Click the lowest bar, `Shape Layer 1`. Hold `Shift` and click the name, at the top. Four layers are selected now, all but the ring. Start with the lowest one: in step 7, the layers begin in the order in which you selected them.
3. Open the Effects & Presets panel at the right: click its name, or press `Ctrl+5`. Type `rise in` into its search field, and double-click **Rise In** below **Entrances and Exits**.

All four rise and appear, without a single keyframe. In the Effect Controls panel at the left there are now two sliders. **Duration 时长** is the time the entrance takes, in seconds. **Amount 数量** is the distance the layer travels, in pixels.

### 7. One after the other

The four layers are still selected.

1. Choose `Animation > Keyframe Assistant > Sequence Layers...`.
2. Turn on **Overlap**. Set **Duration:** to `525` and click **OK**.

The layers are 6 seconds long and now overlap by 5 seconds and 25 frames, so each one starts 5 frames after the one before. For a longer wait, type a smaller number.

### 8. The ring breathes

1. Click `Ring` and press `S`. The row **Scale** appears.
2. Hold `Alt` and click the stopwatch in front of **Scale**. Or click the word **Scale** and press `Alt+Shift+=`. At the right, a field opens for text.
3. Type this into it, or copy it from here. Then click an empty place in the Timeline.

   ```js
   value * (1 + 0.05 * Math.sin(time * 3))
   ```

Such a line is called an expression. It is calculated again for every frame. `value` is the normal size of the ring. `0.05` is how much it grows, `3` is how fast. Try other numbers. More about this: see [Expressions](expression-reference.md).

## Save and export it

Press `Space` to watch it, and `Ctrl+S` to save it. Then press `Ctrl+M`.

**To show it to somebody,** choose a place at **Output To:** and click **Render**. You get an `.mp4` file.

**To put it over a movie:**

1. Click the small arrow after **Output Module:** and choose **High Quality with Alpha**.
2. Click the blue name beside it, set **Color:** to **Straight (Unmatted)**, and click **OK**.
3. Click **Render**.

You get a `.mov` file without the background color: see [Transparent background](formats.md#transparent-background).

**To use it in another project,** you do not need a movie. Choose `File > Save As > Save As...` and save it as **After Effects Project (.aep)**. Then open the other project and add this file to it: see [Add a project to the open one](after-effects.md#add-a-project-to-the-open-one). Only After Effects projects can be added, not `.bae` files. You can import the file in After Effects, too.

## Your own logo

- **From Illustrator, or as a PDF:** import it with `Ctrl+I`, drag it into the composition, and [turn it into shapes](illustrator.md#turn-it-into-shapes). For **Trim Paths**, the shape needs a stroke.
- **From Inkscape:** save it as SVG and import that: see [SVG files](illustrator.md#svg-files).
- **As a picture:** a PNG with a transparent background works for everything except step 5. If the parts of the logo should move one after the other, save each part as a separate picture.

## What to try next

- Try another entrance: **Pop In**, **Swing In** or **Bounce In** from the same folder. To remove a preset again, press `Ctrl+Z`.
- Let the name appear letter by letter: see [Add a title](first-project.md#add-a-title). Or use a preset from the folder **Text Motion**.
- See what each preset does: [Plug-ins that come with BetterEffects](plug-ins.md#what-comes-with-bettereffects).

# A logo that comes alive

You draw a small logo: a ring, three bars and a name. Then you bring it to life. The ring draws itself, the bars and the name rise one after the other, and at the end the ring breathes a little. For most of it you need no keyframes.

New here? Make [Your first project](first-project.md) before this one. It explains the steps in more detail.

You have a logo already? Read this page once, then see [Your own logo](#your-own-logo).

<!-- picture: the finished logo: a green ring with three orange bars in it, the name below -->

## Draw it

### 1. A composition

1. Press `Ctrl+N` and type `Logo` as the name.
2. Set `Duration:` to `600`. This means 6 seconds.
3. Click the color beside `Background Color:`, type `F3EEE4`, and click **OK** in both windows.

### 2. The ring

1. In the toolbar, hold the mouse button on the rectangle until a list opens. Choose **Ellipse Tool**.
2. Click the word `Fill:`. Choose the first of the four small buttons, which means none, and click **OK**.
3. Click the word `Stroke:`. Choose the second button, which means one color, and click **OK**. Set the number beside it to `24` px. Click the color, type `2F5D50` and click **OK**.
4. Hold `Ctrl+Shift` and drag outward from a point a little above the middle of the picture. `Ctrl` lets the shape grow from this point, `Shift` keeps it round. Make the ring about as high as half the picture.
5. In the Timeline, click the new layer, press `Enter`, type `Ring` and press `Enter`.
6. Press `Ctrl+Alt+Home`. This puts the anchor point into the middle of the ring. A layer grows and turns around this point.

### 3. Three bars

1. Press `F2`. From the same list in the toolbar, choose **Rounded Rectangle Tool**.
2. Click `Stroke:` and choose none. Click `Fill:` and choose one color. Click the color beside `Fill:` and type `E07A3F`.
3. Draw a low bar inside the ring, at the left. Press `F2`. Draw a higher one beside it. Press `F2`. Draw the highest one at the right. Let all three end at the same height.

`F2` deselects everything. So each bar gets a layer of its own, and can move on its own later.

### 4. The name

1. Press `F2`, then `Ctrl+T`. Click below the ring, type a name, and press `Numpad Enter`.
2. In the Properties panel at the right, set the size to `110` px. Under `Paragraph`, click the second button: centered. Click the color beside `Fill`, type `2F5D50` and click **OK**.
3. Set `Position` to `960` and `800`.

## Let it move

### 5. The ring draws itself

1. Click the small arrow in front of `Ring`. In the line `Contents`, click `Add:` and choose **Trim Paths**.
2. Open `Contents`, then `Trim Paths 1`. Press `Home`. Change `End` to `0` and click the stopwatch in front of it.
3. Click the blue time at the left and type `106`. You are at 1 second and 6 frames. Change `End` to `100`.
4. Click the word `End` and press `F9`, for a soft start and a soft end.

`Trim Paths` says how much of a line you see. From 0 to 100, the ring is drawn as if with a pen.

### 6. The rest rises

1. Close `Ring` with its small arrow and press `Home`.
2. Click the lowest bar, `Shape Layer 1`. Hold `Shift` and click the name, at the top. Four layers are selected now, all but the ring. Begin at the bottom: the next step takes the layers in the order in which you selected them.
3. Press `Ctrl+5`. This opens the Effects & Presets panel. Type `rise in` into its search field, and double-click **Rise In** below `Entrances and Exits`.

All four rise and appear, without a single keyframe. In the Effect Controls panel at the left there are now two sliders. The first is the time it takes, in seconds. The second is the way the layer travels, in pixels.

### 7. One after the other

The four layers are still selected.

1. Choose `Animation > Keyframe Assistant > Sequence Layers...`.
2. Turn on **Overlap**. Set `Duration:` to `525` and click **OK**.

Each layer is 6 seconds long, and now lies over the one before for 5 seconds and 25 frames. So each one begins 5 frames later. For a longer wait, take a smaller number.

### 8. The ring breathes

1. Click `Ring` and press `S`. The line `Scale` appears.
2. Hold `Alt` and click the stopwatch in front of `Scale`. Or click the word `Scale` and press `Alt+Shift+=`. At the right, a field opens for text.
3. Type this into it, or copy it from here. Then click an empty place in the Timeline.

   ```js
   value * (1 + 0.05 * Math.sin(time * 3))
   ```

Such a line is called an expression. It calculates the value anew for every frame. `value` is the size that the ring has anyway. `0.05` is how much it grows, `3` is how fast. Try other numbers. More of this: [Expressions](expression-reference.md).

## Take it with you

Press `Space` to watch it, and `Ctrl+S` to save it. Then press `Ctrl+M`.

- **To show it to somebody:** choose the place at `Output To:` and click **Render**. You get an `.mp4` file.
- **To lay it over a movie:** click the small arrow after `Output Module:` and choose **High Quality with Alpha**. Click the blue name beside it, set `Color:` to **Straight (Unmatted)** and click **OK**. Then click **Render**. You get a `.mov` file without the background color: only the logo is in it. See [Transparent background](formats.md#transparent-background).

You need the logo in another project? Then you need no movie at all. Choose `File > Save As > Save As...` and save it as **After Effects Project (.aep)**. Open the other project and add this file to it: see [Add a project to the open one](after-effects.md#add-a-project-to-the-open-one). Only `.aep` files can be added in this way, no `.bae`. In After Effects you can import the file, too.

## Your own logo

- **From Illustrator, or as a PDF:** import it with `Ctrl+I`, drag it into the composition, and [turn it into shapes](illustrator.md#turn-it-into-shapes). For `Trim Paths`, the shape needs a stroke.
- **From Inkscape:** save it as SVG and import that: see [SVG files](illustrator.md#svg-files).
- **As a picture:** a PNG with a transparent background works for everything except step 5. If the parts of the logo are to move one after the other, save each part as a picture of its own.

## What to try next

- Another way to come in: `Pop In`, `Swing In` or `Bounce In` from the same folder. To take a preset off again, press `Ctrl+Z`.
- Let the name appear letter by letter: [Add a title](first-project.md#add-a-title). Or take a preset from the folder `Text Motion`.
- What each preset does: [Plug-ins that come with BetterEffects](plug-ins.md#what-comes-with-bettereffects).

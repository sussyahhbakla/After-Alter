# Your first project: a sunrise

In this tutorial you make a ten-second film: the sun rises behind the hills, night turns into day, and a title appears letter by letter. You draw everything yourself, so you need no files. At the end you have a movie that you can send to somebody.

If you already know After Effects, just skim the steps: panels, menus and shortcuts are where you expect them.

- If a step goes wrong, press `Ctrl+Z`.
- On many laptops you have to hold `Fn` to get `F2`, `F4`, `F9`, `Home` and `End`.
- Type numbers and colors exactly as shown here, and your film will look like the one described.

<!-- picture: the finished film at 7 seconds: blue sky, sun with glow, two green hills, the title GOOD MORNING -->

## Make the picture

### 1. A composition

1. Start BetterEffects and click **New project** on the Home screen.
2. Press `Ctrl+N` (`Composition > New Composition...`).
3. Type `Sunrise` as the name. Leave the rest as it is: 1920 × 1080 pixels, 30 frames per second, 10 seconds. Click **OK**.

A composition is like a canvas that also has a length in time. Pictures, text and effects are stacked on it as layers. You see the layers in the Timeline, at the bottom of the window.

### 2. The sky

1. Press `Ctrl+Y` (`Layer > New > Solid...`). Type `Sky` as the name and click **OK**. The color does not matter.
2. Choose `Effect > Generate > Gradient Ramp`. The picture now goes from black to white.
3. At the left you see the settings of the effect, in the Effect Controls panel. Click the color beside **Start Color**. Type `4C86B8` into the field with the `#` and click **OK**.
4. Do the same with **End Color**. Type `FFC78A`.

### 3. The sun

1. Press `F2`. Now no layer is selected. This matters: with a selected layer you would draw a mask, not a new shape.
2. In the toolbar at the top, hold the mouse button on the rectangle until a list opens. Choose **Ellipse Tool**.
3. The toolbar now shows **Fill:** and **Stroke:**. Click the color beside **Fill:**, type `FFE08A` and click **OK**.
4. Click the word **Stroke:**. Choose the first of the four small buttons, which means none, and click **OK**. This leaves the sun without an outline.
5. Hold `Shift` and draw a circle in the middle of the picture, about a quarter as high as the picture. `Shift` keeps it round.
6. In the Timeline there is a new layer, `Shape Layer 1`. Click it, press `Enter`, type `Sun`, and press `Enter` again. Now it has a name.

### 4. Two hills

1. Press `F2`. Click the color beside **Fill:**, type `5B7F7A` and click **OK**.
2. If you see no gray around the picture, choose a smaller percentage in the menu at its lower left.
3. Draw a very wide ellipse. Start in the gray area to the left of the picture, about three quarters down. Drag to the right beyond the picture, and down far into the Timeline. Release the mouse button there. You see only the upper edge of the ellipse: a hill.
4. Click the new layer, press `Enter` and call it `Hill Far`.
5. Do the same once more: `F2`, the color `2E4F4A`, and an ellipse that starts a little lower. Call it `Hill Near`.

The layer that is higher in the Timeline is in front in the picture.

## Let the sun rise

### 5. Where it starts

1. Press `V`. This is the Selection tool, the arrow.
2. Click `Sun` in the Timeline and press `P`. The row **Position** appears below it, with two blue numbers. The first says how far the sun is from the left edge, the second how far from the top.
3. Click the second number, type `950` and press `Enter`. The sun goes behind the hills. If you can still see it, type a larger number.
4. Click the stopwatch in front of **Position**.

At the right, a small diamond appears at the beginning of the layer. This is a **keyframe**. It remembers where the sun is at this moment.

### 6. Where it ends

1. Click the blue time at the top left of the Timeline. Type `600` and press `Enter`. You are at 6 seconds now.
2. Change the `950` to `400`. The second keyframe appears by itself.

Drag the blue marker above the layers to the left and to the right. The sun goes down and up. BetterEffects calculates everything between the two keyframes.

### 7. A soft start and a soft end

1. Click the word **Position**. This selects both keyframes.
2. Press `F9`. The diamonds turn into hourglasses.

This is called Easy Ease. Without it, the sun would start at full speed and stop abruptly.

### 8. Glow

1. `Sun` is still selected. Choose `Effect > Stylize > Glow`.
2. Change three settings at the left: **Glow Radius** to `250`, **Glow Intensity** to `1.5`, and **Composite Original** to **On Top**.

## From night to day

### 9. A blue layer over everything

1. Press `Home` to go back to the beginning, then `F2`. With nothing selected, new layers go to the top.
2. Press `Ctrl+Y`. Type `Night` as the name. Click the color, type `21306B`, and click **OK** in both windows. The whole picture is blue.
3. Press `F4`. The Timeline now shows the column **Mode**. In the row of `Night`, change **Normal** to **Multiply**.

Now the hills are in the dark.

### 10. It gets light

1. Click `Night` and press `T`. The row **Opacity** appears. Click its stopwatch.
2. Click the blue time, type `600` and press `Enter`. Change the `100` to `0`.
3. Click the word **Opacity** and press `F9`.

Drag the blue marker again: the sun rises, and the day begins.

## Give it depth

### 11. The near hill moves faster

Look out of a train window: the trees beside the track rush past, while the mountains far away hardly move. You can use this here.

1. Press `F2`, then `Home`. Click `Hill Near`, hold `Shift` and click `Hill Far`.
2. Press `Alt+Shift+P`. Both hills get a keyframe for their position.
3. Press `F2`, then `End`. You are at the last frame.
4. Change the first number at **Position**: to `860` for `Hill Near`, to `930` for `Hill Far`.

## Add a title

### 12. Write it

1. Press `F2`, then `Ctrl+T`. Click into the upper part of the picture and type `GOOD MORNING`.
2. Press `Ctrl+Enter` or `Numpad Enter`, or click the arrow at the left of the toolbar. This finishes the text.
3. At the right is the Properties panel. Under **Text**, choose a font you like. Set the size to `96` px, and the space between the letters, the lower number at the right, to `200`.
4. Under **Paragraph**, click the second button: centered. Then set **Position** at the top of the panel to `960` and `220`.

### 13. Letter by letter

1. In the Timeline, click the small arrow in front of the title. In the row **Text**, click **Animate:** and choose **Opacity**.
2. With the small arrows, open **Text**, then **Animator 1**, then **Range Selector 1**. If the Timeline is too low for all this, drag its upper edge up.
3. Set the **Opacity** below **Range Selector 1** to `0`. The title is gone.
4. Go to 4 seconds: click the blue time, type `400` and press `Enter`. Click the stopwatch in front of **Start**.
5. Go to `615` in the same way. Change **Start** to `100`.

This is how it works: an **Opacity** of 0 hides letters. The range selector says which ones: all from its start to its end. When the start moves from 0 to 100, the letters appear one after the other.

## Finish it

### 14. Save it and watch it

1. Press `Ctrl+S`, choose a folder and give the project a name. From now on, press `Ctrl+S` often while you work.
2. Press `Space` to play, and `Space` again to stop.

The first time is slower, because the frames are drawn while it plays. Where the line above the layers is green, it plays at the right speed. More about this: see [The green line](preview.md#the-green-line).

### 15. Make a movie

1. Press `Ctrl+M`. The Render Queue panel opens with your composition in it.
2. Click the blue file name after **Output To:** and choose where the movie should go.
3. Click **Render**.
4. When it is done, click **Show in Folder**.

You get an `.mp4` file that plays almost everywhere. For other kinds of files, see [Export a movie](formats.md#export-a-movie).

## What to try next

- Change the color of `Night`, or let the sun rise later: drag its keyframes to the right.
- Use a ready-made animation: [Animation presets](animation-presets.md).
- Make a logo that draws itself: [A logo that comes alive](tutorial-logo.md).
- Open a project from After Effects and change it: [Change somebody's After Effects project](tutorial-opener.md).
- Cut a clip, slow it down, fade out the music: [Everyday work](everyday.md).
- See which shortcuts save the most time: [Keyboard shortcuts](shortcuts.md#learn-these-first).

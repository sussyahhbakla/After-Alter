# Everyday work

How to cut a clip, slow it down, hide a part of it, follow something in the picture, and fade out the music.

All of this works as in After Effects, and the commands are in the same places. If you know After Effects, use this page only to look something up.

On this page: [Cut a clip](#cut-a-clip), [Slower, faster, backward](#slower-faster-backward), [The switches in the Timeline](#the-switches-in-the-timeline), [Motion blur](#motion-blur), [Blending modes and track mattes](#blending-modes-and-track-mattes), [Compositions inside compositions](#compositions-inside-compositions), [Masks](#masks), [Cut out a person](#cut-out-a-person), [Puppet pins](#puppet-pins), [Follow something in the picture](#follow-something-in-the-picture), [Steady a shaky shot](#steady-a-shaky-shot), [Soft motion with curves](#soft-motion-with-curves), [3D layers](#3d-layers), [Music and sound](#music-and-sound), [Colors of the project](#colors-of-the-project)

## Cut a clip

Select the layer in the Timeline and go to the right time.

| What you want | How |
| --- | --- |
| Cut it in two | `Ctrl+Shift+D` (`Edit > Split Layer`). The second part becomes a layer of its own, directly above |
| Let it start here, end here | `Alt+[`, `Alt+]` |
| Move it so that it starts here, ends here | `[`, `]` |
| Cut out the work area | `Edit > Lift Work Area`. To close the gap as well: `Edit > Extract Work Area` |
| Cut a finished film into its shots | `Layer > Scene Edit Detection...`, then check **Split Layer at Scene Edit** |

Nothing is lost: drag the end of a layer outward, and the rest of the clip is back.

To set the work area, press `B` at its start and `N` at its end. The two commands for the work area change the selected layers. If no layer is selected, they change all layers that are not locked.

## Slower, faster, backward

Select the layer and open `Layer > Time`.

| What you want | Command |
| --- | --- |
| Slower or faster | `Time Stretch...`. At **Stretch Factor:**, `200` is half the speed and `50` is twice the speed. Or type the length you want at **New Duration:** |
| A still picture | `Freeze Frame`. The layer shows the current frame from its start to its end. To freeze only the rest of a clip, split it first |
| Hold the last frame | `Freeze On Last Frame` |
| Play it backward | `Time-Reverse Layer` (`Ctrl+Alt+R`) |
| Change the speed within the clip | `Enable Time Remapping` |

With `Time Stretch...`, the sound changes, too: slower also means lower.

**Time remapping.** The row **Time Remap** appears, with a keyframe at the start of the clip and one at its end. Go to the moment at which the speed should change, and click the diamond at the left of the row. This sets another keyframe. Then drag the keyframes. If you move two of them closer together, the clip plays faster between them. If you move them apart, it plays slower. If the clip gets longer this way, drag the end of the layer outward, too.

**Slow motion that jerks.** Click the Frame Blending switch of the layer: see [The switches in the Timeline](#the-switches-in-the-timeline). The first click chooses **Frame Mix**, which mixes neighboring frames. The second click chooses **Pixel Motion**, which calculates new frames in between. This looks better and takes longer.

## The switches in the Timeline

In front of the name of a layer:

| Symbol | What it does |
| --- | --- |
| Eye | Shows and hides the layer |
| Loudspeaker | Turns its sound on and off |
| Dot | Solo: you see only the layers that have this dot |
| Lock | Protects the layer from changes |

Behind the name, from left to right. If you do not see them, press `F4`:

| Symbol | Switch | What it does |
| --- | --- | --- |
| Face behind a wall | Shy | Hides the layer in the list, but not in the picture. This works while **Hide Shy Layers** at the top of the Timeline is on |
| Sun | Collapse Transformations | Keeps drawings and compositions sharp when you make them larger |
| Slash | Quality and Sampling | Changes between the best quality and a fast draft |
| fx | Effects | Turns all effects of the layer off and on |
| Film | Frame Blending | Makes slow motion smooth |
| Three circles | Motion Blur | See [Motion blur](#motion-blur) |
| Half circle | Adjustment Layer | You no longer see the layer itself. Its effects change all layers below it |
| Cube | 3D Layer | See [3D layers](#3d-layers) |

To change a switch for several layers, press the mouse button on it and drag down the column.

## Motion blur

In films and photos, fast things are a little smeared. An animation without this looks hard and jerky.

1. Turn on the Motion Blur switch, the three circles, for every layer that moves.
2. To make the blur stronger or weaker, press `Ctrl+K` and go to the tab **Advanced**. **Shutter Angle:** is `180` at first. `360` smears twice as far.

Motion blur takes time. To work faster, turn off the button **Enable Motion Blur** at the top of the Timeline. The finished movie has the blur anyway.

## Blending modes and track mattes

Press `F4` until you see the columns **Mode** and **Track Matte**.

**Mode** says how a layer mixes with everything below it:

- **Multiply** makes the picture darker, and white disappears. Use it for paper, ink and shadows.
- **Screen** makes the picture brighter, and black disappears. Use it for fire, sparks and light.
- **Overlay** and **Soft Light** make contrast and colors stronger.

**Track Matte** shows a layer only where another layer is. This is how you get a movie inside letters:

1. Put a text layer and the movie into the same composition.
2. In the row of the movie, open the menu in the column **Track Matte** and choose the text layer.

The text disappears, and you see the movie inside its letters.

Two small buttons follow behind the menu. The first one says what counts: **α** is how opaque the text layer is, **L** is how bright it is. The second one turns the matte around, so that the letters become holes.

## Compositions inside compositions

Select some layers and press `Ctrl+Shift+C` (`Layer > Pre-compose...`). They move into a composition of their own, and one layer takes their place. You can move, scale and fade it as a whole. Double-click it to change what is inside.

If you select a single movie, solid or composition, you can choose what happens with its keyframes and effects. **Move all attributes into the new composition** takes them along. **Leave all attributes in '…'** keeps them on the layer outside.

`Layer > Un-precompose` brings the layers back. After Effects does not have this command. If the picture could change, a window tells you first.

## Masks

A mask shows only a part of a layer.

1. Select the layer.
2. Choose the Rectangle, Ellipse or Pen Tool and draw in the picture.
3. Press `F` and raise **Mask Feather**. This makes the edge soft.

If no layer is selected, you draw a new shape layer instead. If the layer is a shape layer, first click **Tool Creates Mask** in the toolbar.

- **Animate the mask.** Press `M` and click the stopwatch in front of **Mask Path**. Go to another time and move the points with the Selection Tool (`V`).
- **Show the outside instead.** Check **Inverted** in the row of the mask.
- **Use several masks.** The menu in the row of a mask says how it works together with the others, for example **Add** or **Subtract**.
- **See all its settings.** Press `M` twice.

To make a mask follow something, see [Follow something in the picture](#follow-something-in-the-picture).

## Cut out a person

1. Double-click the layer in the Timeline. It opens in the Layer panel.
2. Go to the first frame in which you see the person. Press `Alt+W` for the Object Matte Tool. Older versions of After Effects call it Roto Brush.
3. Draw a line over the person, from the head down to the feet. BetterEffects finds the edge and shows it in pink.
4. Correct the edge. Draw over what is missing. Hold `Alt` and draw over what is too much.
5. Press `Space`. BetterEffects follows the person through the clip. If the edge goes wrong, press `Space` to stop. Correct it as in step 4, and press `Space` again.
6. Click **Freeze** at the bottom of the panel. This stores the result, so that it does not have to be calculated again. If you want to change the edge later, click **Unfreeze** first.

In the composition, you now see only the person.

- To change the size of the brush, hold `Ctrl` and drag.
- For hair and other soft edges, press `Alt+W` until you have the Refine Edge Tool. Draw along the edge.
- In front of a green or blue screen, the effect Keylight (1.2) is faster: see [Keying](effect-reference.md#keying).

## Puppet pins

Puppet pins bend a picture as if it were made of rubber, for example the arm of a drawn figure.

1. Select the layer and press `Ctrl+P` for the Puppet Position Pin Tool.
2. Click the places that you want to move, and those that should stay where they are.
3. Go to another time and drag a pin.

You do not need the stopwatch: each pin has a keyframe from the start. If you hold `Ctrl` while you drag, BetterEffects records the motion of the mouse.

Press `Ctrl+P` again for the other tools. The Puppet Starch Pin Tool makes a part stiff. The Puppet Overlap Pin Tool says which part is in front.

## Follow something in the picture

A text that sticks to a car, for example:

1. Put the text layer directly above the movie.
2. Select the movie, go to the frame in which it starts, and choose `Animation > Track Motion`. The movie opens in the Layer panel, with a small box in the middle. The Tracker panel opens, too.
3. Drag the box to a spot that stands out clearly, for example a headlight. Press the mouse button inside the box, not on its edge.
4. In the Tracker panel at **Analyze:**, click the triangle that points to the right. BetterEffects follows the spot through the movie. To stop, click the same button again.
5. Click **Apply**, then **OK**. The text now moves with the car.

<!-- picture: the Layer panel with a track point on the headlight of a car, and the Tracker panel at the right -->

- **Another layer.** The motion goes to the layer at **Motion Target:**. To choose a different one, click **Edit Target...**.
- **Turning and growing.** Check **Rotation** or **Scale** before step 4. A second box appears. Put it on another spot of the same thing.
- **A mask that follows.** Select the mask, choose `Animation > Track Mask`, and click the same triangle.
- **A moving camera.** To make a text stand still in the scene, choose `Animation > Track Camera`. BetterEffects analyzes the movie by itself. After that, you see small colored crosses in the picture. Click the place where the text should stand. A red target appears. Right-click it and choose **Create Text and Camera**.

## Steady a shaky shot

Select the movie and choose `Animation > Warp Stabilizer VFX`. BetterEffects analyzes it in the background, and you can go on working. After that, the shot is steady.

If you are not happy with it, change this in the Effect Controls panel:

- **Smoothness**: a higher number makes the shot calmer.
- **Result**: with **No Motion** it looks as if the camera stood on a tripod.
- **Method**: if parts of the picture wobble, choose **Position, Scale, Rotation**.

If single frames are still blurred, add the effect [Camera-Shake Deblur](camera-shake-deblur.md). Put it below Warp Stabilizer.

## Soft motion with curves

`F9` makes a motion start and stop softly. With curves you decide how softly:

1. Select the keyframes and press `F9`.
2. Press `Shift+F3`. The Graph Editor opens in the Timeline.
3. Click a keyframe. Drag its yellow handle to the side. The longer the handle, the softer the motion is at this keyframe.
4. Press `Shift+F3` again to go back.

For positions, the curve shows how fast the layer moves. For most other properties, it shows the value itself. To choose, click the button **Choose graph type and options** below the curve, then **Edit Speed Graph** or **Edit Value Graph**.

## 3D layers

Click the cube in the row of a layer. Its **Position** now has a third number: the larger it is, the farther away the layer is. You can also turn the layer in all directions: press `R`.

- **Camera.** Choose `Layer > New > Camera...`. Then click into the Composition panel and press `1` to move around the scene, `2` to move sideways or `3` to move closer. Drag in the picture.
- **Light and shadow.** Choose `Layer > New > Light...` and check **Casts Shadows**. Then select the layers that should throw a shadow and press `Alt+Shift+C`.
- **3D models.** Import a `.glb`, `.gltf`, `.obj` or `.fbx` file and drag it into the composition.
- **Simple shapes.** `Layer > New > Cube` makes a cube. The other shapes are below it in the menu.
- **Thick letters.** Click the cube of a text layer. Press `Ctrl+K`, go to the tab **3D Renderer** and choose **Advanced 3D**. In the Timeline, open the text layer, then **Geometry Options**, and raise **Extrusion Depth**.

As in After Effects, **Advanced 3D** has no motion blur and no depth of field, and 3D models and 3D text ignore effects, masks and mattes. The tab **3D Renderer** lists everything that does not work with it.

## Music and sound

1. Import the file (`Ctrl+I`) and drag it into the Timeline.
2. Press `L` twice to see its waveform. It shows you where the beats are.
3. To change how loud it is, press `L` and change **Audio Levels**. `0` is as loud as in the file. Lower numbers are quieter.

To fade out:

1. Go to the time at which the music should begin to fade. Press `L` and click the stopwatch in front of **Audio Levels**.
2. Go to the end. Click the number, type `-48` and press `Enter`.

To make something move with the beat, see [Several layers](expression-reference.md#several-layers).

## Colors of the project

Click the button **16 bpc** at the bottom of the Project panel and go to the tab **Color**.

| **Bit Depth:** | When to choose it |
| --- | --- |
| 8 bits per channel | For projects that were made with it. It needs the least graphics memory |
| 16 bits per channel | For almost everything. New projects have it. Soft gradients show no stripes |
| 32 bits per channel (float) | For very bright lights, strong glow and OpenEXR files. It needs the most graphics memory |

Some effects work in 8 bits only. A yellow triangle tells you: see [Icons and messages](effect-reference.md#icons-and-messages).

**Working Color Space:** is **None** at first, as in After Effects. Change it only if somebody you work with asks for a certain color space. For OCIO, set **Color Engine:** to **OCIO color managed** and choose the right one at **OCIO Configuration:**. To use a file of your own, choose **Custom** there.

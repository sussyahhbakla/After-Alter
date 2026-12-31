# Repair frames that a jolt has blurred

A knock against the tripod, a step, a gust of wind: a few frames of a shot are blurred, all the others are sharp. The effect Camera-Shake Deblur repairs the blurred ones. It takes their detail from the sharp frames before and after them.

## Use it

1. Select the layer with the shot in the Timeline panel.
2. Choose `Effect > Blur & Sharpen > Camera-Shake Deblur`.
3. Go to a blurred frame. It is sharp now. The frames that were sharp stay exactly as they were.

If you also steady the shot, put Camera-Shake Deblur below Warp Stabilizer in the Effect Controls panel. In a steady shot, a blurred frame is what you notice first.

## Settings

| Setting | What it does |
| --- | --- |
| **Blur Duration** | How many frames it looks at, with the blurred one in the middle. **5 Frames** repairs one or two blurred frames in a row, **7 Frames** up to three, **9 Frames** up to four. More frames take more time and more graphics memory |
| **Deblur Method** | **Standard** is right for most shots. **High Quality (slower)** places the detail more exactly when the blur is short |
| **Strength** | How much of the detail comes in. 100% is all of it, 0% is nothing. Above 100% the finest detail gets a little stronger than it was filmed |
| **Shake Sensitivity** | How easily a frame counts as blurred. Raise it when a blurred frame stays as it is. Lower it when the effect changes frames that you like as they are. 0% switches the effect off |

All four can have keyframes and expressions.

## What stays blurred

- A shot that is out of focus or blurred from beginning to end: there is no sharp frame to take the detail from.
- The blur of a fast pan: the frames beside it are just as blurred.
- More blurred frames in a row than **Blur Duration** allows.
- Often what moves quickly on its own, for example somebody who runs by: in the sharp frames it is somewhere else.
- Sometimes a narrow strip at the edge of the picture, because no other frame shows it.

A movie with fewer frames per second than its composition shows some frames twice. The effect notices this and looks further, but only as far as **Blur Duration** allows. Choose more frames there, or give the composition the frame rate of the movie.

## Is it like After Effects?

The settings are the same. A project from After Effects opens with its values and keyframes, and After Effects finds them again when you give the project back. Which frames are repaired, and how the finest detail looks, was not compared with After Effects. Look at the shot once more when you go on with such a project.

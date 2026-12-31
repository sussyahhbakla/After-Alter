# Camera-Shake Deblur

A knock against the tripod, a step, a gust of wind: a few frames of a shot are smeared, all the others are sharp. `Effect > Blur & Sharpen > Camera-Shake Deblur` repairs the smeared ones. It takes their detail from the sharp frames before and after them.

## Use it

1. Select the layer with the shot.
2. Choose the effect.
3. Go to a smeared frame: it is sharp now. All frames that were sharp are as they were.

If you also steady the shot with Warp Stabilizer, put Camera-Shake Deblur below it in the Effect Controls panel. In a shot that stands still, a smeared frame is what you notice first.

## The settings

| Setting | What it does |
| --- | --- |
| Blur Duration | How many frames it looks at, the smeared one in the middle. `5 Frames` repairs jolts of one or two frames in a row, `7 Frames` up to three, `9 Frames` up to four. More frames take more time and more graphics memory |
| Deblur Method | `Standard` is right for most shots. `High Quality (slower)` places the detail more exactly when the smear is short |
| Strength | How much of the detail is brought in. `100%` is all of it, `0%` nothing. Above `100%` the finest detail is made a little stronger than it was filmed |
| Shake Sensitivity | How easily a frame is taken for a smeared one. Raise it when a smeared frame stays as it is. Lower it when it changes frames that you like as they are. `0%` switches the effect off |

All four can have keyframes and expressions.

## What stays smeared

- A shot that is out of focus or blurred from beginning to end: there is no sharp frame to take the detail from.
- The blur of a fast pan: the frames beside it are as blurred.
- Jolts that last longer than Blur Duration allows.
- What moves on its own, for example somebody who walks by. It is in another place in the sharp frames.
- Sometimes a narrow strip at the edge of the picture, because no other frame shows it.

A movie with fewer frames per second than its composition shows some frames twice. The effect sees that and looks further, but only as far as Blur Duration allows: choose a longer one, or give the composition the frame rate of the movie.

## Like After Effects?

The settings are those of After Effects. A project that uses the effect opens with its values and keyframes, and After Effects finds them again. Which frames are repaired, and how the finest detail looks, was not compared with After Effects: look at the shot again when you go on with a project from there.

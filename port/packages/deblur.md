# Package `deblur`: the effect Camera-Shake Deblur

The program lacks four of After Effects' 303 effects. This one can be made: `ADBE CameraShakeDeblur` (Blur & Sharpen). There is no entry in the audit for it.

What is known: `docs/spec/ae/_parts/effects--fx-b.md` (AE-FX-313), `docs/reference/ae/effects/blur-and-sharpen.json` (the exact parameters with matchNames, defaults and ranges, measured in After Effects 26:
Blur Duration 5, 7 or 9 frames; Deblur Method Standard or High Quality; Strength 0 to 200 %, 100; Shake Sensitivity 0 to 100 %, 50), `crates/bae-interop-ae/src/aep/write/ae_params.rs` (its parameter table), Adobe's public help page.
No picture of After Effects' result exists here, so it cannot be compared: aim at what the effect is for.

What the owner must get: the effect in the Effects & Presets panel at its place; projects with it open and draw it, save it, and it can be keyed and used in expressions. On a clip in which single frames are smeared by a jolt of the camera, those frames get the detail of the sharp
frames around them, at the right place, without ghosts, without a jump in brightness, and without touching the frames that are sharp or evenly blurred.

Decisions:
- The way the documentation describes: find the frames that are less sharp than their neighbours (Shake Sensitivity sets how much less), bring the sharp neighbours inside Blur Duration onto the smeared frame with optical flow, take their detail where the flow can be trusted (a check forth and back), scaled by
  Strength; above 100 % the detail is exaggerated a little. High Quality uses a finer flow.
- Use what is there: the optical flow of Timewarp, Pixel Motion Blur or the tracker, and the way other effects read other frames of their layer. On the graphics card, in 8, 16 and 32 bpc, at every preview resolution, at the start and end of a layer (fewer neighbours), with transparency.
- It must be cheap where nothing has to be done (a sharp frame: only the measuring), and give the same picture whatever order the frames are drawn in.
- Tests: make a moving, textured scene in the test, smear some of its frames with a known movement, and show that the repaired frame is much nearer to the unsmeared one than the smeared one is (say how much), that sharp frames stay as they are to the last bit, and the edge cases above.
- Update the lists that say it is missing (`docs/effects/ae-accuracy.md`, `effect-controls.md`, the effect reference, any test that counts them), and add its help text in English and Chinese.

Files you own: a new file in `crates/bae-effects/src/effects/temporal` (or where its kin are), its registration, tests, the lists.

## Decisions of the coordinator for the repair (31 December, 21:45 UTC)

All findings of the reading check are right and are repaired as it proposes:
1. **First and last frame of a layer cut inside a fast pan** (`deblur.wgsl:369`): with one side only, compare with the nearest frame alone. The test draws *every* frame of its clips with all three durations, and gets clips that begin and end two frames from the stop.
2. **One or two frames of another shot, a blinking title** (`deblur.wgsl:1143`): over the whole frame, how much of the comparable area fits; below a limit nothing is mended at all. Go by the trusted area, not by the changed pixels. When in doubt, leave the frame alone: a jolt that
   is not mended is what the owner had before; foreign things in the picture are a fault.
3. **A smear that is longer than the setting** (`deblur.wgsl:368`): mend only when both distances together are at most the reach + 1, as the help page promises.
4. **Vector components written by a variable index** (`deblur.wgsl:361` and the others): arrays or `select()`. The same picture has to come out, to the last bit.
5. `docs/linux/audit/tests.md:315`: `--exact --skip …`. 6. `deblur.rs:250`: `effect_short(…, 0, 0)` before the early return.

And what the other check has seen so far, if its report confirms it: **footage of 24 pictures a second in a composition of 30 or 60** shows the same picture of the footage once smeared and once mended. The neighbours have to be other *pictures* of the footage, not other frames of the composition: a neighbour
that is the same picture as the frame itself, or as a neighbour already taken, counts as no neighbour, and the search goes one further (within a limit). If the source's own frame rate is known where the effect is drawn, step by that; if not, tell equal pictures apart by what the measuring gives.
Then every frame of the composition that shows one picture of the footage gets the same result. The same trap: a layer that is slowed down or frozen by time remapping (all neighbours are equal: nothing to do).

Speed is not part of this repair, unless it costs less than an hour. When everything is committed, end your work with a clean tree: the coordinator merges the branch at once, the last look goes on meanwhile.

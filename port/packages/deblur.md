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

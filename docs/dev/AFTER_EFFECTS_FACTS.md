# What we know about After Effects' behaviour

Facts established while researching, so nobody has to find them twice. "Measured" means values were compared with
output of After Effects. Add to this file when you learn something.

## Rendering

* Raster layers: masks, then effects, then transform, then layer styles, then compositing. Shape and text layers, and
  any vector layer with "continuously rasterize" on, are different: masks, then transform, then effects on a comp-sized
  canvas; point parameters of effects are then comp coordinates.
* A precomp layer with "collapse transformations" on hands its layers to the parent comp one by one: their own
  transforms are combined with the precomp layer's, blend modes act on the parent comp, 3D layers join the parent's 3D
  scene. If the collapsed layer has masks, effects or styles of its own, its content is first drawn together on a
  comp-sized canvas (still at the combined transform's resolution).
* Adjustment layers apply their effects to the composite of everything below, limited by their masks and opacity, and
  their transform moves the masks and the affected rectangle.
* 8 and 16 bpc projects clamp every result to 0..1; 32 bpc does not.
* Luminance is Rec. 601 (0.299, 0.587, 0.114) in keys, mattes and most effects.
* Track mattes use the matte layer after its masks, effects and transform. The matte layer's own visibility does not
  matter, and it is not drawn just for being a matte (its eye icon decides). Before version 23 the matte was always the
  layer directly above.
* Motion blur samples the shutter interval that starts `shutter phase` degrees from the frame time and lasts `shutter
  angle` degrees (360 = one frame). 2D layers use at least "samples per frame" up to the adaptive limit.
* Time remapping replaces layer time to source time; outside the keys the first or last value holds. Layer time is
  `(comp time - start time) / stretch`.
* Still footage and solids have no frame blending. Frame Mix blends the two neighbouring source frames; Pixel Motion
  uses optical flow.

## Transforms

* 2D: `T(position) * inverse(par of the parent space) * Rz(rotation) * S(scale) * par of the source * T(-anchor)`.
* 3D: `T(position) * auto-orientation * Rx(orientation) * Ry * Rz * Rx(x rotation) * Ry * Rz * S * T(-anchor)`.
* The space is left-handed: x right, y down, z away from the viewer.
* A 2D layer flattens everything above it in the parenting chain (a 3D child of a 2D parent included).
* Cameras and lights as parents pass on position and rotation only. For a two-node camera the look-at rotation towards
  its point of interest comes first, then orientation, then rotations.
* Without a camera layer the view is that of a 50 mm camera: zoom = comp width * 50 / 36, centred on the comp, looking
  straight ahead.
* Auto-orient along path turns the layer so its x axis follows the motion path.

## Keyframes (measured, see `src/model/interpolate.h`)

* A linear side of an eased segment has a handle one sixth of the way along the chord.
* Motion paths run at the pace of the ease over arc length; a linear 100 px segment over 5 s reads 26.6774826 at 4/3 s
  rather than 26.6667, and the port reproduces that.
* Hold on the incoming side only: plain numbers jump to the next value, while colours, paths, orientation and motion
  paths hold the start value.
* Orientation interpolates along the shortest arc between quaternions; colours along a straight line with speeds on a
  0..255 scale.

## Menus

Popup values are 1-based positions and separators count.

* Shape items and per-character blending: Normal 1, Darken 3, Multiply 4, Color Burn 5, Linear Burn 6, Darker Color 7,
  Lighten 9, Screen 10, Color Dodge 11, Linear Dodge 12, Lighter Color 13, Overlay 15, Soft Light 16, Hard Light 17,
  Linear Light 18, Vivid Light 19, Pin Light 20, Hard Mix 21, Difference 23, Exclusion 24, Hue 26, Saturation 27,
  Color 28, Luminosity 29.
* Layer styles (`mode2`): Normal 1, Dissolve 2, Darken 4, Multiply 5, Color Burn 6, Linear Burn 7, Darker Color 8,
  Lighten 10, Screen 11, Color Dodge 12, Linear Dodge 13, Lighter Color 14, Overlay 16, Soft Light 17, Hard Light 18,
  Vivid Light 19, Linear Light 20, Pin Light 21, Hard Mix 22, Difference 24, Exclusion 25, Hue 27, Saturation 28,
  Color 29, Luminosity 30, Subtract 32, Divide 33.
* Layer styles: glow technique Softer 1, Precise 2; inner glow source Edge 1, Center 2; bevel style Outer 1, Inner 2,
  Emboss 3, Pillow 4, Stroke 5; technique Smooth 1, Chisel Hard 2, Chisel Soft 3; direction Up 1, Down 2; gradient
  Linear 1, Radial 2, Angle 3, Reflected 4, Diamond 5; stroke position Outside 1, Inside 2, Center 3.

## Effects

* Blurriness of Gaussian Blur, Drop Shadow softness and similar controls look like a Gaussian whose sigma is 0.3 times
  the value.
* Angles are clockwise with 0 pointing up for directions (Drop Shadow, Directional Blur).
* The position of a parameter (what expressions use as an index) is not the number in its match name: Curves lists
  `-0002` before `-0001`.
* Every effect ends with the hidden "Compositing Options" group: masks that limit it and an effect opacity.

## Files

* `.aep` is big-endian RIFF ("RIFX") with form `Egg!`; `.ffx` is RIFX with form `FaFX`. `.aepx` is the same tree as
  XML with payloads as hex or readable elements.
* Property groups are `tdgp` lists of `tdmn` (match name) followed by the property (`tdbs`) or group.
* Layer parameters store a layer id in `tdpi` (0 none) and the stage in `tdps`; mask parameters a mask number in
  `tdli`.
* Text documents are a serialised PDF-like (COS) structure in `btdk`.
* Every effect used by a project is described in it (`parT`): names, ranges, defaults and menus of its parameters. That
  is how a missing plug-in can still show its settings.

## Plug-ins under Wine

* Wine 9 crashes at start when `TMPDIR` is set; the launcher removes it from the environment.

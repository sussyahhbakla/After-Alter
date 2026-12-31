# Effects

BetterEffects has nearly all effects that come with After Effects. They have the same names and settings, and they are in the same menus. This page tells you how to use them, what each of them does, and how close it comes to After Effects. A few [do nothing here](#effects-that-do-nothing-here).

More effects come from the Plug-in Market. Some are there from the start, for example Halftone and Light Leak: see [Plug-ins](plug-ins.md#what-comes-with-bettereffects).

On this page: [Which effect to use](#which-effect-to-use), [Put an effect on a layer](#put-an-effect-on-a-layer), [Find an effect by its name](#find-an-effect-by-its-name), [Change an effect](#change-an-effect), [Icons and messages](#icons-and-messages), [Effects that do nothing here](#effects-that-do-nothing-here), [How close to After Effects](#how-close-to-after-effects), [All effects](#all-effects).

## Which effect to use

| What you want | Use |
| --- | --- |
| Remove a green or blue screen | Keylight (1.2), then Key Cleaner and Advanced Spill Suppressor |
| Remove the black behind fire or smoke | Unmult |
| Correct colors, or use a LUT (`.cube` file) | Lumetri Color |
| Turn one color into another | Change to Color |
| Black and white | Black & White |
| Blur | Gaussian Blur |
| Blur like a camera lens | Camera Lens Blur |
| Hide a face or a number plate | Mosaic, on an adjustment layer with a mask |
| Steady a shaky shot | Warp Stabilizer |
| Repair single frames that a jolt has blurred | [Camera-Shake Deblur](camera-shake-deblur.md) |
| Make a text or a picture stand still in a moving shot | 3D Camera Tracker |
| Slow motion | Timewarp |
| Remove noise, add film grain | Remove Grain, Add Grain |
| Glow, shadow | Glow, Drop Shadow |
| A background | 4-Color Gradient, Fractal Noise |
| Sparks, smoke, particles | CC Particle World |
| Rain, snow | CC Rainfall, CC Snowfall |
| A line that draws itself | Stroke, on a mask |
| Make sound visible | Audio Spectrum, Audio Waveform |
| Repeat a layer, or fill its empty edges | Motion Tile, CC RepeTile |
| A knob for expressions | Slider Control |

For masks, track mattes, tracking and steadying step by step, see [Everyday work](everyday.md).

## Put an effect on a layer

1. Select one or more layers in the Timeline panel.
2. Choose the effect in the `Effect` menu.

The Effect Controls panel (`F3`) comes to the front and shows the settings.

Other ways:

- Press `Ctrl+Enter`, type a part of the name and press `Enter`: see [Find an effect by its name](#find-an-effect-by-its-name).
- Open the Effects & Presets panel (`Ctrl+5`) and type a part of the name. Double-click the effect, or drag it onto a layer.
- `Ctrl+Alt+Shift+E` puts the effect that you used last on the selected layers.
- To change many layers at once, put the effect on an adjustment layer (`Ctrl+Alt+Y`). It changes all layers below it.

You cannot put effects on lights and cameras. A layer that has only sound accepts only the effects of the [Audio](#audio) menu.

<!-- picture: the Effect Controls panel with two effects, one of them open -->

## Find an effect by its name

This is the fastest way to an effect. Two shortcuts open the same small window beside the pointer:

- `Ctrl+Enter` is **Quick Apply**. It finds effects, presets and the commands of the menus. If no layer is selected, the effect gets a new one.
- `Ctrl+Space` is **Quick Search**. It finds effects and presets for the selected layers, like the plug-in FX Console for After Effects.

1. Select one or more layers.
2. Press `Ctrl+Enter` and type a part of the name. Small typing errors do not matter.
3. Choose with the arrow keys and press `Enter`.

The effect goes onto all selected layers. One `Ctrl+Z` removes it again.

| Key | What it does |
| --- | --- |
| `Enter` | Adds the effect to all selected layers |
| `Ctrl+Enter` | Adds it on a new layer |
| `Ctrl+Alt+Enter` | Adds it on a new adjustment layer |
| `↑`, `↓`, `Page Up`, `Page Down` | Move in the list |
| `Tab` | Goes to the next group, for example from effects to presets |
| `1` to `9`, before you type anything | Adds the effect that you put on this key |
| `Esc` | Closes the window |

Start with `e:` to search only effects, with `p:` for presets, and with `m:` for menu commands.

Right-click a row in the list to make it a favorite, to put it on a number key (**Create Shortcut**), or to hide it for good (**Blacklist**).

The buttons in the window:

- The camera (**Keep Frame in Gallery**) keeps a picture of the current frame. **Frame Gallery** shows these pictures, for comparing. Both are also in the `Composition` menu.
- **Save Picture...** copies the current frame, or saves it as PNG or JPG.
- **Settings** has the shortcut of Quick Search, light or dark colors, the number keys, the favorites, other names for effects, and the hidden ones.

If `Ctrl+Space` does nothing, another program may use it. Press `Ctrl+Enter`, click **Settings** and choose another shortcut there. To turn off Quick Search, choose `Edit > Preferences > Previews...` and turn off **Built-in Quick Search**.

## Change an effect

| What you want | How |
| --- | --- |
| Turn it off for a moment | Click the **fx** box beside its name |
| Set it back | Click **Reset** beside its name |
| Change the order | Drag its name up or down. Effects work from top to bottom, so the order matters |
| Have it twice | Select it and press `Ctrl+D` |
| Copy it to another layer | Drag its name onto the layer. Or `Ctrl+C`, select the layer, `Ctrl+V` |
| Give it a name of your own | Select it, press `Enter` and type |
| Delete it | Select it and press `Delete` |
| Delete all effects of a layer | `Effect > Remove All` (`Ctrl+Shift+E`) |
| Animate a setting | Click the stopwatch beside it |
| Move a point of the effect | Drag its cross in the Composition panel. Or click the crosshair beside the value, then the place in the picture |
| Weaken the effect | In the Timeline panel, open the effect, then **Compositing Options**, and lower **Effect Opacity** |
| Limit it to a part of the picture | Put it on an adjustment layer and draw a mask on that layer |
| Open or close everything in it | `Ctrl`-click the arrow at its left |
| Find a setting in the Timeline panel | Double-click its name in Effect Controls |
| See only the effects in the Timeline panel | `E` |

Keep settings that you want to use again as an [animation preset](animation-presets.md).

`Effect > Manage Effects...` turns effects off for good, for example those you never use. This takes effect after a restart.

## Icons and messages

| What you see | What it means |
| --- | --- |
| A small cube beside the name | After Effects draws this effect on the graphics card. For BetterEffects it makes no difference |
| A yellow triangle beside the name | Something is not as you may expect. Point at it to read why, and see below |
| "Missing:" before the name | The effect is not on this computer. Its settings are kept: see [Missing effects](after-effects.md#missing-effects) |
| A gray name in the Effects & Presets panel | "Not available in BAE yet" |

The yellow triangle says one of these things:

- **"This effect works in 8 bits per channel"**: your project is set to more bits than After Effects uses for this effect. You do not need to do anything.
- **"This graphics driver cannot draw this effect: the layer is shown without it"**: the driver of your graphics card failed on this effect. A newer driver may help. On Linux: see [BetterEffects on Linux](linux.md#graphics-drivers).
- **"More than the … it draws at once: the others are left out"**: the settings ask for too many particles or pieces. Lower the number.
- **"GPU memory has no room for the pictures these settings ask for"**: the settings ask for too many frames at once, for example a long trail in Echo. Lower the number.

## Effects that do nothing here

| Effect | Use instead |
| --- | --- |
| Cineware | A movie or pictures that were rendered in Cinema 4D |
| Mocha AE | The tracker of BetterEffects: `Animation > Track Motion`, or `Animation > Track Mask` for a mask |
| mocha shape | A mask |

A project that uses them opens. The picture is drawn without them, their settings are kept, and After Effects finds them again.

## How close to After Effects

The settings are the same everywhere. The pictures were compared with those of After Effects 26.2.1, effect by effect. The tables below say what came out:

- **same**: you see no difference.
- **close**: small differences, mostly at edges. You hardly see them in a moving picture.
- **random**: grains, drops or pieces are in different places than in After Effects. Their number, size and speed are the same. In BetterEffects itself they do not change from one export to the next. Some effects are random only with certain settings, for example Card Wipe.
- **not compared**: the effect works, but nobody has compared it with After Effects yet.

The largest differences were found with Scribble, Vegas, Ellipse, Lumetri Color, Keylight (1.2), Shadow/Highlight and CC Jaws. If you go on with a project from After Effects that uses one of these, compare a frame first.

## All effects

The groups are the same as in the `Effect` menu: [3D Channel](#3d-channel), [Audio](#audio), [Blur & Sharpen](#blur--sharpen), [Boris FX Mocha](#boris-fx-mocha), [Channel](#channel), [Cinema 4D](#cinema-4d), [Color Correction](#color-correction), [Distort](#distort), [Expression Controls](#expression-controls), [Generate](#generate), [Immersive Video](#immersive-video), [Keying](#keying), [Matte](#matte), [Noise & Grain](#noise--grain), [Obsolete](#obsolete), [Perspective](#perspective), [Simulation](#simulation), [Stylize](#stylize), [Text](#text), [Time](#time), [Transition](#transition), [Utility](#utility).

### 3D Channel

These effects read the extra pictures inside OpenEXR files (`.exr`, `.sxr`), which 3D programs write: depth, object numbers, material numbers. Put the effect on the layer of the file itself. The channels do not come through a precomposition.

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| 3D Channel Extract | Shows one extra channel as a picture, for example the depth in gray | not compared |
| Cryptomatte | Cuts out single objects. Turn on **Selection Mode** and click an object in the Composition panel. `Shift` and click adds another one, `Alt` and click removes one | same |
| Depth Matte | Shows only what is farther away than a limit, or only what is nearer | not compared |
| Depth of Field | Keeps one distance sharp and blurs the rest | not compared |
| EXtractoR | Puts the channels you choose into red, green, blue and alpha | same |
| Fog 3D | Fog that gets thicker with the distance | not compared |
| ID Matte | Cuts out one object, or one material, by its number | not compared |
| IDentifier | Shows the object or material numbers in the file, so that you find the right one for ID Matte | not compared |

### Audio

These change the sound of a layer. None of them has been compared with After Effects yet.

| Effect | What it does |
| --- | --- |
| Backwards | Plays the sound backwards. **Swap Channels** also swaps left and right |
| Bass & Treble | Makes low and high tones louder or quieter |
| Compressor | Makes loud parts quieter, so that the whole is more even |
| Delay | Repeats the sound after a moment, like an echo |
| Distortion | Makes the sound rough, or as poor as from an old computer |
| Flange & Chorus | Adds copies that are a little late and a little out of tune: a swirl, or many voices out of one |
| Gate | Silences whatever is quieter than a limit, for example the noise between two sentences |
| High-Low Pass | Lets only high or only low tones through, for example for a voice on a telephone |
| Modulator | Makes pitch and loudness tremble |
| Parametric EQ | Raises or lowers three ranges of tones. A curve shows what it does |
| Reverb | Puts the sound into a room or a hall |
| Stereo Mixer | Loudness and place of the left and the right channel |
| Tone | Makes a sound of its own out of up to five tones, for example a beep |

### Blur & Sharpen

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Bilateral Blur | Blurs surfaces, but not the edges between them | not compared |
| Camera Lens Blur | Blurs like a real lens: small lights become disks or polygons. A blur map says where it is stronger | close |
| [Camera-Shake Deblur](camera-shake-deblur.md) | Repairs single frames that a jolt of the camera has blurred, with the help of the sharp frames beside them | not compared |
| CC Cross Blur | Blurs sideways and up and down, each by its own amount, and mixes the two | close |
| CC Radial Blur | Blurs around a point, or toward it | close |
| CC Radial Fast Blur | Blurs toward a point. Good for light that streams out of a logo | close |
| CC Vector Blur | Blurs along the lines of the picture or of another layer, so that it seems to flow | close |
| Channel Blur | Blurs red, green, blue and alpha each by its own amount | not compared |
| Compound Blur | Blurs more where another layer is brighter | same |
| Directional Blur | Blurs in one direction, as if something moves fast | same |
| Fast Box Blur | A soft blur. With **Iterations** 3 it looks like Gaussian Blur, with 1 it is boxy | close |
| Gaussian Blur | The usual soft blur | close |
| Radial Blur | Spins or zooms around a point | random |
| Sharpen | Makes edges stronger | same |
| Smart Blur | Blurs surfaces and leaves the edges. It can also draw only the edges | not compared |
| Unsharp Mask | Sharpens, with control over the width and over what counts as an edge | same |

### Boris FX Mocha

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Mocha AE | Opens the tracking program Mocha | [does nothing here](#effects-that-do-nothing-here) |

### Channel

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Arithmetic | Calculates with the values of red, green and blue | not compared |
| Blend | Mixes the layer with another one | not compared |
| Calculations | Mixes one channel of the layer with one channel of another layer | not compared |
| CC Composite | Puts the layer without its effects, or another layer, back over the result, with a blending mode | close |
| Channel Combiner | Copies one channel into another, or turns RGB into other color systems and back | not compared |
| Compound Arithmetic | Calculates the layer together with another one. An old effect, blending modes do the same | not compared |
| Invert | Turns the picture, or one channel, into its negative | same |
| Minimax | Lets the bright or the dark parts grow. On **Alpha** it makes the layer's shape wider or narrower | same |
| Remove Color Matting | Removes the colored fringe that some pictures with transparency have | not compared |
| Set Channels | Takes red, green, blue and alpha from other layers | not compared |
| Set Matte | Uses another layer as transparency, like a track matte | same |
| Shift Channels | Takes red, green, blue and alpha from other channels of the same layer | same |
| Solid Composite | Puts one color behind the layer | same |

### Cinema 4D

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Cineware | Shows scenes from Cinema 4D | [does nothing here](#effects-that-do-nothing-here) |

### Color Correction

OCIO is a color system used in film studios. If you do not know it, you do not need the five OCIO effects. Three of them work only in a project whose colors OCIO manages: `File > Project Settings...`, tab **Color**.

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Auto Color | Sets contrast and removes a color cast by itself | close |
| Auto Contrast | Sets the contrast by itself and leaves the colors | same |
| Auto Levels | Sets black and white by itself, for each color channel | same |
| Black & White | Makes a black and white picture. You decide how bright each color becomes | same |
| Brightness & Contrast | Brightness and contrast of the whole picture | same |
| Broadcast Colors | Brings colors into the range of old television (NTSC, PAL) | close |
| CC Color Neutralizer | Removes a color cast separately in shadows, midtones and highlights | close |
| CC Color Offset | Turns the values of red, green and blue around, for strange colors | close |
| CC Kernel | A filter with nine numbers of your own, for blurring, sharpening or relief | close |
| CC Toner | Colors the picture from dark to bright with two, three or five colors | close |
| Change Color | Changes hue, lightness and saturation of one color | close |
| Change to Color | Turns one color into another one | same |
| Channel Mixer | Mixes red, green and blue out of each other | same |
| Color Balance | More or less red, green and blue in shadows, midtones and highlights | same |
| Color Balance (HLS) | Hue, lightness and saturation of the whole layer | same |
| Color Link | Colors the layer with the average color of another layer | not compared |
| Color Stabilizer | Removes changes of brightness over time. Go to a frame that looks right and click **Set Frame** | not compared |
| Colorama | Replaces brightness or colors by a wheel of colors, which can turn | close |
| Curves | Brightness, contrast and color with a curve | same |
| Equalize | Spreads the brightness over the whole range | close |
| Exposure | Makes the picture brighter or darker, as with a camera | same |
| Gamma/Pedestal/Gain | Brightness curve of red, green and blue in numbers | close |
| Hue/Saturation | Hue, saturation and lightness, of all colors or of one range. **Colorize** gives everything one color | same |
| Leave Color | Makes everything gray but one color | close |
| Levels | Sets black, white and the middle under a histogram | same |
| Levels (Individual Controls) | The same, but each channel has properties of its own, for expressions | same |
| Lumetri Color | Everything for grading in one effect: white balance, light, curves, color wheels, one color alone, vignette. For a LUT, choose **Browse...** under **Input LUT** or **Look** and pick a `.cube` file. Adobe's own looks are not included | close |
| OCIO CDL Transform | Applies the color values of a CDL file (`.cc`, `.ccc`, `.cdl`) | not compared |
| OCIO Color Space Transform | Converts from one color space into another. Needs a project with OCIO | same |
| OCIO Display Transform | Converts for a display. Needs a project with OCIO | same |
| OCIO File Transform | Applies a LUT file (`.cube`, `.spi1d`, `.spi3d`) | not compared |
| OCIO Look Transform | Applies a look. Needs a project with OCIO | not compared |
| Photo Filter | A colored glass in front of the lens: warmer, cooler, or a color | close |
| PS Arbitrary Map | Applies a curve file from Photoshop. Click **Options...** to choose it | same |
| Selective Color | Changes cyan, magenta, yellow and black within one range of colors | same |
| Shadow/Highlight | Opens dark shadows and calms bright parts, for pictures against the light | close |
| Tint | Replaces black and white by two colors | same |
| Tritone | Replaces shadows, midtones and highlights by three colors | same |
| Vibrance | Makes pale colors stronger and spares the strong ones | close |
| Video Limiter | Keeps brightness and color within what television allows | not compared |

### Distort

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Bezier Warp | Bends the four edges of the layer | not compared |
| Bulge | Bulges the picture around a point, or dents it | same |
| CC Bend It | Bends the layer between two points | close |
| CC Bender | Bends the upper part of the layer, like a stem in the wind | close |
| CC Blobbylize | Turns the layer into soft, shiny blobs | close |
| CC Flo Motion | Pulls the picture together at two points | close |
| CC Griddler | Cuts the layer into tiles, and scales or turns each of them | close |
| CC Lens | Looks through a round lens | close |
| CC Page Turn | Turns the layer like the page of a book | close |
| CC Power Pin | Pins the four corners in perspective. **Unstretch** does the opposite and straightens a slanted surface | close |
| CC Ripple Pulse | Sends a ring of waves out from a point. It only shows with keyframes on **Pulse Level (Animate)** | close |
| CC Slant | Slants the layer to the side | close |
| CC Smear | Pulls the picture from one point to another | close |
| CC Split | Opens a gap between two points | close |
| CC Split 2 | The same, with an amount for each side | close |
| CC Tiler | Makes the layer smaller and repeats it like tiles | close |
| Corner Pin | Pins the four corners, for example onto a screen in the picture | close |
| Detail-preserving Upscale | Enlarges the layer and keeps edges sharper than its **Scale** property does | not compared |
| Displacement Map | Shifts the pixels by the brightness or the color of another layer | same |
| Liquify | Pushes, twirls or bulges the picture with a brush. Choose a tool in Effect Controls, then drag in the Layer panel | not compared |
| Magnify | A magnifying glass, round or square | same |
| Mesh Warp | Bends the picture with a net. Drag its points in the Composition panel | not compared |
| Mirror | Mirrors the picture along a line | same |
| Offset | Shifts the picture. What leaves on one side comes in on the other | same |
| Optics Compensation | Adds the bent lines of a lens, or removes them | same |
| Polar Coordinates | Turns straight lines into circles, and circles into straight lines | same |
| Reshape | Changes one mask into another together with the picture in it. Which point goes to which cannot be set by hand here | close |
| Ripple | Round waves, as from a stone in water. They move by themselves | same |
| Rolling Shutter Repair | Straightens what leans when a camera moves fast | not compared |
| Smear | Pulls the part inside a mask to another place | close |
| Spherize | Bulges the picture like a ball | same |
| Transform | Position, scale, rotation, skew and opacity as an effect, for example between two others | same |
| Turbulent Displace | Lets the picture waver irregularly, like a flag, water or hot air | random |
| Twirl | Twists the picture around a point | same |
| Warp | Bends the layer into a shape such as arc, flag or fish | not compared |
| Warp Stabilizer | Steadies a shaky shot. It analyzes the clip first; you can go on working meanwhile | not compared |
| Wave Warp | Lets waves run through the layer. They move by themselves | same |

### Expression Controls

These change nothing in the picture. They are knobs for [expressions](expression-reference.md#knobs-for-many-layers): the expression reads the value, and you change it in Effect Controls.

| Effect | What it holds |
| --- | --- |
| 3D Point Control | A point with X, Y and Z |
| Angle Control | An angle |
| Checkbox Control | On or off |
| Color Control | A color |
| Dropdown Menu Control | A menu. Here its entries can only be changed by a script |
| Layer Control | A layer |
| Point Control | A point with X and Y |
| Slider Control | A number |

### Generate

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| 4-Color Gradient | A gradient of four colors at four points | same |
| Advanced Lightning | Lightning of several kinds. It can strike a target, or run around the shape of the layer | not compared |
| Audio Spectrum | Shows how loud the low, middle and high tones of a sound layer are, as bars, lines or dots | not compared |
| Audio Waveform | Shows the wave of a sound layer | not compared |
| Beam | A beam of light between two points, for example a laser | not compared |
| CC Glue Gun | A shiny string of glue. Give **Brush Position** keyframes, then it follows | random |
| CC Light Burst 2.5 | Lets the light of the picture stream out from a point | close |
| CC Light Rays | Lets a point of the picture shine, in the colors that are there | close |
| CC Light Sweep | A stripe of light. Move its **Center** over a logo | close |
| CC Threads | Makes the picture look woven | random |
| Cell Pattern | Patterns such as cells, crystals and bubbles, for backgrounds and textures | random |
| Checkerboard | A checkerboard | same |
| Circle | A disk or a ring | same |
| Ellipse | An ellipse, drawn as a line | close |
| Eyedropper Fill | Fills the layer with a color that it has at a point | not compared |
| Fill | Fills the layer, or a mask, with one color | same |
| Fractal | Pictures of the Mandelbrot and Julia sets | not compared |
| Gradient Ramp | A gradient of two colors, straight or round | same |
| Grid | A grid of lines | close |
| Lens Flare | The reflections of a bright light in a lens | not compared |
| Paint Bucket | Fills an area of similar color | not compared |
| Radio Waves | Shapes that spread out from a point | close |
| Scribble | Fills a mask with a scribbled line | close |
| Stroke | Draws a line along a mask. Give **End** keyframes, and the line grows | close |
| Vegas | Runs lights along a mask, or along the edges in a picture | close |
| Write-on | Writes with a brush. Give **Brush Position** keyframes | close |

### Immersive Video

These are for 360-degree video. They leave no seam where the picture closes. None of them has been compared with After Effects yet.

| Effect | What it does |
| --- | --- |
| VR Blur | Blurs |
| VR Chromatic Aberrations | Moves red, green and blue apart, like a poor lens |
| VR Color Gradients | A gradient of up to eight colors |
| VR Converter | Converts between the formats of 360-degree pictures |
| VR De-Noise | Removes noise |
| VR Digital Glitch | Faults like those of a bad digital picture |
| VR Fractal Noise | Clouds and other patterns |
| VR Glow | Lets bright parts glow |
| VR Plane to Sphere | Puts a flat picture or a text into the 360-degree picture |
| VR Rotate Sphere | Turns the picture, for example to straighten the horizon |
| VR Sharpen | Sharpens |
| VR Sphere To Plane | Cuts a normal, flat picture out of it |

### Keying

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Advanced Spill Suppressor | Removes the green or blue light of the screen from hair and skin | same |
| CC Simple Wire Removal | Hides a straight wire between two points | close |
| Color Difference Key | Keys a colored background, also behind glass and smoke | same |
| Color Range | Keys a range of colors, for a screen that is not lit evenly | close |
| Difference Matte | Compares with a picture of the empty background and keeps only what is new | close |
| Extract | Makes one range of brightness transparent | same |
| Inner/Outer Key | Cuts out between a mask inside and a mask outside the edge, also with hair | close |
| Key Cleaner | Brings back fine edges after another key | not compared |
| Keylight (1.2) | The first choice for a green or blue screen. Pick the **Screen Colour** first | close |
| Linear Color Key | Keys one color, by RGB, hue or chroma | close |
| Unmult | Makes black, or white, transparent: for fire, smoke and light on black | not compared |

### Matte

These improve the edge of a layer that was cut out.

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Matte Choker | Closes holes and moves the edge inward or outward | close |
| Refine Hard Matte | Smooths a hard edge and keeps it steady over time | not compared |
| Refine Soft Matte | Finds soft edges such as hair and fur | not compared |
| Simple Choker | Moves the edge a little inward or outward | close |

### Noise & Grain

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Add Grain | Film grain, also that of known film stocks | random |
| Dust & Scratches | Removes small spots | same |
| Fractal Noise | Clouds, smoke, water, light: patterns that move with **Evolution** | random |
| Match Grain | Gives the layer the grain of another layer | not compared |
| Median | Evens out small details. It removes noise, and with more **Radius** the picture looks painted | same |
| Median (Legacy) | The older version of it, for old projects | not compared |
| Noise | Random dots | random |
| Noise Alpha | Random dots in the transparency | random |
| Noise HLS | Random dots in hue, lightness and saturation. They move with **Noise Phase** | random |
| Noise HLS Auto | The same, and it moves by itself | random |
| Remove Grain | Removes noise and grain | not compared |
| Turbulent Noise | Like Fractal Noise, but it cannot loop | not compared |

### Obsolete

These are here for old projects. For new work there is something better.

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Basic 3D | Turns the layer in space. Better: a 3D layer | not compared |
| Basic Text | Text as an effect. Better: a text layer | close |
| Color Key | Keys one color. Better: Keylight (1.2) | same |
| Gaussian Blur (Legacy) | Better: Gaussian Blur | close |
| Lightning | Better: Advanced Lightning | not compared |
| Luma Key | Keys by brightness. Better: Extract | same |
| mocha shape | Shows shapes from the tracking program Mocha | [does nothing here](#effects-that-do-nothing-here) |
| Path Text | Text along a path. Better: a text layer with a mask as its path. Here **Vertical Writing**, **Kerning**, **Mode** and **Jitter Settings** change nothing | close |
| Reduce Interlace Flicker | Softens thin lines that flicker on old television sets | not compared |
| Spill Suppressor | Removes one color. Better: Advanced Spill Suppressor | same |

### Perspective

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| 3D Camera Tracker | Finds out how the camera moved, so that your text or picture stands still in the shot. It analyzes the clip by itself: see [Follow something in the picture](everyday.md#follow-something-in-the-picture) | not compared |
| 3D Glasses | Makes a 3D picture out of a left and a right one, for example for red and blue glasses | close |
| Bevel Alpha | Gives the shape of the layer raised edges | close |
| Bevel Edges | Gives the rectangle of the layer raised edges | close |
| CC Cylinder | Wraps the layer around a cylinder | close |
| CC Environment | Surrounds the scene with a panorama. The composition's camera looks around in it | same |
| CC Sphere | Wraps the layer around a ball | close |
| CC Spotlight | Lights the layer like a lamp | close |
| Drop Shadow | A shadow behind the layer | same |
| Radial Shadow | A shadow that a point of light throws | close |

### Simulation

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Card Dance | Cuts the layer into cards that move by the brightness of another layer | close |
| Caustics | Looks at the layer through water. The waves come from another layer, for example one with Wave World | close |
| CC Ball Action | Turns the picture into little balls | random |
| CC Bubbles | Bubbles that rise, in the colors of the layer | random |
| CC Drizzle | Rings of raindrops on water | random |
| CC Hair | Lets hair grow on the layer | random |
| CC Mr. Mercury | Drops of liquid metal | random |
| CC Particle Systems II | Sparks, stars, bubbles and smoke, flat | random |
| CC Particle World | The same in space. It uses the composition's camera and can have a floor | random |
| CC Pixel Polly | Breaks the layer into pieces that fly apart | random |
| CC Rainfall | Rain | random |
| CC Scatterize | Scatters the layer into dust, or twists it | random |
| CC Snowfall | Snow | random |
| CC Star Burst | A flight through stars in the colors of the layer | random |
| Foam | Bubbles that push and stick to each other. It begins with a draft: set **View** to **Rendered** | random |
| Particle Playground | Particles from a cannon, a grid or a layer. Here they are dots or copies of a layer, never text | random |
| Shatter | Blows the layer up into pieces. It begins with lines only: set **View** to **Rendered** | random |
| Wave World | Waves on water, as a gray picture for other effects such as Caustics. It begins with lines only: set **View** to **Height Map** | close |

### Stylize

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Brush Strokes | Makes the picture look painted | not compared |
| Cartoon | Few colors and dark outlines, like a drawing | same |
| CC Block Load | Builds the picture up in blocks, like a page over a slow line | same |
| CC Burn Film | Burns holes into the picture, like film in a stopped projector | random |
| CC Glass | Makes the picture look like a relief of glass | close |
| CC HexTile | Repeats a piece of the picture in hexagons | close |
| CC Kaleida | A kaleidoscope | close |
| CC Mr. Smoothie | Colors that flow along the shapes of the picture | close |
| CC Plastic | Makes the picture look like shiny plastic | close |
| CC RepeTile | Makes the layer larger by repeating it at its edges | random |
| CC Threshold | Two values only, black and white | close |
| CC Threshold RGB | The same, separately for red, green and blue | close |
| CC Vignette | Darkens the corners | close |
| Color Emboss | A relief that keeps the colors | same |
| Emboss | A gray relief | same |
| Find Edges | Draws only the edges | same |
| Glow | Lets bright parts glow | close |
| Mosaic | Large square pixels | same |
| Motion Tile | Repeats the layer side by side | same |
| Posterize | Fewer steps of color | same |
| Roughen Edges | Makes edges rough, rusty or eaten away | random |
| Scatter | Scatters the pixels, like frosted glass | not compared |
| Strobe Light | Lets the layer flash | same |
| Texturize | Presses the pattern of another layer into this one | same |
| Threshold | Pure black and white | same |

### Text

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Numbers | A number, a date or a time. It can count, or show random numbers | not compared |
| Timecode | Shows the time or the frame number on the picture | not compared |

### Time

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| CC Force Motion Blur | Motion blur for what moves inside a precomposition | close |
| CC Wide Time | Mixes several frames before and after | close |
| Echo | Shows earlier frames too, like a trail | same |
| Pixel Motion Blur | Adds motion blur to a movie by following its pixels | not compared |
| Posterize Time | Shows the layer with fewer frames per second | same |
| Time Difference | Shows what differs between two layers, or two times | not compared |
| Time Displacement | Shows each part of the picture at another time, by the brightness of a map | same |
| Timewarp | Slow motion. It calculates the frames in between | not compared |

### Transition

Give **Transition Completion** (or **Completion**) keyframes from 0 to 100 percent. The layer then goes away, and what is below it appears.

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Block Dissolve | The layer goes away in random blocks | same |
| Card Wipe | Cards turn and show another layer on their back | random |
| CC Glass Wipe | Melts like glass into another layer | close |
| CC Grid Wipe | A grid of shapes opens | close |
| CC Image Wipe | The brightness of a layer decides what goes first | close |
| CC Jaws | The picture opens like teeth | close |
| CC Light Wipe | A shape of light opens | close |
| CC Line Sweep | Stripes go one after the other, like steps | same |
| CC Radial ScaleWipe | A hole opens and pushes the picture outward | close |
| CC Scale Wipe | Stretches the picture away from a line. Give **Stretch** keyframes | close |
| CC Twister | The layer twists like a ribbon and shows another layer on its back | close |
| CC WarpoMatic | Melts two layers into each other | close |
| Gradient Wipe | The brightness of another layer decides what goes first: the dark parts | close |
| Iris Wipe | A hole opens, shaped like a star or a polygon. Give **Outer Radius** keyframes | close |
| Linear Wipe | A straight edge moves over the layer | close |
| Radial Wipe | An edge turns around a point, like the hand of a clock | close |
| Venetian Blinds | Stripes close or open | close |

### Utility

| Effect | What it does | Like After Effects |
| --- | --- | --- |
| Apply Color LUT | Applies the LUT that an older project holds. You cannot choose a file here: use OCIO File Transform or Lumetri Color | same |
| CC Overbrights | Shows, or cuts off, values brighter than white | close |
| Cineon Converter | Converts scanned film from logarithmic to linear, and back | close |
| Color Profile Converter | Converts from one color profile into another. The profiles of film stocks and of some old cameras are missing here | close |
| Grow Bounds | Gives the effects below it more room around the layer | not compared |
| HDR Compander | Squeezes very bright values together for effects that cannot handle them. A second one after them reverses this | same |
| HDR Highlight Compression | Brings values brighter than white back into the picture | same |

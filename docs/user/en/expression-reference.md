# Expressions

An expression is a line of text in a property. It calculates the value for every frame, instead of keyframes or together with them. With `wiggle(3, 20)` in **Position**, a layer trembles without a single keyframe.

The language is the one of After Effects. Expressions from your old projects, from tutorials and from the web work here. There are a few exceptions: see [What is different from After Effects](#what-is-different-from-after-effects).

An expression belongs to one property and works all the time. A series of steps that runs once is a script: see [Scripts](scripting.md).

On this page: [Your first expression](#your-first-expression), [Ready to use](#ready-to-use), [Write an expression](#write-an-expression), [Follow another property](#follow-another-property), [Turn off, copy, turn into keyframes](#turn-off-copy-turn-into-keyframes), [If an expression does not work](#if-an-expression-does-not-work), [All words](#all-words), [What is different from After Effects](#what-is-different-from-after-effects).

## Your first expression

1. Select a layer and press `P`. The row **Position** appears.
2. Hold `Alt` and click the stopwatch in front of **Position**.
3. A text field opens at the right, where the layer bars are. It says `transform.position`, and all of it is selected. Type `wiggle(3, 20)` over it.
4. Click an empty place or press `Numpad Enter`.
5. Press `Space`. The layer trembles: 3 times a second, by about 20 pixels.

To remove the expression, hold `Alt` and click the stopwatch again.

## Ready to use

Copy an expression from these tables into the field and change the numbers until you like it.

- Names in quotation marks, such as `"Ball"`, are names of layers and effects. Write your own names there, exactly as the Timeline shows them.
- `time` is the time of the composition in seconds. If something should start with the layer, write `(time - inPoint)` in its place.

### Motion

| What happens | Property | Expression |
| --- | --- | --- |
| Trembles, 3 times a second by about 20 pixels | Position | `wiggle(3, 20)` |
| Trembles only left and right | Position | `[wiggle(3, 20)[0], value[1]]` |
| Trembles only from second 2 to second 4 | Position | `time > 2 && time < 4 ? wiggle(5, 30) : value` |
| Turns forever, 90 degrees a second | Rotation | `time * 90` |
| Swings like a pendulum, 20 degrees to each side | Rotation | `Math.sin(time * 3) * 20` |
| Moves in a circle, 200 pixels from the middle | Position | `value + [Math.cos(time * 2), Math.sin(time * 2)] * 200` |
| Grows and shrinks by 10 %, again and again | Scale | `value * (1 + Math.sin(time * 6) * 0.1)` |
| Pops up when the layer begins, goes a little too far and settles | Scale | `t = time - inPoint; value * (1 - Math.exp(-5 * t) * Math.cos(t * 12))` |
| Rolls like a wheel 100 pixels wide when it moves sideways | Rotation | `transform.position[0] / (Math.PI * 100) * 360` |
| Runs along the path of a mask, once in 4 seconds | Position | `l = thisComp.layer("Road"); l.toComp(l.mask("Mask 1").maskPath.pointOnPath(time / 4 % 1))` |
| Moves in steps, 4 a second, like stop motion | any with keyframes | `posterizeTime(4); value` |

### Keyframes that go on

The property needs at least two keyframes.

| What happens after the last keyframe | Expression |
| --- | --- |
| All keyframes repeat forever | `loopOut()` |
| Forward, backward, forward, and so on | `loopOut("pingpong")` |
| They repeat, and each time they start where the last time ended, like climbing stairs | `loopOut("offset")` |
| Only the part between the last two keyframes repeats | `loopOut("cycle", 1)` |
| It goes on at the speed it had at the end | `loopOut("continue")` |

`loopIn()` does the same before the first keyframe.

This one makes an animation go a little too far after each keyframe and then settle, as if the layer were on a spring:

```
k = 0;
for (i = 1; i <= numKeys; i++) if (key(i).time <= time) k = i;
if (k > 0) {
  late = time - key(k).time;
  v = velocityAtTime(key(k).time - 0.01);
  value + v * 0.1 * Math.sin(late * 12) * Math.exp(-4 * late)
} else value
```

`0.1` is how far it swings, `12` how fast, and `4` how soon it settles. The layer must arrive with some speed. With Easy Ease it arrives slowly and hardly swings.

### Fading and flickering

| What happens | Property | Expression |
| --- | --- | --- |
| Fades in during the first second of the layer | Opacity | `linear(time, inPoint, inPoint + 1, 0, 100)` |
| Fades in and out | Opacity | `Math.min(linear(time, inPoint, inPoint + 1, 0, 100), linear(time, outPoint - 1, outPoint, 100, 0))` |
| Fades in at the layer marker with the comment "Go" | Opacity | `t = marker.key("Go").time; linear(time, t, t + 1, 0, 100)` |
| Blinks once a second | Opacity | `time % 1 < 0.5 ? 100 : 0` |
| Flickers like an old lamp | Opacity | `posterizeTime(8); random(60, 100)` |
| Runs through all colors in 10 seconds | a color | `hslToRgb([time * 0.1 % 1, 1, 0.5, 1])` |

### Text and numbers

These are for **Source Text**.

| What the text shows | Expression |
| --- | --- |
| Counts from 0 to 100 in 3 seconds | `Math.round(linear(time, 0, 3, 0, 100))` |
| The same with one decimal and a percent sign | `linear(time, 0, 3, 0, 100).toFixed(1) + " %"` |
| An amount of money, with a comma for the thousands | `"$" + Math.round(linear(time, 0, 3, 0, 25000)).toLocaleString("en-US")` |
| Counts down from 10 | `Math.max(0, Math.ceil(10 - time))` |
| The time that has passed | `timeToCurrentFormat()` |
| Your text types itself, 10 letters a second | `value.substr(0, Math.floor(time * 10))` |
| The same text as another layer | `thisComp.layer("Title").text.sourceText` |
| The name of the composition | `thisComp.name` |
| The number of a slider | `Math.round(thisComp.layer("Knobs").effect("Slider Control")("Slider"))` |

To make a box that always fits a text, draw a rectangle on a shape layer, and put this on its **Size**. `40` and `20` are the margins.

```
r = thisComp.layer("Title").sourceRectAtTime();
[r.width + 40, r.height + 20]
```

The box grows from its middle. So center the text in the Paragraph panel, and put the box in the middle of it.

### Several layers

| What happens | Property | Expression |
| --- | --- | --- |
| Every layer is turned 15 degrees more than the one above it | Rotation | `index * 15` |
| Every layer gets its own random value and keeps it | Rotation | `seedRandom(index, true); random(0, 360)` |
| Does what the layer above did, half a second later. For every layer but the top one | Position | `thisComp.layer(index - 1).transform.position.valueAtTime(time - 0.5)` |
| Moves like the mirror image of another layer | Position | `p = thisComp.layer("Ball").transform.position; [thisComp.width - p[0], p[1]]` |
| Points at another layer with its right side. For the top side, add `+ 90` | Rotation | `d = thisComp.layer("Ball").transform.position - transform.position; radiansToDegrees(Math.atan2(d[1], d[0]))` |
| Keeps its size when its parent grows or shrinks | Scale | `s = parent.transform.scale; [value[0] * 100 / s[0], value[1] * 100 / s[1]]` |
| The point of an effect stays on another layer | for example **Flare Center** of Lens Flare | `l = thisComp.layer("Ball"); fromComp(l.toComp(l.transform.anchorPoint))` |
| Beats with the music and grows by up to half | Scale | `value * linear(thisComp.layer("Audio Amplitude").effect("Both Channels")("Slider"), 0, 40, 1, 1.5)` |

For the last one, first choose `Animation > Keyframe Assistant > Convert Audio to Keyframes`. It makes the layer `Audio Amplitude`. If the beat is too weak, use a smaller number than `40`.

## Write an expression

| What you want | How |
| --- | --- |
| Start | Hold `Alt` and click the stopwatch, in the Timeline or in Effect Controls |
| Start on several properties | Select them and choose `Animation > Add Expression` (`Alt+Shift+=`) |
| See the expressions of a layer | Select the layer and press `E` twice |
| Change one | Click its text. Or right-click the property and choose **Edit Expression** |
| Start a new line | `Enter` |
| Finish | Click an empty place, or press `Numpad Enter` |
| Throw away what you typed | `Esc` |
| Remove the expression | Hold `Alt` and click the stopwatch, or delete all of the text |

A number that comes from an expression is red. You can still drag it or type another one: this changes the property's own value, which the expression can use. There it is called `value`.

### The icons in the Timeline

<!-- picture: the row "Expression: Position" in the Timeline, with the equals sign, the spiral, the round button, the yellow triangle, and the text at the right -->

Below the property is a row such as **Expression: Position**. It has these icons:

| Icon | What it does |
| --- | --- |
| `=` | The expression is on. Click it to turn it off; the icon becomes `≠` |
| Spiral | The pick whip: drag it to another property, see [Follow another property](#follow-another-property) |
| Round button with a triangle | A list of all words, sorted by subject. The word that you choose goes into your text |
| Yellow triangle | The expression has an error. Point at the triangle to read it |

The small arrow in front of the stopwatch hides the row and shows it again.

### While you type

- A list of matching words opens. Choose one with `↑` and `↓`, and insert it with `Enter` or `Tab`. `Esc` closes the list, `Ctrl+Space` opens all words.
- After an opening bracket you see what belongs in the brackets.
- Capital letters matter: `loopOut` works, `loopout` does not.
- An expression can have several steps. A `;` ends a step. The last step gives the value.
- `s = 5` keeps a number under a name of your own, so that you can use it again.
- What follows `//` in a line is a note for you and is not calculated.

In `Edit > Preferences > Scripting & Expressions...`, below **Expression Editor**, you can make the letters larger (**Font Size:**), choose other colors (**Theme:**) and turn off the list of words (**Auto-Complete**).

### The result must fit

| Property | The last step must give |
| --- | --- |
| Rotation, Opacity, a slider | One number: `50` |
| Position, Anchor Point, Scale | Two numbers: `[960, 540]` |
| The same on a 3D layer | Three numbers: `[960, 540, 0]`. If you give two, the third becomes 0, in Scale 100 |
| A color | Four numbers from 0 to 1, for red, green, blue and opacity: `[1, 0.5, 0, 1]` |
| A checkbox | `1` for on, `0` for off |
| Source Text | A text in quotation marks: `"Hello"`. A number works, too |

To use only one of several numbers, write its place in square brackets, counted from 0: `position[0]` is X, `position[1]` is Y and `position[2]` is Z.

## Follow another property

With the pick whip you write the name of another property without typing.

1. Hold `Alt` and click the stopwatch of the property that should follow.
2. Drag the spiral in the new row to the other property. It may be in the Timeline, in Effect Controls or in the Properties panel.
3. The text is now something like `thisComp.layer("Ball").transform.rotation`. That is all.

You can add something after it: `/ 2` halves the value, `* -1` reverses it, and `+ 90` adds 90.

- It is even shorter with the spiral in the column **Parent & Link**, which every property has. Drag it, and the expression is written at once. `Shift+F4` shows this column.
- If one property has one number and the other has two, the pick whip writes what is needed, such as `[0]` for the first number.
- The pick whip works on Transform, Time Remap, Source Text, effects, masks, shapes and puppet pins. For Audio Levels, text animators and the options of cameras, lights and materials, type the name: see [Properties by name](#properties-by-name).
- Rename the layer, the composition or the effect whenever you like. The expressions get the new name by themselves. Only expressions on locked layers do not.

### Knobs for many layers

A null with effects from `Effect > Expression Controls` works like a control panel: you move one slider, and all layers follow.

1. Choose `Layer > New > Null Object` and name it `Knobs`.
2. Choose `Effect > Expression Controls > Slider Control`.
3. Press `E`. The effect appears below the layer. Open it with the small arrow, so that you see **Slider**.
4. Hold `Alt` and click the stopwatch of a property on another layer. Drag the spiral in its row to **Slider**.

If you have several knobs, give them names that say what they do: click the effect in the Timeline and press `Enter`.

This is how you read each of them. Put `thisComp.layer("Knobs").` in front if the effect is on another layer, and write the new name if you gave it one.

| Effect | Write | You get |
| --- | --- | --- |
| Slider Control | `effect("Slider Control")("Slider")` | A number |
| Angle Control | `effect("Angle Control")("Angle")` | Degrees |
| Checkbox Control | `effect("Checkbox Control")("Checkbox")` | `1` for on, `0` for off |
| Dropdown Menu Control | `effect("Dropdown Menu Control")("Menu")` | The number of the entry. The first one is 1 |
| Color Control | `effect("Color Control")("Color")` | A color |
| Point Control | `effect("Point Control")("Point")` | Two numbers |
| 3D Point Control | `effect("3D Point Control")("3D Point")` | Three numbers |
| Layer Control | `effect("Layer Control")("Layer")` | A layer. Go on with `.transform.position` |

With a checkbox you choose between two values. This is for **Opacity**:

```
thisComp.layer("Knobs").effect("Checkbox Control")("Checkbox") == 1 ? 100 : 0
```

If you want to use the composition several times with different settings, put the knobs into the Essential Graphics panel: see [Essential Graphics](essential-graphics.md).

## Turn off, copy, turn into keyframes

| What you want | How |
| --- | --- |
| Turn one expression off and on | Click `=` in its row |
| Turn all expressions of the selected layers off and on | `Layer > Switches > Disable Expressions` and `Layer > Switches > Enable Expressions` |
| Copy an expression to other properties | Select the property and choose `Edit > Copy Expression Only`. Select the others and press `Ctrl+V` |
| Copy a layer or a property so that the copy follows the original | `Edit > Copy with Property Links` (`Ctrl+Alt+C`), then `Ctrl+V` |
| The same, but in another composition the copy follows the layer with this name there | `Edit > Copy with Relative Property Links`, then `Ctrl+V` |
| Turn the result into keyframes | Select the property and choose `Animation > Keyframe Assistant > Convert Expression to Keyframes` |

This sets a keyframe on every frame of the layer. Keyframes that were there are replaced. The expression stays, but it is turned off.

## If an expression does not work

The property then shows the value that it has without the expression. You see the error in three places:

- A yellow bar at the bottom of the Composition panel says "This project contains expression errors: error 1 of 2". The arrows go to the next error, and the magnifier goes to the row in question.
- A yellow triangle appears in the row of the expression.
- Below the text you read the reason in short.

`Layer > Reveal > Reveal Expression Errors` lists all properties with an error in the Timeline.

The message may say "disabled", but the expression is not turned off. It is tried again in every frame and works as soon as the reason is gone.

| The message contains | What is wrong |
| --- | --- |
| "layer named ‘Titel’ is missing or does not exist" | There is no layer with exactly this name in this composition. The same message exists for compositions ("comp named …"), effects and masks. For footage it is "couldn’t find footage named ‘Titel’" |
| "property or method named ‘Sliders’ in Class ‘Group’ is missing or does not exist" | The effect or the group has no setting with this name |
| "loopout is not defined" | A word is spelled wrong. Check the capital letters. Or it is a text and needs quotation marks |
| "expression result must be of dimension 1, not 2" | The property needs one number and got two. Use one of them, with `[0]` at the end |
| "expression result must be of dimension 3, not 1" | The property needs a point and got one number. Write `[x, x]`. On a layer without 3D, two numbers are enough |
| "Undefined value used in expression" | You asked for a number that is not there, such as `[2]` of a point with only two |
| "cannot read property 'transform' of null" | What is before the dot does not exist, for example `parent` on a layer without a parent |
| "This property has no keyframes" | `loopOut()`, `loopIn()` and `nearestKey()` need keyframes |
| "This property has no keyframe number 5" | There are fewer keyframes, or fewer markers |
| "No active camera" | The composition has no camera at this time |
| "SyntaxError" | There is a bracket, a comma or a quotation mark too few or too many |
| "Expression result is not a finite number" or "invalid numeric result (divide by zero?)" | Something is divided by 0, or it is not a number |
| "Expression result must be a number, not the string" | The result is a text, but the property needs a number |
| "The expression does not come to an end (an endless loop?)" | The expression never finishes. BetterEffects stops it after about 5 seconds |

**If an old project has many errors,** it may still use the old expression language of After Effects, which does not have `let`, `const`, `=>` and other newer words. Choose `File > Project Settings...`, tab **Expressions**, and set **Expressions Engine:** to **JavaScript**. New projects have this already.

**To hide the yellow bar,** turn off **Show Warning Banner when Project Contains Expression Errors** in `Edit > Preferences > Scripting & Expressions...`.

## All words

The round button in the row of an expression has a list of them, too.

What is before the dot says whose value you mean: `thisComp.layer("Ball").transform.scale` is the scale of `Ball`. With nothing before it, you mean your own layer and your own property.

### Time

| Write | You get |
| --- | --- |
| `time` | The time of the composition in seconds, for example 2.5 |
| `inPoint`, `outPoint` | The seconds at which the layer begins and ends |
| `startTime` | The second at which its footage begins. This is before `inPoint` if you trimmed the beginning |
| `timeToFrames()`, `framesToTime(25)` | Seconds as frames, and frames as seconds |
| `posterizeTime(8)` | As the first step: what follows is calculated only 8 times a second |

### Values and keyframes

Each of these also works with another property in front, for example `thisComp.layer("Ball").transform.position.speed`.

| Write | You get |
| --- | --- |
| `value` | The value without the expression |
| `valueAtTime(2)` | The value at 2 seconds |
| `velocity`, `velocityAtTime(2)` | How much the value changes in a second |
| `speed`, `speedAtTime(2)` | The same as one number, also for a point |
| `wiggle(freq, amp)` | The value with a random motion: `freq` times a second, by about `amp` |
| `wiggle(freq, amp, octaves, amp_mult, t)` | With 2 or 3 `octaves` it trembles more finely. `amp_mult` says how strong each finer trembling is; without it, half as strong. `t` is another time |
| `temporalWiggle(freq, amp)` | The value stays on the path of its keyframes, but hurries and lags by about `amp` seconds |
| `smooth(0.5, 9)` | The average over half a second, from 9 samples. This removes the jitter from an animation |
| `loopOut(type, numKeyframes)`, `loopIn(type, numKeyframes)` | Repeats: see [Keyframes that go on](#keyframes-that-go-on). `numKeyframes` counts the parts between keyframes that repeat |
| `loopOutDuration(type, 1)`, `loopInDuration(type, 1)` | The same, but the last or the first second repeats |
| `numKeys` | How many keyframes there are |
| `key(1).time`, `key(1).value` | Time and value of the first keyframe. `key(numKeys)` is the last one |
| `nearestKey(time).index` | The number of the keyframe that is nearest |

### Numbers and points

| Write | You get |
| --- | --- |
| `+`, `-`, `*`, `/` | They work with points, too: `[1, 2] + [10, 20]` is `[11, 22]`, and `[1, 2] * 3` is `[3, 6]`. But `[1, 2] + 10` changes only the first number |
| `a % b` | What is left over when you divide. `time % 2` goes from 0 to 2 again and again |
| `test ? a : b` | `a` if the test is true, otherwise `b`. For example: `time > 2 ? 100 : 0` |
| `clamp(x, 0, 100)` | `x`, but never below 0 or above 100 |
| `length(a, b)` | The distance between two points |
| `length(a)`, `normalize(a)`, `dot(a, b)`, `cross(a, b)` | Calculations with directions |
| `add(a, b)`, `sub(a, b)`, `mul(a, 3)`, `div(a, 3)` | Plus, minus, times and divided by, as words |
| `lookAt(from, to)` | For Orientation: a 3D layer that looks from one point to the other. With `lookAt(thisComp.activeCamera.position, position)` it faces the camera |
| `Math.round(x)`, `Math.floor(x)`, `Math.ceil(x)` | Rounded, rounded down, rounded up |
| `Math.min(a, b)`, `Math.max(a, b)`, `Math.abs(x)` | The smaller one, the larger one, the number without its minus |
| `Math.sin(x)`, `Math.cos(x)`, `Math.atan2(y, x)`, `Math.PI` | For circles and angles. JavaScript counts angles in radians |
| `degreesToRadians(90)`, `radiansToDegrees(x)` | From one to the other |

The symbols for a test are `==` (equal), `!=` (not equal), `<`, `>`, `<=` and `>=`. Two tests are joined with `&&` for "and" or `||` for "or".

### From one value to another

`linear(t, tMin, tMax, value1, value2)` is the most useful word of all. While `t` goes from `tMin` to `tMax`, the result goes from `value1` to `value2`. Before and after, it stays where it is.

- `t` is often `time`, but it can be anything: a slider, the position of a layer, the loudness of music.
- The two values can be numbers, points or colors.
- `ease` does the same with a soft start and a soft end, `easeIn` with a soft start, `easeOut` with a soft end.
- `linear(t, value1, value2)` is for a `t` that goes from 0 to 1.

### Random numbers

| Write | You get |
| --- | --- |
| `random()` | A number between 0 and 1, a different one in every frame |
| `random(10)`, `random(5, 10)` | Between 0 and 10, between 5 and 10 |
| `gaussRandom(5, 10)` | The same, but numbers near the middle come more often, and a few are outside |
| `seedRandom(1)` | As the first step: different random numbers. Every number in the brackets gives different ones |
| `seedRandom(1, true)` | As the first step: the random number stays the same all the time |
| `noise(time)` | A random number that changes softly, between about -1 and 1 |

### Layers

| Write | You get |
| --- | --- |
| `thisLayer`, `thisComp` | Your own layer, your own composition |
| `thisComp.layer("Ball")` | The layer with this name |
| `thisComp.layer(1)` | The top layer |
| `thisComp.layer(thisLayer, 1)` | The layer below. `-1` is the one above |
| `comp("Intro").layer("Title")` | A layer in another composition |
| `index`, `name`, `width`, `height` | Number, name and size of the layer |
| `parent`, `hasParent` | The parent, and whether there is one |
| `enabled`, `active` | Whether the layer is turned on, and whether it shows at this time |
| `hasVideo`, `hasAudio`, `audioActive` | Whether it has a picture, has sound, and sounds at this time |
| `source`, `sourceTime(time)` | What the layer shows, and the time inside it |
| `sourceRectAtTime()` | The box around a text or a shape: `.left`, `.top`, `.width`, `.height` |
| `sampleImage([100, 50], [1, 1])` | The color of the layer at this point. The second pair is half the width and height of the area that is measured |

### Properties by name

| Where | Write |
| --- | --- |
| Transform | `transform.position`, `transform.anchorPoint`, `transform.scale`, `transform.rotation`, `transform.opacity`. `position` alone works, too |
| Transform of a 3D layer | also `transform.orientation`, `transform.xRotation`, `transform.yRotation`, `transform.zRotation` |
| Position with separated dimensions | `transform.xPosition`, `transform.yPosition`, `transform.zPosition` |
| Effects | `effect("Gaussian Blur")("Blurriness")`, with the names that Effect Controls shows. The pick whip writes `effect("Gaussian Blur")(1)`, which means the first setting |
| Masks | `mask("Mask 1").maskPath`, `.maskFeather`, `.maskOpacity`, `.maskExpansion` |
| Shape layers | `content("Rectangle 1").content("Rectangle Path 1").size`, `content("Rectangle 1").transform.position`, `content("Rectangle 1").content("Fill 1").color` |
| Text | `text.sourceText`, `text.animator("Animator 1").property.opacity`, `text.animator("Animator 1").selector(1).start` |
| Cameras | `thisComp.activeCamera.zoom`, `.pointOfInterest`, `.depthOfField`, `.focusDistance`, `.aperture`, `.blurLevel` |
| Lights | `thisComp.layer("Light 1").intensity`, `.color`, `.coneAngle`, `.coneFeather`, `.radius`, `.falloffDistance`, `.castsShadows`, `.shadowDarkness`, `.shadowDiffusion` |
| Material of a 3D layer | `materialOption.ambient`, `.diffuse`, `.specular`, `.shininess`, `.metal`, `.lightTransmission`, `.castsShadows`, `.acceptsShadows`, `.acceptsLights` |
| Sound, time remapping | `audioLevels` (left and right), `timeRemap` |

You can also use the names that the Timeline shows: `thisLayer("Transform")("Position")`.

### Places inside other layers

A layer counts its points from its own upper left corner, not from that of the composition. If the layer is moved, turned, scaled or has a parent, the same point has other numbers in the composition. These words convert them.

| Write | You get |
| --- | --- |
| `thisComp.layer("Ball").toComp([0, 0])` | Where a point of `Ball` is in the composition |
| `fromComp([960, 540])` | The reverse: a point of the composition, as your own layer counts it |
| `toWorld(point)`, `fromWorld(point)` | The same in 3D space, whatever the camera sees |
| `fromCompToSurface(point)` | The point of a 3D layer that you see at this place of the composition |
| `toCompVec(a)`, `fromCompVec(a)`, `toWorldVec(a)`, `fromWorldVec(a)` | The same for directions |

### Composition, footage, project

| Write | You get |
| --- | --- |
| `thisComp.width`, `.height`, `.pixelAspect` | The size of the composition |
| `thisComp.duration`, `.frameDuration`, `.displayStartTime` | Its length, the length of one frame and its start time, in seconds |
| `thisComp.name`, `.numLayers`, `.bgColor` | Its name, the number of layers, the background color |
| `thisComp.shutterAngle`, `.shutterPhase`, `.ntscDropFrame` | Other settings of the composition |
| `thisComp.activeCamera` | The camera that is used at this time |
| `footage("clip.mov").width`, `.height`, `.duration`, `.frameDuration`, `.pixelAspect` | Facts about a file in the Project panel |
| `thisProject.fullPath`, `.bitsPerChannel`, `.linearBlending` | Where the project is, and its color settings |

### The look of a text

On **Source Text**, an expression can change the look of the text as well as the words.

| Expression | What happens |
| --- | --- |
| `text.sourceText.style.setFontSize(80)` | A different size, the same text |
| `text.sourceText.style.setText("New").setFillColor([1, 0, 0])` | A different text, and red. You can add as many changes as you like |
| `text.sourceText.style.setFillColor([1, 0, 0], 0, 5)` | Only the first five letters: from letter 0 on, 5 letters |
| `thisComp.layer("Title").text.sourceText.style` | Your own words in the look of another text |

The changes are `setText`, `setFont`, `setFontSize`, `setFauxBold`, `setFauxItalic`, `setAllCaps`, `setSmallCaps`, `setFillColor`, `setApplyFill`, `setStrokeColor`, `setStrokeWidth`, `setApplyStroke`, `setTracking`, `setLeading`, `setAutoLeading`, `setBaselineShift` and `setJustification`.

- Those that turn something on or off need `true` or `false`.
- `setFont` needs the internal name of the font, for example `"Arial-BoldMT"`.
- `setJustification` needs `"alignLeft"`, `"alignCenter"` or `"alignRight"`.
- `text.sourceText.getStyleAt(0).fontSize` reads the size of the first letter. The others are read in the same way: `font`, `fillColor`, `tracking`, `leading` and so on.

### Letters one by one

A text animator can calculate a different value for every letter. Select an animator of the text layer and choose `Animation > Add Text Selector > Expression`. The property **Amount** of this selector has an expression from the start. Change it as you like. These words exist only there:

| Write | You get |
| --- | --- |
| `textIndex` | The number of the letter. The first one is 1 |
| `textTotal` | How many letters there are |
| `selectorValue` | The amount that the selectors above give |

An example: the animator sets **Opacity** to 0, and **Amount** has this expression. The letters appear softly one after the other.

```
linear(time, textIndex * 0.1, textIndex * 0.1 + 0.5, 100, 0)
```

### Paths

These work with the path of a mask or of a shape, such as `thisComp.layer("Road").mask("Mask 1").maskPath`. This name alone, on another path, copies the path.

| Write after it | You get |
| --- | --- |
| `.pointOnPath(0.5)` | The point halfway along the path. 0 is the start, 1 the end |
| `.tangentOnPath(0.5)`, `.normalOnPath(0.5)` | The direction of the path there, and the one across it |
| `.points()`, `.inTangents()`, `.outTangents()`, `.isClosed()` | The points and their handles, and whether the path is closed |

`createPath([[0, 0], [100, 0], [50, 80]], [], [], true)` makes a new path out of points. The two empty brackets are for the handles, and `true` closes the path.

### Markers

`marker` means the markers of your layer, `thisComp.marker` those of the composition.

| Write | You get |
| --- | --- |
| `marker.numKeys` | How many there are |
| `marker.key(1).time` | The time of the first one |
| `marker.key("Go").time` | The time of the one with this comment |
| `marker.nearestKey(time).comment` | The comment of the nearest one |
| `marker.key(1).duration` | How long it is |

### Colors

A color has four numbers from 0 to 1: red, green, blue and opacity.

| Write | You get |
| --- | --- |
| `hexToRgb("#ff8800")` | The color with this code |
| `rgbToHsl(color)` | Hue, saturation, lightness and opacity, from 0 to 1 |
| `hslToRgb([0.1, 1, 0.5, 1])` | The reverse |

### Time as text

| Write | You get |
| --- | --- |
| `timeToCurrentFormat()` | The time as the composition counts it |
| `timeToTimecode(time, 25)` | Hours, minutes, seconds and frames, at 25 frames a second. Without the `25` it counts 30 |
| `timeToNTSCTimecode()`, `timeToFeetAndFrames()` | For television with 29.97 frames a second, and for film |

### Data files

Import a `.json`, `.csv` or `.tsv` file like any footage. Then an expression can read it, for example to show prices or names. If the file changes later, select it in the Project panel and choose `File > Reload Footage`. The texts follow.

| Write | You get |
| --- | --- |
| `footage("prices.json").sourceData.title` | The entry `title` of a JSON file |
| `footage("prices.json").sourceData.prices[0]` | The first one in the list `prices` |
| `footage("table.csv").dataValue([1, 0])` | From a table: the second column, the first row. Both are counted from 0, and the row with the headings does not count |
| `footage("table.csv").sourceText` | The whole file as text |

### JavaScript

Expressions are JavaScript. If you know the language: `if`, `for`, functions, `let`, `const`, `=>`, templates, `Date`, `JSON`, and the functions of texts and lists all work.

| Example | You get |
| --- | --- |
| `["Red", "Green", "Blue"][index - 1]` | A different text for each of the first three layers |
| `value.toUpperCase()` | The text in capital letters |
| `"One\nTwo"` | Two lines |
| `String(index).padStart(3, "0")` | 001, 002, 003 and so on |

## What is different from After Effects

- **Random motion.** `wiggle()` and `random()` move as much and as fast, but not in the same way frame by frame: see [What looks different](after-effects.md#what-looks-different).
- **Graph Editor.** It shows the curve of the keyframes, not what the expression makes of it. To see that curve, turn the expression into keyframes. `Ctrl+Z` removes them again.
- **Words from After Effects 25 and 26** are missing. An expression that uses one of these gives an error: `nextKey()`, `previousKey()`, `layerByComment()`, and for the look of a text `replaceText`, `setHorizontalScaling`, `setVerticalScaling`, `setKerning`, `setLigature`, `setDigitSet` and others for paragraphs.
- **Dropdown menus.** The text of an entry (`.text`, `.items`) is missing, too. It is empty, often without an error. Ask for the number of the entry instead.
- **Libraries of functions** in a `.jsx` file cannot be imported as footage. Copy the function into your expression.
- **Selectors of a text animator** that you add here are found only by their number: `selector(1)`, not `selector("Range Selector 1")`.
- **Numbers in other languages.** `toLocaleString()` can write them as in English, German and French. For other languages it writes them as in English.

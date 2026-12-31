# Animation presets

An animation preset keeps effects, settings, keyframes and expressions in a file, so that you can use them again on another layer. BetterEffects reads and writes the preset files of After Effects (`.ffx`).

## Find a preset

Presets are in the Effects & Presets panel (`Ctrl+5`), in the first group "* Animation Presets". `Animation > Browse Presets...` opens the panel at this place.

| Folder | What is in it |
| --- | --- |
| Backgrounds, Text, Transitions and others | [Presets that come with BetterEffects](#presets-that-come-with-bettereffects) |
| Entrances and Exits, Endless Motion, Text Motion | Presets from the Plug-in Market that are there from the start, see [Plug-ins](plug-ins.md#what-comes-with-bettereffects) |
| User Presets | Your own |
| Folders that you added | See [Add presets](#add-presets) |

<!-- picture: the Effects & Presets panel with the group * Animation Presets open -->

Type into the search field to find a preset by its name, or by the name of its folder. If you see no presets at all, open the panel menu and turn on **Show Animation Presets**.

## Use a preset

1. Move the current time to the moment where the animation is to begin.
2. Select one or more layers.
3. Double-click the preset. Or drag it onto a layer.

The first keyframe is placed at the current time. One `Ctrl+Z` takes the whole preset back.

- **No layer selected?** Then the preset makes a new layer. It is a text layer if the preset animates text, otherwise a solid.
- **An effect is selected on the layer?** If the preset has the same effect, it replaces the selected one. So you can use a preset twice without getting everything double. If you want both, deselect the effect first.
- **The preset is somewhere else on your disk?** Choose `Animation > Apply Animation Preset...` and pick the file. Or drag the `.ffx` file from the file manager onto the layer.
- **The same one again?** `Ctrl+Alt+Shift+F` uses the last preset again. `Animation > Recent Animation Presets` has the last 20.
- **Only for one effect?** In the panel menu of the Effect Controls panel, turn on **Show Animation Presets**. Every effect then has a menu "Animation Presets" with the presets made for it.

If BetterEffects cannot use a part of the preset, a message lists it. The rest is applied.

## Add presets

Presets that you download, or bring from another computer, are files that end in `.ffx`.

- Put them into the folder `Adobe/After Effects 2026/User Presets` in your documents folder. This is where After Effects keeps yours on Windows. The folder of any version works, and you can copy the whole folder from the other computer.
- Or keep them where you like, and add that folder: `Edit > Preferences > Plug-in & Script Folders...`, **Add Folder...**.

They appear in the Effects & Presets panel by themselves. If not, choose **Refresh List** in the panel menu.

The presets that come with After Effects are files, too. On Windows they are in the program's folder, in `Support Files\Presets`. If you have After Effects, you can copy this folder and add it in the same way.

## Save your own preset

1. On one layer, select what you want to keep: effects, properties, keyframes or groups. You can do this in the Timeline or in the Effect Controls panel.
2. Choose `Animation > Save Animation Preset...`.
3. Give it a name and save. Stay in the folder that is shown, then the preset appears under User Presets.

You can also drag what you selected onto the list in the Effects & Presets panel.

- If only some keyframes of a property are selected, only these are saved.
- If one setting of an effect is selected, the whole effect is saved.
- The command is gray when only a layer is selected, and when you selected things on several layers.
- The file works in After Effects, too. If something has no place in such a file, a message lists it.

To rename or delete a preset, select it, choose **Show in Folder** in the panel menu, and change the file there.

## Presets that come with BetterEffects

These are simple presets, good to begin with. Change them afterwards in the Effect Controls panel.

| Folder | Preset | What it does |
| --- | --- | --- |
| Adobe Express/In | Soft Focus Entrance | From blurred to sharp in 0.4 seconds |
| Adobe Express/Looping | Light Drift | Soft clouds of light and shadow that move for 4 seconds |
| Adobe Express/Out | Soft Focus Exit | From sharp to blurred in 0.4 seconds |
| Backgrounds | Slow Cloud Field | Clouds that move slowly for 5 seconds |
| Behaviors | Exposure Lift | From darker to normal in 0.75 seconds |
| Image - Creative | Faded Silver | Takes most of the color away |
| Image - Special Effects | Fine Grain | A little noise |
| Image - Utilities | Midtone Lift | Makes the middle tones a little brighter |
| Legacy | Soft Monochrome | Almost black and white |
| Shapes/Backgrounds | Paper Texture | The surface of paper |
| Shapes/Elements | Soft Edge | A small blur |
| Shapes/Sprites - Animated | Iris Reveal | Appears as if the hand of a clock uncovers it, in 0.65 seconds |
| Shapes/Sprites - Still | Bright Accent | Brighter, with more contrast |
| Sound Effects | Room Slap | A short echo for sound |
| Synthetics | Fine Smoke | Thin smoke that moves for 4 seconds |
| Text/Animate In | Type in Focus | From blurred to sharp in 0.55 seconds |
| Text/Animate Out | Soft Type Exit | Wiped away with a soft edge in 0.55 seconds |
| Text/Blurs | Ink Bloom | Becomes a little blurred in 1 second |
| Text/Fill and Stroke | Silver Lettering | Makes colored text nearly gray |
| Transitions - Dissolves | Tile Dissolve | Disappears in small blocks in 0.8 seconds |
| Transitions - Movement | Clock Sweep | Disappears as if the hand of a clock wipes it away, in 0.8 seconds |
| Transitions - Wipes | Feathered Diagonal | Wiped away at an angle, with a very soft edge, in 0.7 seconds |

Light Drift, Slow Cloud Field, Paper Texture and Fine Smoke draw a picture of their own over the layer. Use them while no layer is selected: they get a new layer then.

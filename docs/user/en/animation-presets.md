# Animation presets

An animation preset keeps effects, settings, keyframes and expressions in a file, so that you can use them again on another layer. BetterEffects reads and writes the preset files of After Effects (`.ffx`).

## Find a preset

Presets are in the Effects & Presets panel (`Ctrl+5`), in the first group, **\* Animation Presets**. `Animation > Browse Presets...` opens the panel at this place.

| Folder | What is in it |
| --- | --- |
| Backgrounds, Text, Transitions and others | [Presets that come with BetterEffects](#presets-that-come-with-bettereffects) |
| Entrances and Exits, Endless Motion, Text Motion | Presets from the Plug-in Market that are there from the start: see [Plug-ins](plug-ins.md#what-comes-with-bettereffects) |
| User Presets | Your own |
| Folders that you added | See [Add presets](#add-presets) |

<!-- picture: the Effects & Presets panel with the group * Animation Presets open -->

Type into the search field to find a preset by its name, or by the name of its folder. If you see no presets at all, open the panel menu and turn on **Show Animation Presets**.

## Use a preset

1. Move the current time to where the animation should begin.
2. Select one or more layers.
3. Double-click the preset. Or drag it onto a layer.

The first keyframe is placed at the current time. The presets in Entrances and Exits, Endless Motion and Text Motion have no keyframes: they begin and end with the layer, wherever the current time is. One `Ctrl+Z` removes the whole preset again.

- **If no layer is selected,** the preset makes a new one: a text layer if the preset animates text, otherwise a solid.
- **If an effect is selected on the layer** and the preset contains the same effect, the preset replaces it. So you can apply a preset again without doubling its effects. To keep both, deselect the effect first.
- **If the preset is somewhere else on your disk,** choose `Animation > Apply Animation Preset...` and pick the file. Or drag the `.ffx` file from the file manager onto the layer.
- **To use the same preset again,** press `Ctrl+Alt+Shift+F`. `Animation > Recent Animation Presets` has the last 20.
- **To see only the presets for one effect,** turn on **Show Animation Presets** in the panel menu of the Effect Controls panel. Every effect then has a menu **Animation Presets** with the presets made for it.

If BetterEffects cannot use a part of the preset, a message lists it. The rest is applied.

## Add presets

Presets that you download, or bring from another computer, are files that end in `.ffx`.

- **The easiest way:** keep them in a folder of your own and add it with `Edit > Preferences > Plug-in & Script Folders...`, **Add Folder...**.
- **Or put them into the folder** where BetterEffects saves your own presets: see [Where things are](linux.md#where-things-are).
- **To bring all your presets from Windows,** copy the folder `Adobe/After Effects 2026/User Presets` to the same place in your documents folder here. Make the folders if they are missing. The folder of any version works.

They appear in the Effects & Presets panel by themselves. If not, choose **Refresh List** in the panel menu.

The presets that come with After Effects are files, too. On Windows they are in the program's folder, in `Support Files\Presets`. If you have After Effects, you can copy this folder and add it in the same way.

## Save your own preset

1. On one layer, select what you want to keep: effects, properties, keyframes or groups. You can do this in the Timeline or in the Effect Controls panel.
2. Choose `Animation > Save Animation Preset...`.
3. Give it a name and save. If you stay in the folder that is shown, the preset appears under **User Presets**.

You can also drag what you selected onto the list in the Effects & Presets panel.

- If only some keyframes of a property are selected, only these are saved.
- If one setting of an effect is selected, the whole effect is saved.
- The command is gray when only a layer is selected, and when you selected things on several layers.
- The file works in After Effects, too. If something has no place in such a file, a message lists it.

To rename or delete a preset, select it, choose **Show in Folder** in the panel menu, and change the file there.

## Presets that come with BetterEffects

These are simple presets, good to start with. Change them afterwards in the Effect Controls panel.

| Folder | Preset | What it does |
| --- | --- | --- |
| Adobe Express/In | Soft Focus Entrance | From blurred to sharp in 0.4 seconds |
| Adobe Express/Looping | Light Drift | Soft clouds of light and shadow that move for 4 seconds |
| Adobe Express/Out | Soft Focus Exit | From sharp to blurred in 0.4 seconds |
| Backgrounds | Slow Cloud Field | Clouds that move slowly for 5 seconds |
| Behaviors | Exposure Lift | From darker to normal in 0.75 seconds |
| Image - Creative | Faded Silver | Removes most of the color |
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

# Plug-ins

This page is about additions to BetterEffects: effects, presets, templates and small tools from the Plug-in Market, the folders BetterEffects looks into, and the Quick Search window. It also says what happens to plug-ins that you know from After Effects.

## Plug-ins made for After Effects

Effects that you install in After Effects, such as Sapphire or Element 3D, are Windows programs (`.aex` files). Whether they run here: see [BetterEffects on Linux](linux.md#after-effects-plug-ins).

A project that uses them opens all the same. An effect whose plug-in is missing stays on its layer with all its settings and keyframes, and the picture is drawn without it. When you save the project, After Effects finds the effect there again.

What you can do instead:

- Look through the `Effect` menu first. The effects that come with After Effects are part of BetterEffects, also those whose names begin with "CC". See [Effects](effect-reference.md).
- Look into the Plug-in Market, below.
- Render the layer with its plug-in in After Effects as a movie with transparency, and use that movie here.

## Plug-in Market

`Window > Plug-in Market...` shows plug-ins made for BetterEffects. They are effects, animation presets, project templates and script tools. You install them with one click and use them at once.

<!-- picture: the Plug-in Market with the list at the left and the cards of some effects -->

On the left you choose what is shown: **All Plug-ins**, **Installed**, or one of the **Kinds**. At the top is a search field. Click a plug-in to see pictures, a description, its versions, and what it can do on your computer.

When you open the market, it gets the newest list from the internet. Without the internet you see the last list, and you can still install what comes packed with BetterEffects.

### Install a plug-in

Click **Install**.

- Effects, presets and templates carry no program code. They can only draw. They cannot read your files or connect to anything.
- A plug-in with a script asks you first. The window lists what the script could do. Click **Allow and Install** if you agree. BetterEffects lets it do nothing else.

### Where to find it afterwards

| Kind | Where it is | Button in the market |
| --- | --- | --- |
| Effect | `Effect` menu and Effects & Presets panel, in the category of the effect | **Add to Layer** |
| Animation presets | Effects & Presets panel, "* Animation Presets", in a folder with the name of the plug-in | **Add to Layer** |
| Script tool | `Animation > Script Tools` | **Run** |
| Project template | `File > New > From Template` | **New Project from It** |

**Add to Layer** needs a selected layer.

### What comes with BetterEffects

These plug-ins are there from the start. In the market they are marked "Comes with BAE".

| Effect | Menu | What it does |
| --- | --- | --- |
| Halftone | `Effect > Stylize` | Prints the picture as dots, like a newspaper or a comic |
| CRT Screen | `Effect > Stylize` | An old television: lines, colored dots, a curved glass |
| Crosshatch | `Effect > Stylize` | Draws the picture with a pen, with more lines where it is darker |
| Honeycomb Mosaic | `Effect > Stylize` | The picture in cells: hexagons, triangles or diamonds |
| Pixel Dither | `Effect > Stylize` | Big pixels and few colors, as on an old computer |
| Prism Split | `Effect > Stylize` | Splits the light into its colors, along a line or from a point |
| Flowing Gradient | `Effect > Generate` | Four colors that flow into each other, for backgrounds. It can loop |
| Light Leak | `Effect > Generate` | Warm light that drifts over the picture, as on film |
| Motion Grid | `Effect > Generate` | A grid for backgrounds, flat or as a floor to the horizon |
| Duotone | `Effect > Color Correction` | Gives dark, middle and light parts colors of your own |

| Animation presets | What is in it |
| --- | --- |
| Entrances and Exits | 15 presets that bring a layer in or take it out: Fade In, Rise In, Drop In, From the Left, From the Right, Pop In, Settle In, Swing In, Bounce In, Focus In, Fade Out, Sink Out, Fly Out to the Right, Shrink Out, Blur Out |
| Endless Motion | 9 presets that keep a layer moving: Float, Pulse, Sway, Flicker, Blink, Spin, Jitter, Orbit, Heartbeat |
| Text Motion | 10 presets for text layers: Typewriter, Letters Rise, Letters Drop, Letters Pop, Letters Focus, Letters Turn In, Letters at Random, Words Rise, Letters Gather, Wave |

These presets have no keyframes that you would have to move. Trim the layer, and the entrance still begins where the layer begins. Two sliders in the Effect Controls panel set how long it takes and how strong it is. How to use presets: [Animation presets](animation-presets.md).

### More in the market

| Plug-in | What it does |
| --- | --- |
| Controller | Makes one null for all selected layers. Move it, and they come along |
| Loop Keyframes | Repeats the keyframes of the selected layers until the layers end |
| Quick Fade | Fades the selected layers in, out, or both, in half a second |
| Snap to Pixels | Puts layers on whole pixels, so that text and lines are sharp |
| Stagger Layers | Starts the selected layers one after the other |
| Lower Thirds | Project template with three name tags, 1920 x 1080. The colors are on the layer "Colors" |

### Update, turn off, remove

Click **Installed** in the market.

- **Check Now** looks for new versions. Then click **Update** at a plug-in, or **Update All**. If a new version may change how your projects look, the market says so.
- **Go Back to** brings back the version you had before.
- The switch **Enabled** turns a plug-in off and on.
- **Remove...** deletes it. Projects that use it keep all settings. Install the plug-in again, and they look as before. What comes with BetterEffects can be turned off, but not removed.

"Too slow for this graphics card, switched off" means: BetterEffects tried the effect, and it would have blocked your computer. **Enable** tries it again.

### From GitHub or from a file

Not every plug-in is in the market. If you know its page on GitHub, paste the address into the search field and click **Install**. The short form works, too: `owner/repository`.

Nobody has checked such a plug-in. Install it only if you trust the person who made it, and save your project before you use it for the first time.

A plug-in that you got as a `.baeplugin` file: click **Install from File...**, or drag the file onto the window.

## Folders for plug-ins and scripts

`Edit > Preferences > Plug-in & Script Folders...` shows the folders BetterEffects looks into, and how much it found in each of them.

- **Add Folder...** adds one of your own, for example a folder with scripts on another disk. It counts after you click OK. Animation presets in it appear in the Effects & Presets panel, too.
- **Open Folder** shows the selected folder in the file manager.
- **Search Again** looks for new files. Click it after you put something into a folder, then you need not restart.
- **Remove** takes a folder of yours off the list. The folder itself stays.

To switch off a script or a preset without deleting it, move it into a folder whose name is in parentheses, for example `(off)`.

Where these folders are: see [BetterEffects on Linux](linux.md#where-things-are). How to install scripts: [Scripts](scripting.md#install-a-script).

## Extension panels

Some additions to After Effects are panels with a window of their own, for example Bodymovin. See [BetterEffects on Linux](linux.md#extension-panels).

## Quick Search

Quick Search does what FX Console does in After Effects. It is built in.

1. Select a layer.
2. Press `Ctrl+Space`. A small window opens beside the pointer.
3. Type a part of the name of an effect or a preset. Small typing errors do not matter.
4. Choose with the arrow keys and press `Enter`.

The effect goes onto all selected layers. One `Ctrl+Z` takes it back. `Esc` closes the window.

| Key | What it does |
| --- | --- |
| `Enter` | Adds the effect to all selected layers |
| `Ctrl+Enter` | Adds it on a new layer |
| `Ctrl+Alt+Enter` | Adds it on a new adjustment layer |
| `↑`, `↓`, `Page Up`, `Page Down` | Move in the list |
| `Tab` | Goes to the next group: effects, presets |
| `1` to `9`, before you type anything | Adds the effect that you put on this key |

Begin with `e:` to search effects only, with `p:` for presets only.

Right-click a line in the list to make it a favorite, to put it on a number key (**Create Shortcut**), or to hide it for good (**Blacklist**).

The buttons in the window:

- The camera (**Keep Frame in Gallery**) keeps a picture of the current frame. **Frame Gallery** shows these pictures, for comparing. Both are also in the `Composition` menu.
- **Save Picture...** copies the current frame, or saves it as PNG or JPG.
- **Settings** has the key that opens the window, light or dark colors, the number keys, the favorites, other names for effects, and the hidden ones.

If the key does nothing, another program may use it. Choose another one in **Settings**. To switch Quick Search off, turn off "Built-in Quick Search" in `Edit > Preferences > Previews...`.

`Edit > Quick Apply...` (`Ctrl+Enter`) is After Effects' own search. It works the same way and finds the commands of the menus, too.

## On the command line

| Command | What it does |
| --- | --- |
| `bae plugin search halftone` | Looks in the market |
| `bae plugin list` | Lists what is installed |
| `bae plugin info org.bae.halftone` | Shows what a plug-in is and what it can do |
| `bae plugin install org.bae.quick-fade` | Installs from the market. A file, a folder or `owner/repository` works, too |
| `bae plugin update --check` | Looks for new versions. Without `--check` it installs them |
| `bae plugin rollback org.bae.halftone` | Goes back to the version before |
| `bae plugin disable org.bae.halftone` | Turns it off; `enable` turns it on |
| `bae plugin remove org.bae.quick-fade` | Removes it |

A plug-in with a script asks for permission here, too: the command prints what it wants and a code. If you agree, run the command again with `--approve` and this code.

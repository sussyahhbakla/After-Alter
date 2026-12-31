# Essential Graphics

The Essential Graphics panel collects the important controls of a composition in one list: a text, a color, a size, a picture. This makes two things easy:

- You change the composition in one place, without looking for the properties in the Timeline.
- You use the same composition several times, and every copy has its own text, color or picture.

## Example: one name tag for five people

1. Make a composition with a text layer. Call it `Name tag`.
2. Choose `Composition > Open in Essential Graphics`.
3. In the Timeline, open the text layer and drag its property **Source Text** into the panel.
4. Put `Name tag` five times into another composition.
5. In that composition, open one of the five layers in the Timeline. Its text is in the group **Essential Properties**. Type the first name and press `Enter`. Do the same with the other layers.

The composition `Name tag` itself does not change. If you change its look, all five name tags change with it.

<!-- picture: the Essential Graphics panel with a few controls, and beside it the group Essential Properties of a layer in the Timeline -->

## Open the panel

- `Composition > Open in Essential Graphics` opens the panel with the list of the composition you are working in.
- `Window > Essential Graphics` opens the panel only. At the top, **Primary:** chooses the composition whose list you see.
- `Window > Workspace > Essential Graphics` arranges the window for this work.

**Name:** is the name of the template. As long as you do not type one, it is the name of the composition.

## Add a property

Do one of these:

- Drag the property from the Timeline into the panel. A line shows where it will go.
- Select the property and choose `Animation > Add Property to Essential Graphics`.
- Right-click the property in the Timeline and choose the same command.

You can add numbers, switches, colors, points, menus and text, but not paths. The property must be on a layer of this composition, and it can be in the list only once.

The control in the panel changes the property itself. If you delete the layer or the effect, its controls leave the list, too. `Ctrl+Z` brings both back.

## Add a picture or a movie

Do this if every copy should show a different picture or movie:

- Right-click the layer in the Timeline and choose **Add to Essential Graphics**. If several layers are selected, all of them are added.
- Or drag the name of the layer into the panel.

This works with footage and with compositions. It does not work with solids, or with layers that have only sound.

## Arrange the list

- Drag a row up or down to move it.
- Double-click a name to change it.
- **Add Formatting** at the bottom adds a group or a comment. Drag rows into a group to keep the list tidy.
- Right-click a row for **Rename**, **Reveal in Timeline** and **Delete**. **Delete** removes it from the list. The property itself stays.

"Missing Property" means that the property is gone. Delete the row.

## Use the composition several times

Put the composition as a layer into another one, as often as you like. In the Timeline, each of these layers has the group **Essential Properties** with the controls from the list. What you change there affects only this layer. You can also set keyframes.

To go back to the value of the composition, right-click the property and choose **Reset**.

### Replace a picture or a movie

Under **Essential Properties**, a picture or a movie is a menu. Choose another item of your project there, or drag the item from the Project panel onto this row. The first entry of the menu brings back the original.

The new picture is scaled to cover the old one and is centered on it. To change what you see of it, open the folder `Media Replacement Comps` in the Project panel. There is a small composition for each replaced picture. Move or scale the picture in it.

## To and from After Effects

The list, its groups, its comments and the values of every copy come over from an `.aep` project, and go back into it when you save. A template from a `.mogrt` file opens, too: see [Motion Graphics templates](after-effects.md#motion-graphics-templates).

`File > Export > AE Script (.jsx)...` writes the list without groups and comments, because scripts of After Effects cannot make them.

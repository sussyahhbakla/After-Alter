# Drawings from Illustrator and Inkscape

Logos, icons and other drawings made of lines stay sharp at every size. BetterEffects reads them from the files of Adobe Illustrator, from PDF and from SVG. You do not need Illustrator for this.

| File | What you get |
| --- | --- |
| `.ai`, `.pdf` | Footage: one item that shows the whole drawing. You can [turn it into shapes](#turn-it-into-shapes) later. |
| `.svg` | A composition with a shape layer. You can change its paths and colors at once. See [SVG files](#svg-files). |

From Inkscape, take SVG if you want to move the single parts. Take PDF if the drawing has to look exactly as it does there.

## Import an Illustrator or PDF file

1. Choose `File > Import > File...` and pick the file. Or drag it from the file manager onto the Project panel.
2. Drag the new item from the Project panel into your composition.

- You see the first artboard, or the first page.
- The item shows all layers of the drawing together. To animate the parts, turn it into shapes, or save each part as a file of its own.
- The file may have rights set, as long as it opens without a password. A PDF that asks for a password cannot be imported. Save it without one first.
- EPS files cannot be read. Save them as PDF.

## Keep it sharp

When you make the layer larger than 100%, it gets blurred, like a photo. To prevent this, turn on the switch "Collapse Transformations" of the layer in the Timeline, or choose `Layer > Switches > Collapse`. The drawing is then drawn anew at every size.

Shape layers are always sharp. They do not need the switch.

## Turn it into shapes

1. Select the layer with the drawing.
2. Choose `Layer > Create > Create Shapes from Vector Layer`.

A new shape layer appears directly above. Its name ends in "Outlines". All paths, fills, strokes and gradients are in it, in groups, and you can change and animate them. Position, size, masks and effects of the old layer are taken over. The old layer is hidden; you can delete it.

Three things do not become shapes, and no message says so. Compare the new layer with the old one:

- **Text** is missing. Turn it into paths in the drawing program first: in Inkscape with `Path > Object to Path`, in Illustrator with `Type > Create Outlines`. Then save the file again.
- **Photos** and other pictures in the drawing are missing.
- **Clipped parts** show completely, also what the clipping hid. Cut them off in the drawing program first, or draw a mask here.

## SVG files

`File > Import > File...` makes a composition from an `.svg` file. It has the size of the drawing, 30 frames per second and 10 seconds. In it is a shape layer with all paths. One `Ctrl+Z` takes everything out again.

A window "Import SVG" lists what was left out. These things cannot be taken over: text, pictures, patterns, masks, blur and other filters, and animation.

- Text: in Inkscape, select it and choose `Path > Object to Path`, then save again.
- If the rest matters, too, save the drawing as PDF in Inkscape and import that file.
- "SVG is too large or deeply nested." means that the file has more than 2 MB, or too many groups in groups. Save it as PDF, too.

## Change the drawing later

An `.ai` or `.pdf` item stays connected to its file. Change the drawing in its program and save it. When you come back to BetterEffects, the new version is there. If not, select the item and choose `File > Reload Footage`.

Shapes and SVG compositions are not connected to the file any more. After a change, import the file again.

## Messages after the import

| Message | What to do |
| --- | --- |
| "Letters are missing: these fonts are not in the file" | Save the file again with the fonts embedded, or turn the text into paths |
| "Pictures are missing: BAE cannot read how they are kept" | The file keeps its pictures in a rare format. Save it again with JPEG pictures, or save the whole drawing as PNG |
| "A pattern is missing: it has too many pieces." | Make the pattern simpler, or save the whole drawing as a large PNG |
| "It was saved without PDF content" | In Illustrator, save it again with "Create PDF Compatible File" turned on |
| "These files could not be imported because their format is not supported:" | The file asks for a password, forbids copying, or is damaged. Save it again without protection |

# Proxies

A proxy is a small, quick stand-in for a heavy movie or composition. You work with the small one. The export uses the original by itself.

Use one when a preview takes too long, for example with 4K footage, or with a finished composition full of effects.

## Set a file as proxy

If you already have a small copy of a movie:

1. Select the movie in the Project panel.
2. Choose `File > Set Proxy > File...` (`Ctrl+Alt+P`) and pick the small file.

It is used at once. BetterEffects draws it as large as the original, so nothing moves in your compositions.

The proxy should be as long as the original. If it is shorter, its last frame stays.

`File > Set Proxy > None` removes the proxy from the item. The file itself stays on the disk.

This works for movies, pictures, sequences and compositions, also for several selected items at once.

## Make a small copy of a movie

`File > Create Proxy` works for compositions only. For a movie, do this instead:

1. Select the movie in the Project panel and choose `File > New Comp from Selection...`. A composition with only this movie opens.
2. Choose `Composition > Add to Render Queue` (`Ctrl+M`).
3. Click the blue text after **Render Settings:** and set **Resolution:** to **Half**. For 4K, choose **Quarter**.
4. Click the arrow after **Output Module:** and choose **High Quality**. This is ProRes, which plays smoothly.
5. Click **Render**.
6. Select the movie in the Project panel again, choose `File > Set Proxy > File...` and pick the new file.

You can now delete the composition from step 1.

If the movie is transparent, click the blue text after **Output Module:** in step 4 instead. Choose **PNG Sequence** and set **Channels:** to **RGB + Alpha**.

## Make a proxy of a composition

1. Select the composition in the Project panel, or open it.
2. Choose `File > Create Proxy > Movie...` for the whole composition. `File > Create Proxy > Still...` uses only the frame at the current time. This is enough when nothing moves.
3. Choose a folder and a name. A movie proxy consists of many numbered pictures, so give it a folder of its own.
4. The Render Queue opens with a new item. Click **Render**.
5. Leave the Render Queue in view until it is done. Then the proxy is set and turned on. If another panel is in front of it, click the tab **Render Queue** once.

If your composition does not run at 30 frames per second, a proxy made with `Movie...` plays too fast or too slow at first. Select the composition in the Project panel and choose `File > Interpret Footage > Proxy...`. Click **Assume this frame rate:**, type the frame rate of the composition and click **OK**.

`Movie...` makes PNG pictures in half the size, `Still...` one PNG in full size. Both keep the transparency.

**The proxy does not follow your changes.** If you change the composition, you still see the old pictures. Turn the proxy off while you work on this composition, and make it again when you are done.

To change the settings for all new proxies, choose them in `Edit > Templates > Render Settings...` and `Edit > Templates > Output Module...` at **Movie Proxy Default:** and **Still Proxy Default:**.

## Turn a proxy on and off

An item with a proxy has a small square on its left in the Project panel. Click it to switch.

| Square | What you see in your compositions |
| --- | --- |
| Filled | The proxy |
| Empty | The original |
| In a warning color | The original, because the proxy file is missing |

<!-- picture: the Project panel with two items, one with a filled and one with an empty square -->

## Proxies in the export

A normal export uses no proxies at all, whatever the squares say. This is part of **Best Settings**, with which every new render item starts.

You can choose something else at **Proxy Use:** in the render settings:

| Choice | The export uses |
| --- | --- |
| **Use No Proxies** | The originals |
| **Current Settings** | What the squares say. **Draft Settings** does this, too |
| **Use All Proxies** | All proxies, also those that are turned off |
| **Use Comp Proxies Only** | The proxies of compositions, but the originals of footage |

If a proxy file is missing, the original is used.

## If a proxy looks wrong

- **Too fast or too slow, or dark edges:** select the item and choose `File > Interpret Footage > Proxy...`. There you set the frame rate and the kind of transparency for the proxy. `File > Interpret Footage > Main...` does the same for the original.
- **An old state:** the composition was changed after its proxy was made. Make the proxy again.
- **No square after rendering:** click the tab **Render Queue** once.
- **`Set Proxy` is gray when you right-click a movie:** use the menu `File`. There it works.

# Preview

A preview plays your composition in the Composition panel. It works as in After Effects: the frames are drawn, kept in memory, and then play in real time.

## Play

| What you want | Shortcut |
| --- | --- |
| Play from the current time at once, and stop | `Space` |
| A smooth preview of the work area: first all frames are prepared, then they play | `Num 0` |
| The same with every second frame only: ready in half the time | `Shift+Num 0` |
| The last five frames up to the current time | `Alt+Num 0` |
| Only the sound, from the current time | `Num .` |
| Only the sound of the work area | `Alt+Num .` |
| Stop | `Esc` |

`B` and `N` set the start and the end of the work area. The shorter the work area, the faster the preview.

`Num 0` is the zero of the number pad. If your keyboard has no number pad, use `Space`, or give the command another shortcut: see [Change a shortcut](shortcuts.md#change-a-shortcut).

## What happens while it plays

- BetterEffects shows every frame. If one is not ready, picture and sound wait for it. So the first pass can be slow and the sound can stutter. From the second pass on, it plays in real time.
- After a change, only the frames that this change touches are drawn again.
- The upper right corner of the Composition panel shows how fast it plays, for example "24.0 fps". If the number is lower than the frame rate of your composition, the preview is not in real time yet.
- While frames are prepared, it shows "Caching frames" and a count. Press the same shortcut again to play what is ready so far.

The preview never changes your export. An exported movie always has every frame.

## The green line

A green line runs under the work area bar in the Timeline. It marks the frames that are ready. Where it is green, the preview plays in real time. When you change something, the line gets a gap there.

<!-- picture: the Timeline with a work area that is half green -->

You can hide the line in the panel menu of the Timeline: **Show Cache Indicators**.

## Settings in the Preview panel

The Preview panel is at the upper right, above the Properties panel. At first it shows only the buttons: drag its lower edge down to see the settings. If the panel is not there, open it with `Window > Preview` (`Ctrl+3`).

**Spacebar**, **Numpad 0** and **Shift + Numpad 0** each have settings of their own. Choose one of them at **Shortcut** first, then change what it does:

| Setting | Meaning |
| --- | --- |
| **Include:** | Three buttons: picture, sound, loop |
| **Cache Before Playback** | On: prepares all frames first, then plays. Off: plays at once |
| **Range** | **Work Area**, **Work Area Extended By Current Time** or **Entire Duration** |
| **Play From** | **Start of Range** or **Current Time** |
| **Frame Rate** | Lower than the composition: fewer frames to draw |
| **Skip** | Leaves out frames: 1 shows every second one |
| **Resolution** | **Auto** uses the resolution of the Composition panel. **Half** is much quicker and needs a quarter of the memory |
| **Full Screen** | Plays on the whole screen |
| **If caching, play cached frames** | On: if you stop while frames are prepared, it plays what is ready |
| **Move time to preview time** | On: after stopping, the current time stays where the preview was. Off: it goes back to where you started |

The round arrow beside **Shortcut** puts the settings of this shortcut back to what they were at first.

## When there is not enough memory

Each second of a composition with 1920 × 1080 and 30 frames per second needs about 250 MB. In 4K it is about 1 GB.

If the range does not fit, the corner says "RAM cache full". The preview still shows every frame. But those that did not fit are drawn again in each pass, so it can be slower than real time.

What helps, the best first:

1. Set **Resolution** in the Preview panel to **Half**.
2. Make the work area shorter, and set **Range** to **Work Area**.
3. Close other big programs, such as a browser with many tabs.
4. Choose `Edit > Preferences > Memory & CPU...` and make **RAM Reserved for Other Applications:** smaller.

To free the memory yourself, choose `Edit > Purge > All Memory`.

## Frames kept on the disk

Frames that took long to draw are also kept on the disk. They are still there after the next start. You do not see them in the Timeline: there is no blue line as in After Effects.

`Edit > Preferences > Disk...` holds the settings: how much space this may use, the folder, and **Empty Disk Cache...** if the disk gets full. A fast disk is the right place for it.

## Frames prepared while you pause

If you leave the mouse and the keyboard alone for 8 seconds, BetterEffects starts to prepare the frames around the current time. The green line grows by itself.

You can turn this off and on with `Composition > Preview > Cache Frames When Idle` (`Alt+Shift+I`). `Edit > Preferences > Previews...` says how long it waits, and which frames it prepares.

## While you drag something

When you drag a value or a layer, the picture can get coarse for a moment, so that it follows your hand. It gets sharp again when you pause or let go. This is only the view: nothing is lost.

The button **Fast Previews** in the bar below the picture says how it is done:

| Choice | Shortcut | What you see while you drag |
| --- | --- | --- |
| **Off (Final Quality)** | `Ctrl+Alt+1` | Always sharp, but it can lag behind |
| **Adaptive Resolution** | `Ctrl+Alt+2` | Coarser when needed. This is the normal choice |
| **Draft 3D** | `Ctrl+Alt+4` | 3D layers without lights, shadows and depth of field. You can add it to the other choices |
| **Wireframe** | `Ctrl+Alt+5` | Only the outlines of the layers |

To set how coarse it may get, choose `Edit > Preferences > Previews...` and move the slider **Prioritize:**.

## Save a preview as a movie

`Composition > Save Current Preview...` (`Ctrl+Num 0`) asks for a file name and writes the range of the preview at once, with the resolution of the preview. This is handy for sending a quick draft. For the finished movie, see [Export a movie](formats.md#export-a-movie).

## Large footage

- Movies from cameras and very large pictures are often slower than your own graphics. Work with a small copy and let the export use the original: see [Proxies](proxies.md).
- Picture sequences are read ahead, even when they are on a network drive. If the drive is slow, copy them to your own disk for the time you work on them.

## Values that slow everything down

Some effects accept very large numbers. With them, a single frame can take many seconds, especially in 4K. If BetterEffects gets very slow after you changed a value, undo it (`Ctrl+Z`) and use a smaller one.

| Effect | Slow with |
| --- | --- |
| Time Displacement | **Time Resolution [fps]** high on a large layer |
| Timewarp | **Enable Motion Blur** with several hundred **Shutter Samples** |
| Median, Median (Legacy), Dust & Scratches | **Radius** over 100 |
| Gaussian Blur, Fast Box Blur | **Blurriness** or **Blur Radius** of tens of thousands |
| Fractal Noise, Turbulent Noise, Turbulent Displace | **Complexity** far beyond the slider |
| Audio Waveform, Audio Spectrum | Tens of thousands of **Displayed Samples**, thousands of **Frequency bands** |
| Vegas | **Width** 100 with many **Segments** |
| Matte Choker | **Iterations** near 100 |
| CC Particle World | **Birth Rate** in the thousands |
| CC Rainfall, CC Snowfall, CC Drizzle | **Drops**, **Flakes** or **Drip Rate** far beyond the slider |
| CC Force Motion Blur, CC Wide Time | 100 samples or steps and more |
| Radio Waves, Fractal | **Render Quality** or **Oversample Factor** at the maximum |

## The graphics card stopped responding

With such a value the graphics driver can give up. BetterEffects then reconnects to the card and says: "The graphics card stopped responding. BAE reconnected to it; your project is unchanged and cached frames were dropped." Your work is still there. Make the last value smaller.

If the card does not come back, BetterEffects goes on with another one and says which. If the computer has no other card, the processor draws, provided that the package `vulkan-swrast` is installed. Then everything is much slower: save your project and start BetterEffects again, or restart the computer if that does not help.

If nothing else can draw, or the card is lost again and again, BetterEffects closes. It keeps a copy of what was not saved and offers it at the next start. If this happens often, update the graphics driver: see [Graphics drivers](linux.md#graphics-drivers).

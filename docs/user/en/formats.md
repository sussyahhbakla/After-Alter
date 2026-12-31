# Formats: movies, pictures, sound

This page tells you what to choose when you export, and which files BetterEffects can open.

Some movies need a helper program on Linux: see [BetterEffects on Linux](linux.md).

## Which format for what

| You want to | Choose |
| --- | --- |
| Send a movie, upload it, put it on a website | `H.264`. This is an `.mp4` file, and new exports start with it |
| The same in a smaller file | `H.265 (HEVC)`. It takes longer to write, and some older devices and browsers cannot play it |
| Go on with the movie in an editing program | `QuickTime` with the codec `Apple ProRes 422` or `Apple ProRes 422 HQ` |
| Lay it over another movie, with a transparent background | `QuickTime` with the codec `Apple ProRes 4444`. See [Transparent background](#transparent-background) |
| One picture per frame, with transparency | `PNG Sequence` |
| Go on in a 3D or compositing program | `OpenEXR Sequence` |
| Give it to a color grader | `DPX/Cineon Sequence`, or ProRes |
| Keep it without any loss | `QuickTime` with the codec `Animation`. The files get big |
| A short loop without sound | `Animated GIF` |
| Only the sound | `WAV` or `AIFF` |
| Only the frame you see | `Composition > Save Frame As > File...` (`Ctrl+Alt+S`) |
| The animation itself, for a website or an app | `File > Export > Lottie (.json)...` |

## Export a movie

1. Open the composition. Set the work area to the part you want: `B` sets its start, `N` its end.
2. Choose `Composition > Add to Render Queue` (`Ctrl+M`). The Render Queue panel opens with a new item in it.
3. Click the blue text after `Output Module:`. A window opens. Choose the format at `Format:`, and codec, bit rate or quality with `Format Options...`. Click `OK`.
4. Click the blue file name after `Output To:` and choose a folder and a name.
5. Click `Render`.

<!-- picture: the Render Queue panel with one item; Output Module, Output To and the Render button marked -->

When it is done, a message names the file. Its button `Show in Folder` opens the folder.

If you skip step 3, you get H.264 with 15 Mbps. If you skip step 4, the file goes to your Videos folder, into a folder with the name of the composition.

Good to know:

- You can go on working while it renders. The movie shows the composition as it was when you clicked `Render`.
- `Stop` or `Esc` ends the render.
- If the file is there already, BetterEffects asks before it writes over it.
- `Ctrl+M` adds the composition that is open. For several movies, open one after the other and add each. `Render` then works through the whole list.
- The `+` in the row of `Output Module:` adds a second output. So one render makes two files, for example H.264 for the web and ProRes for the archive.
- `Render Settings:` holds quality, size and length. `Best Settings` is right for the finished movie. To render more than the work area, click the blue text and set `Time Span:` to `Length of Comp`.

## H.264 and H.265

The quality depends on the bit rate: `Format Options...`, then `Target Bitrate [Mbps]:`.

- H.264: 15 is good for 1920 × 1080. Take 40 to 60 for 4K. Grain, confetti and fast movement need more.
- H.265 needs about half of that for the same picture.
- `VBR, 1 pass` is right for almost everything. Choose `CBR` only if somebody asks for it.
- H.265 with `Profile:` `Main 10` stores finer steps of color. This helps against stripes in skies and soft gradients.
- Neither of them can be transparent.
- An odd width or height loses its last column or row: 641 × 359 becomes 640 × 358.

These two formats stand twice in the program: in the `Format:` menu as `.mp4` files, and among the codecs of `QuickTime` as `.mov` files. Take the `.mp4` unless somebody wants a `.mov`.

## ProRes

ProRes is made for editing: every frame is stored whole, so the movie plays smoothly in editing programs and stays good when it is saved again. The files are much bigger than H.264.

1. Choose `QuickTime` at `Format:`. It starts with the codec `Animation`, which makes very big files.
2. So click `Format Options...` and choose a ProRes at `Video Codec:`.

| Codec | Good for | One minute of 1920 × 1080 at 30 fps |
| --- | --- | --- |
| `Apple ProRes 422 Proxy` | Small working copies | up to 0.3 GB |
| `Apple ProRes 422 LT` | Editing when the disk is small | up to 0.8 GB |
| `Apple ProRes 422` | Editing: the usual choice | up to 1.1 GB |
| `Apple ProRes 422 HQ` | Finished work, color grading | up to 1.7 GB |
| `Apple ProRes 4444` | Transparent background, and the cleanest edges between colors | up to 2.5 GB |
| `Apple ProRes 4444 XQ` | Heavy color grading | up to 3.8 GB |

Simple pictures need much less. 4K needs four times as much, and 60 frames per second twice as much. Transparency comes on top. The sound is stored uncompressed.

## Transparent background

1. Choose a format that can be transparent: `QuickTime` with `Apple ProRes 4444` for a movie, or `PNG Sequence`.
2. Set `Channels:` to `RGB + Alpha`.
3. Set `Color:` to `Straight (Unmatted)`.

Step 3 matters for ProRes. The file does not say how its soft edges are stored, and After Effects and BetterEffects both take it for straight. With `Premultiplied (Matted)` the soft edges come out too dark. For PNG and OpenEXR there is nothing to choose: PNG is always straight, OpenEXR always premultiplied.

These can be transparent: ProRes 4444 and 4444 XQ, Animation, PNG, TIFF, Targa, OpenEXR and Photoshop sequences, and Animated GIF. These cannot: H.264, H.265, the other kinds of ProRes, JPEG, DPX and Cineon.

## One picture per frame

A sequence is a folder full of numbered pictures: `Logo_0000.png`, `Logo_0001.png` and so on. If the computer stops in the middle, the finished pictures are not lost.

- The pictures count from the first frame of the composition. For another number, turn `Use Comp Frame Number` off and type one at `Starting #:`.
- To go on after a break, turn on `Skip existing files (allows multi-machine rendering)` in the render settings. Then only the missing pictures are made.
- `Depth:` says how fine the colors are. `Millions of Colors` is 8 bits per channel, `Trillions of Colors` is 16. `Floating Point` also keeps what is brighter than white. A `+` at the end means: with transparency.
- Pictures have no sound. Add a second output with `WAV`.

To save the frame you see, choose `Composition > Save Frame As > File...`. It comes into the Render Queue as a PNG; click `Render`. If the picture is too small, choose `Best Settings` with the arrow after `Render Settings:`.

## Animated GIF

- A GIF knows at most 255 colors in a frame. `Dither` in the format options hides the steps between them.
- It plays at up to 50 frames per second. A composition with 60 becomes a GIF with 30.
- `Plays (0 = forever):` says how often it runs.
- With `RGB + Alpha`, a point is either there or not. Soft edges turn hard.
- A GIF has no sound, and big ones get heavy. Keep it small: turn on `Resize` in the output window.

## Animation: no loss at all

The codec `Animation` in `QuickTime` keeps every point exactly, with 8 bits per channel and with transparency if you want it. Flat graphics stay small. Real footage gets huge: ten seconds can need gigabytes. Use it for short graphics and for programs that cannot read ProRes.

The templates `Lossless` and `Lossless with Alpha` in the menu at `Output Module:` set it for you.

## Sound

A movie takes the sound of the composition with it. `Audio Output Auto` means: no sound in the composition, no sound track in the file.

- `.mp4` files get AAC with 192 kbit/s.
- ProRes and Animation get uncompressed sound. New exports start with 48 kHz, 16 bit, stereo.
- For a sound that must start and end exactly, take `WAV` or `AIFF`.
- `AAC (M4A)` and `MP3` stand in the list, too. If they are gray, this version cannot write them on your computer.

## Size and part of the picture

Both are in the window of `Output Module:`.

- `Resize` makes the movie bigger or smaller. Type the width and height, or choose a size from the menu beside it.
- `Crop` cuts off the edges. `Use Region of Interest` takes the part you have marked in the Composition panel.

## Keep your settings

The arrow after `Output Module:` opens a menu with ready-made settings, for example `High Quality with Alpha` for ProRes 4444. `Make Template...` adds your own.

- `Edit > Templates > Output Module...` says which one new exports start with: `Movie Default:`.
- The arrow after `Output To:` does the same for names and folders. `Render Next to Project File` saves beside the project. Hold `Ctrl` while you choose, and new exports use it, too.

`High Quality with Alpha` sets `Premultiplied (Matted)`, as in After Effects. Change it to `Straight (Unmatted)`: see [Transparent background](#transparent-background).

## Files you can open

Choose `File > Import > File...` (`Ctrl+I`), double-click an empty place in the Project panel, or drag files from the file manager onto the Project panel.

| Kind | Files |
| --- | --- |
| Movies | `.mp4` `.mov` `.m4v` `.mkv` `.webm` `.avi` `.wmv` `.mxf` `.mts` `.m2ts` `.ts` `.mpg` `.vob` `.flv` `.3gp` `.dv` `.ogv` |
| Moving pictures | `.gif`, animated `.webp` |
| Pictures | `.png` `.jpg` `.webp` `.tif` `.bmp` `.tga` `.psd` `.psb` `.exr` `.hdr` `.dpx` `.cin` `.avif` `.heic` |
| Drawings | `.ai` and `.pdf` (see [Illustrator files](illustrator.md)), `.svg` |
| Sound | `.wav` `.aif` `.mp3` `.m4a` `.aac` `.flac` `.ogg` `.opus` `.wma` `.ac3` `.dts` `.ape` `.w64` `.caf` `.amr` |
| 3D models | `.glb` `.gltf` `.obj` `.fbx` |
| Data | `.json` `.csv` `.tsv` `.mgjson` |
| Projects and templates | `.aep` `.aepx` `.aet` `.mogrt` `.bae` `.baez` |

If you change a picture in another program and save it, BetterEffects takes in the new version when you come back to its window. Picture sequences do not reload by themselves: select one in the Project panel and choose `File > Reload Footage` (`Ctrl+Alt+L`).

## Numbered pictures

Pictures with numbers that follow each other, such as `shot_0001.png` and `shot_0002.png`, belong together as one movie.

- Choose one of them with `File > Import > File...`. The whole row comes in.
- Or drag their folder onto the Project panel.
- You want only this one picture? Drag the single file onto the Project panel.

They play at 30 frames per second at first. To change this for one of them, select it and choose `File > Interpret Footage > Main...` (`Ctrl+Alt+G`), `Assume this frame rate:`. For all new ones: `Edit > Preferences > Import...`, `Frames Per Second:`.

## Transparency of a file you open

Some pictures are transparent but do not say how their soft edges are stored. Then a window says `The item has an unlabeled alpha channel.` Click `Guess`, then `OK`.

Movies do not ask. They come in as straight unless the file says something else.

Do the edges look dark, or have a light seam? Select the item in the Project panel, choose `File > Interpret Footage > Main...` (`Ctrl+Alt+G`) and try the other kind: `Straight - Unmatted` or `Premultiplied - Matted With Color:`.

If the question annoys you, choose an answer for all files in `Edit > Preferences > Import...` at `Interpret Unlabeled Alpha As:`.

## SVG

An `.svg` file comes in as a composition with shape layers. You can change its paths, colors and gradients like your own.

Not everything in an SVG can be taken over. A window lists what was left out. Text is the most common case: turn it into paths first (in Inkscape: `Path > Object to Path`). A file over 2 MB is refused; it usually holds pictures or far too many points.

## A file does not open

| What you see | What helps |
| --- | --- |
| `This computer has no decoder for these files:` | The part that reads most movies is missing. See [BetterEffects on Linux](linux.md) |
| Photos straight from a camera (`.cr3`, `.nef`, `.arw`, `.dng`) | BetterEffects cannot read them. Save them as TIFF, PNG or JPEG in your photo program |
| Movies in a camera's raw format (R3D, BRAW, ARRIRAW, ProRes RAW) | Convert them to ProRes with the program of the camera's maker |
| An `.avif` or `.heic` picture is refused | Save it as PNG or JPEG in another program |
| Color bars instead of the picture | The file is not where it was. See [When something goes wrong](trouble.md) |
| The movie opens but plays slowly | Work with a small copy: see [Proxies](proxies.md) |

The timecode inside a movie is not read. Every movie starts at 0.

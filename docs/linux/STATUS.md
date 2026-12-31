# What works on CachyOS and what does not

State of 31 December 2026. How much of this was tried where:

- **Most of it** on a virtual screen, with software drawing in place of a graphics card.
- **Windows, file dialogs, keys, fonts, sound, log-out and the installer** also on a real Arch Linux with KDE Plasma 6.8 (CachyOS is made of the same
  parts), but again without a graphics card.
- **Nowhere yet:** a real graphics card and its driver, CachyOS itself, a pen, a real loudspeaker. The owner's computer shows those:
  [the first ten minutes](first-look.md) says what to try there.

## Works

| What | How it was checked |
| --- | --- |
| Opening After Effects projects (`.aep`) | 271 real projects open. 80 projects were drawn and compared with 143 pictures from After Effects itself: all match |
| `.aepx` (XML) and `.aet` (templates): open, save, "Save a Copy As XML" | 30 real files; the same project saved in both formats reads the same |
| Animation presets (`.ffx`) | 59 presets applied to a text and a solid layer, all without an error |
| Effects | 300 of After Effects' 303 are there. About a thousand pictures from After Effects are compared with every change. 74 effects match almost exactly, 145 differ (many too little to see) or are random, 81 were never compared |
| Menus | 488 of After Effects' menu commands do the same here, 7 do most of it (see below). 20 commands that open Adobe's services (Bridge, Media Encoder, Dynamic Link …) are grey |
| Keyboard | 569 of 622 After Effects shortcuts are marked as working in the program's own table, with the Windows keys. Seven more that the table calls missing were pressed and work: 1, 2, 3, 4, 5, 6 and Ctrl+T. KDE keeps a few for itself, and the program says once which: [the manual](../user/en/linux.md#shortcuts-that-kde-uses) lists them. All can be changed in Edit > Keyboard Shortcuts |
| Movies, pictures and sound from outside | 114 sample files (`.mp4`, `.mov`, `.mkv`, `.webm`, `.avi`, `.wmv`, `.mxf`, `.mts`, `.mp3`, `.wav` and others; H.264, HEVC, ProRes, DNxHR, CineForm, VP9, AV1 …) were compared with what `ffmpeg` makes of them. HEIC photos need the package `libheif`; the program says so |
| Sound | It comes out of the output chosen in KDE and follows it when that changes. Tried with PipeWire and PulseAudio, without a real loudspeaker |
| Export | H.264, HEVC, ProRes, Animation and AVI movies, animated GIF, picture sequences, and sound alone as WAV, AIFF, M4A or MP3: all 20 kinds were written, read back and compared |
| Projects from Windows or a Mac | Footage named as `D:\Clips\a.mov` or `/Volumes/Raid/a.mov` is looked for beside the project, on the disks and shares that are mounted here, and in the folders `Videos`, `Music` and so on. Upper and lower case do not have to match |
| Fonts | A font that is missing here is drawn with the most similar one, keeps its name, and is reported as missing. For Arial, Times New Roman, Courier New and Helvetica that one has the same widths, so that no line breaks elsewhere; for Calibri and Cambria, too, once the packages `ttf-carlito` and `ttf-caladea` are installed. A font you install is there two seconds later. Emoji are in colour |
| Windows and panels | Panels can be pulled out into windows of their own, also to a second screen, and put back. Sizes, places and scaling (100 % to 200 %) are kept |
| File dialogs | KDE's own, in front of the program, with a question before a file is replaced |
| Scripts | `.jsx`, `.jsxbin`, ScriptUI panels |
| Graphics memory | The program looks how much the card has left, and says so before it is full. Tried with pretended NVIDIA, AMD and Intel cards |
| A graphics driver that stops for a moment | The window comes back with everything in it, and the Render Queue goes on. Tried with pretended cards |
| Log-out, restart, shutdown | With unsaved work the program asks, and Cancel stops the log-out. Ended in any other way that it can notice (a signal, a crash of the desktop or of the graphics driver, "Log Out Anyway") it leaves a copy beside the project, and the next start offers it. With nothing unsaved the next start says nothing |
| English manual | [docs/user/en](../user/en/index.md), 22 pages, each checked against the code by two others. `F1` and the Help menu open it in your browser, also without the internet |

## Does not work yet

| What | What happens |
| --- | --- |
| After Effects plug-ins (`.aex`) | Not yet. Being built: a small Windows program loads them inside Wine, so that a plug-in that crashes cannot take the program with it |
| Extension panels (CEP, `.zxp`) | Not shown |
| Cineware, Mocha AE, mocha shape | These three effects are missing; a project that uses them opens, the effect does nothing and is kept when saving |
| Decoding and encoding movies on the graphics card | The processor does it |
| Some words of expressions | What came with After Effects 25 and 26 (`nextKey`, `layerByComment`, `replaceText`, newer text style settings …) ends in an error, and the property keeps its own value |
| The Tracker panel's own keys (arrow keys, Alt+[ and Alt+]) | They do nothing; the panel itself works with the mouse |
| HDR preview | Not through XWayland, which the program uses because panels in windows of their own need it |
| Other missing fonts (Verdana, Georgia, Segoe UI, Impact, Comic Sans, Montserrat …) | Drawn with one that is only similar: lines may break elsewhere. Copy the real ones into `~/.local/share/fonts` |
| Pasting a picture that was copied in another program | Nothing is pasted. Save it as a file and drag that into the timeline |

## Missing in the original, too

BetterEffects does not have these on any system yet: Layer > New > Content-Aware Fill Layer (the Content-Aware Fill panel is there), Align Video to Data, the
two film looks in View > Simulate Output, and the script console (Ctrl+F12). Track Mask has no face tracking.

What else was found and is being repaired: [audit/](audit/README.md), and 44 smaller and larger faults of the original that turned up while the manual was
written: [audit/manual-faults.md](audit/manual-faults.md). The worst: named versions of an After Effects project are gone after closing it (the project itself is safe).

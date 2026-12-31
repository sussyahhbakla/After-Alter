# What works on CachyOS and what does not

State of 31 December 2026. Being worked on: this page changes with every step. Everything here was tried on a computer **without a graphics
card and without a real CachyOS desktop** (a virtual screen, KDE's window manager in a window of its own, software drawing). What a real card,
a real Plasma session, a pen or a loudspeaker does is still to be seen on the owner's computer.

## Works

| What | How it was checked |
| --- | --- |
| Opening After Effects projects (`.aep`) | 271 real projects open. 80 projects were drawn and compared with 143 pictures from After Effects itself: all match |
| `.aepx` (XML) and `.aet` (templates): open, save, "Save a Copy As XML" | 30 real files; the same project saved in both formats reads the same |
| Animation presets (`.ffx`) | 59 presets applied to a text and a solid layer, all without an error |
| Effects | 299 of After Effects' 303 are there. About a thousand pictures from After Effects are compared with every change. 74 effects match almost exactly, 145 differ (many too little to see) or are random, 80 were never compared |
| Menus | 488 of After Effects' menu commands do the same here, 7 do most of it (see below). 20 commands that open Adobe's services (Bridge, Media Encoder, Dynamic Link …) are grey |
| Keyboard | 569 of 622 After Effects shortcuts are marked as working in the program's own table, with the Windows keys. Seven more that the table calls missing were pressed and work: 1, 2, 3, 4, 5, 6 and Ctrl+T. All can be changed in Edit > Keyboard Shortcuts |
| Export | H.264, HEVC and ProRes movies, picture sequences |
| Scripts | `.jsx`, `.jsxbin`, ScriptUI panels |
| Log-out, restart, shutdown | On a real KDE Plasma 6.8 (without a graphics card): with unsaved work the program asks, and Cancel stops the log-out. Ended in any other way that it can notice (a signal, a crash of the desktop or of the graphics driver, "Log Out Anyway") it leaves a copy beside the project, and the next start offers it. With nothing unsaved the next start says nothing |
| English manual | 21 pages, [docs/user/en](../user/en/index.md), each checked against the code by two others. They describe the program with the parts that are being built now. The program does not open them yet: F1 still leads to the original's Chinese pages |

## Does not work yet

| What | What happens |
| --- | --- |
| After Effects plug-ins (`.aex`) | Not yet. Being built: a small Windows program loads them inside Wine, so that a plug-in that crashes cannot take the program with it |
| Extension panels (CEP, `.zxp`) | Not shown |
| Cineware, Mocha AE, mocha shape, Camera-Shake Deblur | These four effects are missing; a project that uses them opens, the effect does nothing and is kept when saving |
| Decoding and encoding movies on the graphics card | The processor does it |
| Some words of expressions | What came with After Effects 25 and 26 (`nextKey`, `layerByComment`, `replaceText`, newer text style settings …) ends in an error, and the property keeps its own value |
| The Tracker panel's own keys (arrow keys, Alt+[ and Alt+]) | They do nothing; the panel itself works with the mouse |

## Missing in the original, too

BetterEffects does not have these on any system yet: Layer > New > Content-Aware Fill Layer (the Content-Aware Fill panel is there), Align Video to Data, the
two film looks in View > Simulate Output, and the script console (Ctrl+F12). Track Mask has no face tracking.

What else was found and is being repaired: [audit/](audit/README.md), and 44 smaller and larger faults of the original that turned up while the manual was
written: [audit/manual-faults.md](audit/manual-faults.md). The worst: named versions of an After Effects project are gone after closing it (the project itself is safe).

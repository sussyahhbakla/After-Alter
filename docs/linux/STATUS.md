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
| Keyboard | 569 of 622 After Effects shortcuts work like in After Effects, with the Windows keys. All can be changed in Edit > Keyboard Shortcuts |
| Export | H.264, HEVC and ProRes movies, picture sequences |
| Scripts | `.jsx`, `.jsxbin`, ScriptUI panels |

## Does not work yet

| What | What happens |
| --- | --- |
| After Effects plug-ins (`.aex`) | Not started on Linux |
| Extension panels (CEP, `.zxp`) | Not shown |
| Cineware, Mocha AE, mocha shape, Camera-Shake Deblur | These four effects are missing; a project that uses them opens, the effect does nothing and is kept when saving |
| Decoding and encoding movies on the graphics card | The processor does it |

What else was found and is being repaired: [audit/](audit/README.md).

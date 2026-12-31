# After Alter: design

Status: approved in conversation ("I give you permission to do anything. So I just want you to get this done").

## What it is for

One person wants to use After Effects work on Linux: open their projects (`.aep`), apply their animation presets
(`.ffx`), use their plug-ins (`.aex`), and have the built-in effects they know. The computer runs **CachyOS** (Arch
based, KDE Plasma on Wayland). The repository is private and the program is for personal use.

## Goals

1. Open `.aep` and `.aepx` projects from any recent After Effects version, show them correctly, change them, and save
   files that After Effects opens again.
2. Apply `.ffx` presets with everything in them: effects, keyframes, expressions, text animators, shapes, transforms.
3. Every built-in effect present under its own name with its own settings, each with a working implementation where
   that is realistic.
4. Load real `.aex` plug-ins through Wine and use them like built-in effects.
5. An interface an After Effects user recognises: same panels, same words, same shortcuts.
6. Export H.264, ProRes, image sequences and audio.
7. An honest, generated list of what works, what is close and what does not.

## Not goals

* Pixel-identical output. Adobe's renderers are not public; the aim is "looks the same".
* Adobe's machine-learning features (Roto Brush, Content-Aware Fill), Dynamic Link, Team Projects, cloud libraries.
* Plug-ins that need a GPU API Wine cannot provide, or licensing that refuses to run there.
* Windows and macOS builds.

## What would make it a failure even if it technically works

* Silently wrong pictures: anything unsupported has to be visible to the user.
* Damaging a project on save. Whatever is not understood is written back unchanged.
* An interface that freezes while a frame renders, or loses work in a crash.

## Approaches considered

| | How | For | Against |
| --- | --- | --- | --- |
| **A. Native C++20 engine with a Qt 6 interface** (chosen) | One process; engine as a library, a command line tool and a desktop app on top; plug-ins in a separate Windows process under Wine | Fast enough for per-pixel work on a CPU, native look on Plasma, the plug-in ABI is C, FFmpeg/FreeType/HarfBuzz are C | More code than scripting languages, memory safety is on us |
| B. Web technology (Electron, WebGPU) | JavaScript interface, shaders for effects | Quick interface work, GPU by default | Plug-ins want CPU buffers in exact formats; 8/16/32-bit accuracy and long simulations are awkward; large footprint |
| C. Build on an existing editor (Blender, Natron, Friction, Olive) | Add an `.aep` importer and effects | Much exists already | None shares After Effects' model (layer-local effects, collapse, text animators, expression semantics); every mismatch would become a wrong picture |
| D. Run After Effects itself under Wine | No reimplementation | Exact | Does not run reliably, and needs a subscription |

The user left the choice of technology open. A was picked because compatibility is decided in the engine and in the
plug-in ABI, and both favour native code.

## Architecture

```
            after-alter (Qt 6)          aalter (command line)
                     \                    /
  +------------------ engine library ----------------------+
  | model    project snapshots, property tree, keyframes   |
  | aep      .aep / .aepx / .ffx reading and writing        |
  | expr     JavaScript with After Effects' objects         |
  | render   compositing, 3D, masks, styles, caching        |
  | shape, text   vector drawings                           |
  | fx       effect registry and ~330 effects               |
  | media    footage, audio, export (FFmpeg)                |
  | plughost  finds plug-ins, talks to the Windows host     |
  +--------------------------|-----------------------------+
                             | shared memory + pipe
                     aexhost.exe under Wine  -- loads .aex
```

### Immutable projects

A `Project` is a value whose items and layers are shared and never modified in place. An edit copies what it touches
and produces a new `Project`. Undo is a list of old projects; a render keeps using its own while the user continues;
"did this change?" is a pointer comparison. The interface therefore stores ids, never pointers.

### One property tree

Everything animatable lives in a tree addressed by After Effects match names, exactly as in the files. Loader, renderer,
expressions, presets and interface all speak the same names. Names, defaults, ranges and menus come from data files
(`data/schema.json`, `data/effects/*.json`), not from code.

### Lossless saving

Each node remembers the file chunk it came from. When saving, a chunk whose decoded meaning still equals the model is
written back byte for byte; only what changed is encoded again. Unknown chunks survive.

### Pixels

32-bit float RGBA throughout. Straight alpha between effects, because that is After Effects' contract with effects and
plug-ins; premultiplied inside anything that mixes neighbours. 8 and 16-bit projects clamp to 0..1 after every step and
hand plug-ins buffers of that depth. The CPU does the rendering, spread over all cores, with content-keyed caches for
layers and effect results. A GPU path can be added later behind the same functions.

### Effects

An effect is a function from an image and a context (parameters, time, other layers, masks, camera) to an image. It
registers itself with a match name, an honest status (`Full`, `Close`, `Partial`, `Stub`) and a note. The status drives
the badges in the interface and `docs/STATUS.md`.

### Plug-ins

`aexhost.exe` implements the After Effects plug-in API (structures, callbacks and suites) in a small Windows program
run by Wine. Each frame's pixels go through shared memory. A crashing plug-in kills its host, not the editor. A plug-in
appears as a normal effect; one that is missing keeps its settings and shows as missing.

### Expressions

QuickJS-NG with After Effects' global functions and object model. Projects set to the legacy engine get the
differences that matter (array arithmetic works in both).

## Checking that it is right

* Keyframe maths against reference values measured in After Effects (`tests/data`).
* 80 small projects with frames rendered by After Effects (`tools/corpus.py`).
* The project reader against an independent reader over every sample project available; saved projects are read back
  by that reader too.
* 152 real plug-ins from an MIT-licensed collection for the plug-in host.
* The interface is driven under a virtual display and looked at.
* The package is built and started in a real CachyOS system image.

## Left to the builder

Names of files and classes, algorithms where After Effects' own are unknown, the look of details, the order of work.

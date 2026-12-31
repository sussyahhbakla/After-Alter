# Working on After Alter

## Layout

`src/<module>` as in the design document (`docs/superpowers/specs`). Headers in `src/*/` are the contracts between
modules; read the header of anything you call, it documents units and spaces. The engine is an object library; new
`.cpp` files are picked up by the build on their own.

## Style

* C++20, compiled by GCC 13 to 16 and Clang 18+. No compiler extensions, no exceptions across module borders except
  where a header says so, no `using namespace` in headers.
* Two spaces, 120 columns, `.clang-format` in the root. Types `CamelCase`, functions and variables `camelCase`,
  constants `kName`, private members end in `_`.
* Write for the next reader: plain names, small functions, comments that say *why* or state a fact about After
  Effects, never what the next line does. No commented-out code, no TODO without an explanation of what is missing.
* Prefer the helpers in `src/core` (images, blurs, paths, rasteriser, noise, colour, parallel loops) to new ones. If a
  helper is missing and two effects would need it, add it to the file where it belongs.
* System libraries are limited to the ones already linked (zlib, FFmpeg, FreeType, HarfBuzz, Fontconfig, Qt for the
  app). Code must compile with FFmpeg 6.1 to 8.x and Qt 6.4 to 6.12.
* User-visible text is plain English in After Effects' own vocabulary, sentence case for messages.

## Rules that keep pictures right

* Images are straight alpha unless `premul` is set. Premultiply before mixing neighbouring pixels.
* `ox, oy` is where an image sits. Never assume 0.
* Everything renders at reduced resolution too: multiply distances by `scale`. A half-size render must look like the
  full one, scaled down.
* Rendering is deterministic: no clocks, no `rand()`, no dependence on thread count.
* Never crash on odd input: empty images, zero sizes, NaN, huge values, missing layers. Loops and allocations that
  depend on parameters need sane limits.
* Do not clamp to 0..1 inside effects unless the effect itself does so in After Effects at 32 bits.

## Tests

`tests/test_<area>.cpp`, doctest, one process, whole suite in well under a minute. Test behaviour that would be wrong
if the code were wrong: known pixel values, invariants (energy, symmetry, identity settings leave the picture
untouched), files round-tripping. `tools/corpus.py` compares with frames from After Effects.

## Honesty

An effect's status and note are shown to the user. `Full` means the maths is known and matches; `Close` means every
option works; `Partial` means something is ignored or clearly different, and the note says what. Never report success
for something that did nothing.

## Licences

Code may be ported from MIT, BSD, Boost, Apache-2.0, ISC and zlib-licensed sources with an entry in `THIRD_PARTY.md`.
From GPL, AGPL, LGPL, noncommercial or unlicensed sources take facts only (formats, constants, behaviour), never code.

## Commits

Small, one subject each, imperative subject line up to 72 characters, body only when the reason is not obvious.

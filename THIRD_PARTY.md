# Third-party work in After Alter

After Alter is an independent program. It contains no Adobe code, and "After Effects" is Adobe's trademark.

## Code compiled into the program

| What | Where | Licence |
| --- | --- | --- |
| [QuickJS-NG](https://github.com/quickjs-ng/quickjs) 0.19.0, the JavaScript engine behind expressions | `third_party/quickjs` | MIT |
| [Clipper2](https://github.com/AngusJohnson/Clipper2) 2.0.1 by Angus Johnson, polygon clipping | `third_party/clipper2` | Boost 1.0 |
| [doctest](https://github.com/doctest/doctest), tests only | `third_party/doctest` | MIT |

Local changes to these are listed in `third_party/README.md`.

## Ported or generated from other projects

| What | Source | Licence |
| --- | --- | --- |
| Keyframe maths, `src/model/interpolate.cpp` | [py-aep](https://github.com/forticheprod/py-aep), `resolvers/interpolation.py` | MIT |
| Property names, `src/model/names_table.inc` | py-aep, `data/match_names.py` | MIT |
| Layer property tables, `data/schema.json` | py-aep, `synthesis/property.py` | MIT |
| Effect parameter tables, `data/effects/adobe.json` | py-aep, `data/effects/*.sspc` | MIT |
| Effect categories | [After Effects Scripting Guide](https://github.com/docsforadobe/after-effects-scripting-guide) | see its repository |
| Reference values in `tests/data` | computed with py-aep | MIT |

py-aep is Copyright (c) its authors. The MIT licence text:

> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
> documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
> rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
> permit persons to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
> Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
> WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
> COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
> OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Test files

| What | Where | Licence |
| --- | --- | --- |
| [LottieFiles test-files](https://github.com/LottieFiles/test-files): small After Effects projects with frames rendered by After Effects | `tests/corpus/lottiefiles` | MIT |

## Libraries used from the system

Qt 6 (LGPL), FFmpeg (LGPL or GPL, as packaged), FreeType, HarfBuzz, Fontconfig, zlib, and Wine for After Effects
plug-ins (run as a separate program).

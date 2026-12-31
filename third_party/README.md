# Third-party code in this folder

| Folder | What | Version | Licence |
|---|---|---|---|
| `quickjs/` | QuickJS-NG JavaScript engine, runs expressions | v0.19.0 | MIT |
| `clipper2/` | Polygon clipping, used by Merge Paths and Offset Paths | 2.0.1 (4be4655) | Boost 1.0 |
| `doctest/` | Test framework, not part of the app | upstream master | MIT |

## Changes made to QuickJS

None yet.

## Changes made to Clipper2

None. Only the headers and `clipper.engine.cpp` are here; offsetting, rectangle clipping and triangulation are declared
in the headers but not built. It is compiled with `USINGZ`, so points carry a third number.

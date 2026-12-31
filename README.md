# After Alter

An After Effects-compatible motion graphics and compositing program for Linux, made for CachyOS.

It opens After Effects projects (`.aep`, `.aepx`), applies animation presets (`.ffx`), has its own versions of the
built-in effects under their own names, and runs real `.aex` plug-ins through Wine.

**Work in progress.** `docs/STATUS.md` will list exactly what works and what does not.

## Install on CachyOS or Arch

Coming with the package.

## Build from source

```bash
sudo pacman -S --needed base-devel cmake ninja pkgconf qt6-base qt6-multimedia qt6-svg ffmpeg freetype2 harfbuzz fontconfig zlib mingw-w64-gcc wine
```

```bash
cmake -B build -G Ninja && ninja -C build
```

`build/src/app/after-alter` is the program and `build/aalter` renders projects from the command line. Without
MinGW-w64 and Wine everything except After Effects plug-ins works.

## Finding your way around

* `docs/superpowers/specs` why it is built this way
* `docs/dev/CONVENTIONS.md` how the code is organised and tested
* `docs/dev/AFTER_EFFECTS_FACTS.md` what is known about After Effects' behaviour
* `THIRD_PARTY.md` other people's work in here

After Alter is not made or endorsed by Adobe. After Effects is a trademark of Adobe.

# After Effects plug-ins (`.aex`) on Linux: how it works

A `.aex` is a library for Windows. BAE never loads one itself: on every system a small program of its own, the
*runner* (`bae-aex-runner`), loads one plug-in file and speaks with BAE. `docs/spec/aex-compat.md` (Chinese) describes
that. On Linux the runner is the one for Windows, and Wine runs it. This page has what is different on Linux.

## Who starts what

```
bae (Linux) ── wine bae-aex-runner.exe        one per plug-in file (and more to render ahead)
                 │ stdin: a socket pair       requests, JSON with a length before it
                 │ stdout: a pipe             replies
                 │ stderr: a pipe             the runner's log, and how it crashed
                 └ frame memory               both map the same file in /dev/shm, which has no name any more
wineserver -p60                               one per Wine folder, ends a minute after the last program
```

1. `bae_aex::load_installed` looks for plug-in files on a thread. Without any, nothing of Wine is touched.
2. The first runner needs a Wine (`bae_wine::Wine::find`) and a folder for it, a *prefix* (`bae_wine::Prefix`). BAE's own
   is made then, in the background, in ten to twenty seconds.
3. `bae_aex_host::wine::command` puts the command together: the program, the environment, the folder. `wine` replaces
   itself with the program, so the child process BAE has *is* the runner: `kill`, `/proc/<pid>` (memory, processor time)
   work as for any other.
4. The runner's first line on stderr is `bae-aex-runner: runs in Wine 9.0`. BAE waits for it before it asks for anything
   (`Said::wait`, up to three minutes: after an update Wine puts its folder in order first). What goes wrong until then is
   Wine's fault and is said so; time limits for the plug-in begin after it.
5. The runner ends when BAE does, however BAE ends: a thread of it reads the input and passes it on to the rest
   (`ends_with_input`). When there is no more, the plug-in gets ten seconds, also in a window or in an endless loop.

Which code: `crates/bae-wine` (Wine, prefixes; nothing of plug-ins in it), `crates/bae-aex-host/src/wine.rs` (the host's
side), `crates/bae-aex-runner/src/wine.rs` (the runner's), `crates/bae-ipc/src/in_wine.rs` (names of files). The rest is
the code of the other systems.

## Which Wine, which folder

- Wine: `BAE_WINE`, `wine` in the PATH, `/opt/wine-cachyos/bin/wine`. None: every plug-in file fails with one and the same
  reason, which is one line in the window with what to do (`plugin_failures.rs`), and only where there are such files.
- BAE's own prefix is `wine` in its data folder (`~/.local/share/bae/wine`), or `BAE_WINEPREFIX`. It is made under another
  name and gets its own when it is complete, with a lock beside it for two BAEs at once.
- After an update of Wine BAE has its own prefix put in order before the first runner, without windows (`put_in_order`; the
  file `.in-order-for-bae` in it notes for which Wine that was). Left to itself Wine does it when the next program starts, and
  every plug-in waits until the user has answered whether to download Mono. In the user's prefixes it still asks.
- A plug-in inside another prefix (`…/drive_c/…`, as an installer started in the file manager leaves it) runs in *that*
  one, since its licence and settings are there. BAE makes, repairs or changes nothing in it. Prefixes of 32 bits and
  Steam's are not used: a plug-in from there runs in BAE's own.
- No program in Wine gets into the desktop's menus or changes what opens which file (`winemenubuilder.exe`), and no
  debugger opens after a crash (`winedbg.exe`). In BAE's own prefix the Windows desktop is not the user's.

## Folders that are searched

BAE's own first (`~/.local/share/bae/Plug-ins`, made at start), then in BAE's prefix and in `~/.wine` (or `WINEPREFIX`):
`C:\Program Files\Adobe\Adobe After Effects <year>\Support Files\Plug-ins` and `C:\Program Files\Adobe\Common\Plug-ins\7.0\MediaCore`,
in any spelling of capitals; those of Preferences ▸ Plug-in & Script Folders; `BAE_AEX_PLUGIN_PATH`.

## Names of files

Plug-ins see Windows' names, BAE sees Linux'. They are translated in one place, where the runner reads and writes messages
(`paths::of_request`, `paths::of_question`), by Wine itself: it knows that `…/wine/drive_c/x` is `C:\x` and all else `Z:\…`.
What BAE sent comes back letter for letter. New messages with a file in them have to be added to `paths.rs`. Scripts the
runner writes for BAE name files with `idle::file`; a script a *plug-in* brings, with `File("C:\\…")` in it, is not translated.

## Memory of a frame

`Shm` makes a file in `/dev/shm` and removes its name at once. The runner opens `/proc/<pid of BAE>/fd/<n>` through Wine
(`\\?\unix\proc\…`) and maps it: the same pages, nothing copied, nothing left behind whoever crashes.

The graphics card does not use it itself, as Metal and Direct3D 12 do: `FrameBuffers::Staged` copies a frame from the card
into it and back. Viewer, playback and thumbnails share a plug-in's runner, so a frame has the memory only as long as it
holds the runner (`Plugin::with_served_input`): after that the next one writes there, or it is unmapped for larger memory.

## Environment variables

| Variable | |
| --- | --- |
| `BAE_WINE`, `BAE_WINEPREFIX` | another Wine, another folder for it (it is BAE's own then) |
| `BAE_AEX_PLUGIN_PATH`, `BAE_AEX_ONLY_PLUGIN_PATH=1` | more folders with plug-ins; only those |
| `BAE_AEX_RUNNER` | another runner. A `.exe` runs in Wine, anything else as it is |
| `WINEDEBUG` | what Wine says, else nothing (`-all`). It goes into BAE's log |
| `BAE_AEX_DRIVES` | set by BAE for the runner: that BAE is a program of Linux, and where the drives are |

`TMPDIR`, `LD_LIBRARY_PATH` and `WINEARCH` are taken away: Wine 9 crashes with the first.

## Looking for a fault

```sh
tools/linux/build_runner.sh [--release] [--samples]       # the runner beside BAE; and the test plug-ins
export WINEPREFIX=~/.local/share/bae/wine WINEDEBUG=-all
wine target/debug/bae-aex-runner.exe describe X.aex       # what it is, without BAE
wine target/debug/bae-aex-runner.exe try X.aex            # and draws at each depth
BAE_WINEPREFIX=/tmp/w tools/linux/aex_check.py FOLDER --sheet all.png    # a folder's plug-ins in BAE: table, pictures
bae --log 'warn,bae_aex=debug,bae_aex::timing=debug'      # what BAE does with it, and how long that takes
wineserver -k                                             # ends all that runs in that prefix
cargo test -p bae -p bae-aex --test wine                  # BAE with its own plug-ins in Wine
```

The tests in Wine say `skipped, nothing runs in Wine here: …` and do nothing where Wine or the runner is missing, or where
the runner is older than its sources. Code that only the runner has is tested in Wine itself:
`CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu -p bae-ipc`. The same with
`-p bae-aex-runner --lib` passes but for three tests of what is not there: Direct3D 12, the code page 54936 (Wine has none),
OpenGL without a display.

## What it costs

Measured on four cores without a graphics card, with 152 free plug-ins and Wine 11.23. A runner starts in 0.1 to 0.2 s
while Wine's server is there, and takes 8 MB. Reading all files the first time takes 10 s; later `aex-plugins.json` in BAE's
cache has what they said. A frame of 480x270 is 3 ms in the plug-in (median, 90 % below 13 ms) with the release runner, twice
that with the debug one. The pictures are the same with Wine 9.

## What Wine does otherwise than one thinks

- An exit status has 8 bits here: a crash is told by the runner's last line, not by its status.
- The first program in a prefix starts Wine's server and its services, 0.5 to 1 s; with a server there it is 0.02 s. Hence
  `wineserver -p60` before each start in BAE's own prefix.
- The services inherit the stderr of the program that started them: it stays open about a second after the runner has gone.
  Never wait for its end. stdout ends with the runner.
- Whether an input from Linux has ended is only told by reading it: `PeekNamedPipe` fails on it all the time.
- It maps a part of a program only if that begins at a whole page of the file, and else reads it into every process anew.
  So the runner is linked with pages of 4096 bytes in its file: 8 MB for each more runner instead of 36.
- Of a file whose folder is not there (a clip on a disk that is away) Wine 9 says the name for Windows, Wine 11 says none;
  the other way round Wine 11 begins with two slashes. `bae-ipc/src/in_wine.rs` makes both alike. So try new code with both.
- `ucrtbase.dll` is loaded before the runner begins and has the original stdout: see `gnu::redirect` in `bae-ipc`.
- Without a display no window can be made and there is no OpenGL; and a prefix whose first program had none gives later
  ones none either, as long as its server runs.
- A desktop of its own (`CreateDesktop`) does not hide windows as on Windows: in Wine 9 they are on the screen all the same.
- `TMPDIR`, killed servers: a `kill -9` for `wineserver` leaves `services.exe` and others behind. `wineserver -k` does not.

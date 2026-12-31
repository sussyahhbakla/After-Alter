# Test bed: BAE on Arch Linux with KDE Plasma 6

`plasma.sh` starts a real Arch system (its own systemd, a normal user `tester`, a full Plasma session on Wayland with XWayland) on a screen that exists only in memory, and works it like a user does. `plasma.sh` without a word prints all commands.

```sh
export STATE=/home/user/tmp/<yours>/plasma          # one folder per session, two sessions do not see each other
export BAE=/home/user/tmp/bae-release               # the program to try; TREE=<checkout> gives its menu entry and icon
P=/home/user/tools/plasma/plasma.sh

$P start --size 1920x1080 --scale 1.5 --fresh       # waits for a place of window-slot, then about 10 s
$P no-hdr                                           # before the first native start of BAE, see below
$P put some.aep movie.mp4 Documents                 # files into the user's home
$P run bae /home/tester/Documents/some.aep          # native Wayland        (run --x11 bae ... : through XWayland)
$P windows; $P shot /tmp/a.png; $P log              # what KWin knows, a picture, what BAE said
$P stop
```

## What you must know

- **BAE's native window is black here until `no-hdr`.** With "HDR previews" on (the default) BAE hands KWin half-float pictures without alpha, and KWin draws that one format black when it has no graphics card. This is the bed's fault and says nothing about real computers. Through XWayland the window is right either way.
- **Places are pixels of the picture**, at every scale: what you read off a `shot` or in `windows` is what `click` and `drag` want.
- **Scale:** only `start --scale` and `plasma.sh scale 1.25`. System Settings and `kscreen-doctor` say "applied" and do nothing here, and `kscreen-doctor -o` always says 1. The true one: `plasma.sh sh /opt/testbed/windows.py --scale`. Take a size the scale divides evenly (1920x1080 for 1.25, 1.5 and 2).
- **`type` knows what is on a US keyboard.** For anything else: `printf %s 'Grüße' | plasma.sh sh wl-copy`, then `key ctrl+v`.
- **Drops from Dolphin:** `drag` from the file to the target is enough. For a picture in the middle: `move`, `press`, some `move`s, `shot`, `release`.
- **Log-out:** the start menu, or `sh qdbus6 org.kde.Shutdown /Shutdown org.kde.Shutdown.logout`. Kate with unsaved text is asked and asks back, so the way of a well-behaved program can be compared. `login` brings the desktop back with the programs that were open. `log session` has the journal, also after `stop` (`logs/session.txt`).
- **Sound:** a silent device `loudspeaker`. What was played: `sh parec -d loudspeaker.monitor --file-format=wav /home/tester/heard.wav`.
- **Start BAE as from the menu:** `key super`, `type`, `key Return`; or `sh gtk-launch io.github.felixdad.bae`. `run` gives it the same surroundings and keeps its messages for `log`.
- `run` counts as "a program with a window": the session holds one of the two places from `start` to `stop`. `--no-slot` takes none and refuses to run BAE. **Always `stop`.**
- The user's home stays in `$STATE/home` until `start --fresh`, everything else of the system is new at each start. `root pacman -U file.pkg.tar.zst` works for a package, there is no network.

## What differs from the owner's computer

LIMITS

## How it is put together

BUILD

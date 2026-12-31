# Test bed: BAE on Arch Linux with KDE Plasma 6

`plasma.sh` starts a real Arch system (its own systemd, a normal user `tester`, a full Plasma session on Wayland with XWayland) on a screen that exists only in memory, and works it like a user does. `plasma.sh` without a word prints all commands.

```sh
export STATE=/home/user/tmp/<yours>/plasma       # one folder per session; two sessions do not see each other
export BAE=/home/user/tmp/bae-release            # the program to try; TREE=<checkout> gives its menu entry and icon
P=/home/user/tools/plasma/plasma.sh

$P start --size 1920x1080 --scale 1.5 --fresh    # waits for a place of window-slot, then takes about 12 s
$P no-hdr                                        # before BAE is started natively, see below
$P put some.aep movie.mp4 Documents              # files into the user's home, which has the usual folders
$P run bae /home/tester/Documents/some.aep       # native Wayland;  run --x11 bae ...  goes through XWayland
$P windows; $P shot a.png; $P log                # what KWin knows, a picture, what BAE said
$P stop
```

## What you must know

- **BAE's native window is black here until `no-hdr`.** With "HDR previews" on (the default) BAE hands KWin half-float pictures without alpha, and KWin without a graphics card draws that one format black. It is this bed's fault and says nothing about real computers. Through XWayland the window is right either way.
- **The session holds one of the places of window-slot from `start` to `stop`: always `stop`.** There are three, the third only while 6 GB of memory are free. When none is free, `start` waits, for half an hour at most. `--no-slot --bare` takes none, for looking at Plasma alone; BAE is refused there.
- **Places are pixels of the picture** at every scale: what you read off a `shot` or in `windows` is what `click` and `drag` want.
- **Scale:** `start --scale` or, while it runs, `plasma.sh scale 1.25`. `kscreen-doctor` changes nothing here, does not complain about it either, and always says 1; the true one is `sh /opt/testbed/windows.py --scale`. System Settings has no page for screens in this image. Use a size that the scale divides evenly (1920x1080 for 1.25, 1.5 and 2). `Xft.dpi` is set by Plasma itself.
- **BAE draws slowly** (software Vulkan): wait a second or two before a `shot`. After `--fresh` it first asks for a performance level. Some projects from an `.aep` count as changed at once, then closing asks about it (`eyes.aep` below does not). While one BAE is open, a second `run bae` (also `--x11`) hands over to it and ends: close the first one.
- **Text:** `type` knows what a US keyboard has. The rest: `printf %s 'Grüße' | $P sh wl-copy`, then `$P key ctrl+v`.
- **Drops from Dolphin:** one `drag` from the file to the target. For a picture in the middle: `move`, `press`, a few `move`s, `shot`, `release`.
- **Alt+Tab:** `down alt`, `key Tab`, `shot`, `up alt`. Icons and names are there, the small previews are not.
- **From the menu:** `key super`, `type bae`, `key Return`. BAE's messages are then in `log session -t bae`.
- **Log-out:** the start menu, or `sh qdbus6 org.kde.Shutdown /Shutdown org.kde.Shutdown.logout`. Kate with unsaved text is asked, asks back, and the log-out waits: that is the way of a well-behaved program. `login` brings the desktop back, with the programs that were open. The journal is in `log session`, after `stop` in `$STATE/logs/session.txt`.
- **Sound:** a silent loudspeaker. What was played: `sh timeout 9 parec -d loudspeaker.monitor --file-format=wav /home/tester/heard.wav`, the file is then `$STATE/home/heard.wav`.
- **A finished package:** `start --bare` (with a place), `put bae.pkg.tar.zst Documents`, `root pacman -U --noconfirm --assume-installed kdialog=26.12 /home/tester/Documents/bae.pkg.tar.zst` (the image has no kdialog). The system itself is new at every start; only the home stays, until `start --fresh`.
- The checkout (`TREE`) can be read inside under its own path. There is no network.

## What BAE does here

`/home/user/port/audit/plasma6.md` says it point by point, natively and through XWayland, with pictures. Its section 6 is for whoever checks a package: places to click, short words for the shell (`/home/user/tmp/plasma/files/do.sh`), small helper programs, a project to open (`eyes.aep`) and the traps. Three things that are the bed's and not BAE's:

- "1 plug-in could not be loaded": only the program itself lies in `/usr/lib/bae` here, not its runner for plug-ins.
- A played tone has gaps while the picture comes late, and here it often does: BAE holds the sound for it on purpose. With only the sound previewed there are none.
- A BAE that is suddenly gone with exit code 137 was ended by the kernel, because the whole machine ran out of memory (`dmesg | tail`).

A crashed program leaves no dump of its memory (`bed/etc/systemd/*.conf.d/bed.conf`): the kernel here would write it as a file `core` of up to 1 GB into the folder the program runs in.

## What differs from the owner's computer

- Arch's packages of 21 December 2026, not CachyOS' builds, kernel, theme and settings. Plasma and KWin 6.8.4, Frameworks 6.33.0, Qt 6.12.1, XWayland 26.1.0, Mesa 26.3.2.
- No graphics card: KWin draws with OpenGL in software, BAE with Ubuntu's software Vulkan (Mesa 25.2.8). Nothing here speaks about speed, drivers, HDR or hardware video.
- KWin runs inside another compositor: one screen, 60 Hz. No login screen, no lock screen, no password.
- No X11 session: Plasma 6.8 has none any more (`start --x11` says so).
- Sound goes through a PulseAudio server; `pipewire-pulse` and `pipewire-alsa` are not in the image, so playing into PipeWire itself cannot be tried. PipeWire and WirePlumber run.
- Not there: kdialog, Gwenview, Spectacle, kscreen (the page for screens), Plasma's volume and network applets, NetworkManager, UDisks2, RealtimeKit. There: Dolphin, Kate, KWrite, Konsole, Discover, Chromium, System Settings, `qdbus6`, `wl-copy`, `xprop`, `ffmpeg`, `python3` with `gi`.
- The clock in the task bar can be a minute late; the pictures are not.

## How it is put together

Outside run Xvfb (picture, keys and mouse by `import` and `xdotool`) and in it the compositor sway 1.9. KWin is a window of sway, and runs with everything else in a complete Arch root, fenced in like a container (mounts, processes, network and control groups of its own). The root is an overlay of the folders in `/home/user/plasma` over `arch-desktop`, which nobody writes to; `make-root.sh` made them and explains each. What is special:

- sway, because a nested KWin takes its scale only from the compositor around it; Weston 13 tells none, and Ubuntu's KWin 5.27 lacks a protocol that 6.8 wants.
- `outer/for-kwin.c` corrects two faults of sway that KWin trips over: the picture stood still for ever, and a click could land where the pointer was before.
- `nested/`: KWin's library as the image's makers build it from the same 6.8.4. Arch's own ends without a graphics card.
- `bed/` is laid over the system at every start: units for the login and the loudspeaker, the scripts behind `run` and `windows`. `fence` lists the rights over the kernel that nothing in the root gets.
- A change of these files counts from the next `start`. Replace them in one step (write beside, then `mv`): others may be running them.

Memory: 0.8 GB for the session (1920x1080), with BAE 2.7 GB after its start and 4.2 GB after some work. Disk: 2.6 GB. `make-root.sh` was not run again from the download on after its last changes (it needs 5 GB for a while): `own` and `outer` were, `unpack`, `newer` and `nested` on small imitations.

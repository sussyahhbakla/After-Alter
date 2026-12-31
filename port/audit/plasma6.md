# BAE on a real KDE Plasma 6

**In work (12:30 UTC, 31 Dec 2026). What is here was seen; the points with BAE's own window follow. Where this file and another note differ, this one was measured on Plasma 6.**

Test bed: `/home/user/tools/plasma` (its README says how). Arch Linux, KWin and Plasma 6.8.4, Frameworks 6.33, Qt 6.12.1, XWayland 26.1.0,
xdg-desktop-portal-kde 6.8.4, Dolphin, Kate and Konsole 26.12, nested in sway on a virtual screen, drawn by the processor.

How each statement is known: **BAE** = seen with BAE's window on this bed. **stand-in** = seen on this bed with a small X11 program in BAE's place, which
does what winit does (scripts in `/home/user/tmp/plasma/files`). **measured** = asked of the system without a window. **read** = source only.

## 1. Facts of Plasma 6.8.4 that packages wait for

| Statement | Number | Result | How known |
| --- | --- | --- | --- |
| A panel tied to the main window (`WM_TRANSIENT_FOR`, type `UTILITY`, `SKIP_TASKBAR`, set before mapping) stays in front | windowing-4 | yes: after a click into the owner, with the owner maximised, after Alt+Tab. Minimised and brought back with the owner. Not in the task bar, not in Alt+Tab. KWin gives it no minimise button; maximise and close stay | stand-in |
| `XQueryPointer` knows place and button during a drag that began in one's own window | windowing-2 | yes, exact at 100 % and 150 %, also over the empty desktop; the pressed window hears the release as well | stand-in |
| ... and during a drag that began in Dolphin | windowing-5 | no: it stands still until the drop, then it is right. Only the place in `XdndPosition` is right all the time. At 150 % one single `XdndPosition` came scaled twice (1010,1020 for 673,680), the next was right: use the last, not the first | stand-in |
| Start maximised | windowing-7 | winit's way (message before the window is mapped) is lost. Both repairs work: the property `_NET_WM_STATE` before mapping, or the message right after it. The normal size is kept | stand-in |
| Bring an X11 window forward (`_NET_ACTIVE_WINDOW`) | shell-12 | source 1 (winit): comes forward if a Wayland window is in front, also from minimised; only "demands attention" if an X11 window is in front. Source 2: comes always | stand-in |
| KDE's file dialog for an X11 window (`x11:<number>` given to the portal) | shell-2 | one click into the owner and the dialog lies behind it. Marked modal, own entry in the task bar | stand-in |
| `Xft.dpi` | windowing, shell-1 | Plasma sets it itself and changes it live: 96, 120, 144, 168, 192 at 100, 125, 150, 175, 200 %. No XSETTINGS on this image (kde-gtk-config is not in it) | measured |
| What an X11 program hears at a change of the scale | new, plasma-1 | KWin resizes its windows by the factor; about 0.1 s later the root window has the new `Xft.dpi` (6 of 6 changes). The RandR event, the only one of the two winit asks for, came in 1 of 6, and 80 ms before the new value | stand-in |
| Session protocol XSMP | shell-3, later part | alive on a Wayland session (`SESSION_MANAGER` is set). A program that joins is asked first, may ask the user, and its "cancel" stops the log-out | stand-in |
| Log-out, an X11 program outside XSMP | shell-3 | is not asked. The X server goes away about 0.5 s after Plasma's services begin to stop; SIGTERM comes 10 s later | stand-in |
| `org.freedesktop.FileManager1.ShowItems` | shell-20, ui-24 | Dolphin answers: marks the file (blanks, umlauts), uses its open window. `xdg-open <folder>` marks nothing | measured |
| A dark title bar on a light desktop | new | property `_KDE_NET_WM_COLOR_SCHEME`, type `STRING`, value `/usr/share/color-schemes/BreezeDark.colors`: at once. The name alone, or `_GTK_THEME_VARIANT` (what winit sets): nothing | stand-in |
| Protocols of KWin 6.8.4 | ui-1, ui-9, windowing section 4 | there: `xdg_toplevel_drag_v1`, `xdg_activation_v1`, `ext_data_control_v1`, `zwp_tablet_v2`, `zwp_pointer_gestures_v1`, `xdg_foreign_v2`, `xdg_dialog_v1`, `xdg_toplevel_icon_v1`, `wp_pointer_warp_v1`. **Not** there: `zwlr_data_control_v1` | measured |
| FFmpeg | media-1 | Arch has 9.1 already (`libavcodec.so.63`), not the 8.1 BAE looks for | measured |

## 2. Keys (windowing-8, shell-11, ui-18), complete

KDE's 110 keys were read from the running kglobalaccel and compared with all 676 rows of `crates/bae-catalog/src/keys.rs`; then pressed. Exactly four clash. None of them reaches a program:

| Key | BAE | Plasma 6.8.4 |
| --- | --- | --- |
| Ctrl+Alt+T | Enable Time Remapping | opens Konsole in front |
| Alt+` | next mask | goes to the next window of the program |
| Alt+Shift+` | previous mask | the same backwards |
| Ctrl+F12 | Console (not built) | shows the desktop |

Also taken, no clash: Meta, Alt+F1, Alt+F2, Alt+F3, Alt+F4, Alt+Space, Alt+Tab, Ctrl+F1 to F4, Ctrl+Alt+Del. Heard by the program: Ctrl+F5, F7, F9, F10 (KWin no longer uses the last three, other than
shell-11 and ui-18 say), Ctrl+Space, Ctrl+Alt+arrows, Ctrl+Alt+L, F10, Ctrl+\\. Not covered: Spectacle and CachyOS' own settings are not in the image.

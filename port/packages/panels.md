# Package `panels`: After Effects extension panels and HTML panels

Entries: `3` and `4` in `docs/linux/audit/ae-content.md` (appendix B there has a program that shows what WebKitGTK can do).

What the owner must get: the extensions people use with After Effects (Bodymovin, AEUX, Motion Tools, Overlord-like panels: whatever is an unpacked CEP extension or a `.zxp`) can be installed from a menu, appear under
Window > Extensions, open docked in the window like on Windows, and work: scripts run in the project, files are read and written, sockets and `localStorage` work. BAE's own plug-ins with an HTML panel show it.
Without WebKitGTK on the computer the panel says in one sentence which package to install (`sudo pacman -S webkit2gtk-4.1`), and nothing else breaks.

Decisions:
- A helper program `bae-web` beside `bae`, started with the first panel, ended with the last; wry + webkit2gtk-4.1; JSON over a socket pair as the report describes. `bae` itself links no GTK and no WebKit.
- BAE's window goes through XWayland by default (package `window`), so make the views **children of BAE's window** (`build_as_child` with the X11 window number, from the other process) from the start: docked, following size and place,
  hidden under dialogs and menus the way `cep_cut.rs` does it. When BAE runs natively on Wayland: a window of its own per panel, with a note and a button in the panel's place.
- The helper must never take BAE down: if it ends, the panel says so and offers to start it again. Everything from the helper is input from outside: check it.
- `navigator.platform` = `MacIntel`, a user agent with `Mac OS X`, the two file switches, one data folder, `WEBKIT_DISABLE_DMABUF_RENDERER=1` with NVIDIA's driver: see the report.
- Installing a `.zxp`: File > Scripts > Install Extension… and by opening the file; unpack safely; signature check as it is; unsigned extensions behind a switch in Preferences that says what it means.
- The workspace has to go on building where webkit2gtk's headers are missing: `bae-web` is a crate of its own outside `default-members`, built by `xtask dist` when it can be, and named in the package's optional dependencies.

Files you own: a new crate `crates/bae-web`, `apps/bae/src/shell/cep_views*`, `cep_cut.rs`, `apps/bae/src/cep.rs`, `crates/bae-cep`, the parts of `shell/mod.rs` behind `cfg` for these.

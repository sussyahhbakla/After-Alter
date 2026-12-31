# ae-content: projects, footage, presets, scripts and extension panels on Linux

Tree read: `/home/user/wt/aa`, branch `cachyos`, commit 5f0a03c. Between b2beb67 and 5f0a03c nothing in this
area's crates changed. All paths below are relative to that tree unless they start with `/` or `~`.

How each fact is known:

- **[M]** measured with the program: a copy of the tree's own `target/debug/bae`, run with a home folder of its own.
- **[R]** read in the source at the line given.
- **[G]** general knowledge, not verified here. Check before relying on it.

This file is not in any git repository (`/home/user/port` is none). Whoever commits has to copy it.

While this was written another engineer was changing `aep.rs`, `aep/update.rs` and `lib.rs` of `crates/bae-interop-ae`
(not committed yet); line numbers there may move. The other files cited were unchanged.

## Order of work

| Order | Gap | Severity | Effort |
| --- | --- | --- | --- |
| 1 | 8, 13, 14, 15, 6, 10: small and independent of each other | minor | S each |
| 2 | 1 footage with other letter case or accents | major | M |
| 3 | 2 drives, shares and home folders of other computers | major | M |
| 4 | 5 import dialog, 7 file drops on Wayland | major | M each |
| 5 | 4 what surrounds extension panels, then 3 the panels | major | M, L |
| 6 | 9, 11, 12, 16, 17 | minor, cosmetic | S to M |

---

## 1. Footage is found only when letter case and accents match exactly (major, M)

**What happens [M].** A project recorded on Windows as `C:\Users\Joe\Film\...`, opened beside its footage:

| On the Linux disk | Result |
| --- | --- |
| same names | all found, the image sequence too |
| `Bilder/logo.PNG` instead of `Bilder/Logo.png` | missing |
| `Café.png` with the accent as its own character | missing |
| folder `bilder` instead of `Bilder`, project beside it | found (search by file name, `relink.rs:59-64`) |
| folder `bilder`, relinked by locating another item | stays missing |
| script: `$.evalFile` or `File.exists` with other letter case | IOError, `false` |

**Why.** Windows and macOS compare names inside the file system. BAE relies on that and says so:
`crates/bae-interop-ae/src/disk.rs:87` "Which names other than equal ones are the same file is up to the disk".
ext4, btrfs and xfs compare bytes. Accents differ because macOS programs often store them decomposed (NFD) while
Windows and Linux programs write them composed (NFC) [G].

**The helper exists already [R].** `bae_model::file_key` (`crates/bae-model/src/ids.rs:153`, exported at
`crates/bae-model/src/lib.rs:72`) turns a name into the key macOS and Windows would compare: accents and case
folded. It is used for shared projects today, not for footage.

**How on Linux.** One function beside the resolver, for example `crates/bae-model/src/asset/spelling.rs`. Sketch,
not compiled:

```rust
/// `path` as the disk spells it: each part exactly, or else the only entry of its folder with the
/// same [`crate::file_key`]. `None`: not there, or two entries would do.
pub fn on_disk(path: &Path) -> Option<PathBuf> {
    if path.symlink_metadata().is_ok() { return Some(path.to_owned()); }
    if !cfg!(target_os = "linux") { return None; }     // the other systems' disks do it
    let folder = on_disk(path.parent()?)?;             // "" has to count as "."
    let wanted = crate::file_key(path.file_name()?.to_str()?);
    let mut same = std::fs::read_dir(&folder).ok()?.flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| crate::file_key(n) == wanted));
    let one = same.next()?;
    same.next().is_none().then(|| one.path())
}
```

Where it goes in:

| Place | Now | Change |
| --- | --- | --- |
| `crates/bae-interop-ae/src/disk.rs:134-160` `file`, `look` | `real.join(name)`, `canonicalize(dir)` | on a miss use the folder's names. `Folder.names` (line 62) is read after some misses anyway: make it a map from `file_key` to the real name, so no second read is needed |
| `crates/bae-interop-ae/src/relink.rs:59-64` `by_name`, `:395-427` `index_names` | exact names as keys | key by `file_key` |
| `crates/bae-interop-ae/src/relink.rs:88`, `:166` | `to_ascii_lowercase` | `file_key` |
| `crates/bae-model/src/asset.rs:566-588` `resolve_recorded` | `is_file()` on the exact path, three times | `on_disk` |
| `crates/bae-model/src/asset.rs:556`, `:600`, `:607`, `:637`, `:647` | ASCII case only | `file_key` |
| `crates/bae-model/src/asset/look.rs:67`, `:84`, `:115` | ASCII case only | `file_key` |
| `crates/bae-package/src/resolve/nearby.rs:173`, `:197`, `:322`, `:424` | ASCII case, exact `is_file()` | both |
| `crates/bae-ui-motion/src/import/locate.rs:57` | ASCII case | `file_key` |
| `crates/bae-ui-motion/src/script_services.rs:812` `resolve` | exact | `on_disk`, else the path as given. For writing too: elsewhere `settings.txt` overwrites `Settings.txt` |

**Edge cases.**
- Two files that differ only in case: an exact match wins, otherwise treat as missing. Never pick one.
- The size check that exists (`relink.rs:67-74`, `asset.rs:730`) stays the second condition.
- Only after an exact miss, in the worker threads that search today, each folder read once: folders of sequences
  hold thousands of files and network disks are slow.
- What is stored afterwards is the real spelling. That is harmless when the project goes back to Windows or a Mac.
- Windows partitions: the kernel's ntfs3 driver is case-sensitive unless mounted with `nocase` [G], so this matters
  there too.
- HTML pages of extensions that load `JS/main.js` for `js/main.js` have the same problem and are read by the web
  engine itself, not by BAE. Serving the page from BAE's own scheme (as `page_url`, `apps/bae/src/cep.rs:1051`,
  does for pages with a content policy) would route it through `on_disk`.

**Test.** Appendix A builds the project and all three situations. After the fix the third listing has to show four
times "found". Unit tests in a temporary folder: other case, NFC against NFD, both spellings present, a folder part
that differs, a missing parent.

---

## 2. Drives, shares and home folders of other computers are never tried (major, M)

**What happens.** Footage that is not beside or below the project stays missing, even when the same disk is
mounted: `D:\Footage\a.mov` is not looked for on `/run/media/<user>/<label>/Footage/a.mov`, `\\nas\film\a.mov` not on
a mounted share, `C:\Users\Joe\...` and `/Users/joe/...` not in the home folder. The user locates one file by hand,
which brings along all others with the same change of folder **[M]** (six of six, the sequence too), but BAE forgets
the change: the next project from the same place starts from nothing.

**Code [R].**
- `crates/bae-interop-ae/src/relink.rs:347-359` `mounted_share` knows only macOS' `/Volumes/<share>`; Linux has no
  such folder. A drive letter has no counterpart at all.
- `crates/bae-interop-ae/src/aep/found.rs:119-125` `place` treats only `/volumes/<share>` as "the same file seen
  from another computer".
- `crates/bae-package/src/resolve.rs:341-344`: `RelinkPlan.mapping`, "worth adding to the project's path mappings".
  Nothing outside the plan itself reads it (`resolve/nearby.rs:211` and tests), so it is lost.
- `crates/bae-ui-motion/src/footage_status.rs:544` and `crates/bae-ui-motion/src/import/auto_reload.rs:180` pass
  `vec![]` where rendering (`crates/bae-render/src/assets.rs:59-69`) passes the project's mappings: with a mapping, a
  file would render and still be shown as missing.

**macOS and Windows.** macOS tries `/Volumes/<share>`. Windows opens drive letters and shares directly. After Effects
itself does not search either; users relink. So this goes a little beyond After Effects, but on Linux it hits every
project the owner brings along, not just moved ones.

**How on Linux.** A module `crates/bae-platform/src/mounts.rs` that lists candidates for a recorded path:

| Recorded | Candidates, in order |
| --- | --- |
| `\\server\share\rest` | mounted SMB shares from `/proc/self/mountinfo` (type `cifs` or `smb3`, source `//server/share`); `/run/user/<uid>/gvfs/smb-share:server=<s>,share=<r>*/rest` (GNOME); `/run/user/<uid>/kio-fuse-*/smb/<s>/<r>/rest` (Dolphin) [G] |
| `X:\rest` | the Wine prefix' `dosdevices/x:` if there is one; then every mounted data disk: `/run/media/<user>/*`, `/media/*/*`, `/mnt/*`, and entries of `mountinfo` with type ntfs3, ntfs, fuseblk, exfat, vfat |
| `C:\Users\<name>\rest`, `/Users/<name>/rest`, `/home/<name>/rest` | the home folder + `rest`; for `Desktop`, `Documents`, `Downloads`, `Pictures`, `Videos`/`Movies`, `Music` the folder of `bae_platform::dirs`, since xdg-user-dirs translates those names |
| `/Volumes/<name>/rest` | a mounted disk whose last part is `<name>`, a share of that name |

Use them in `relink.rs` after `mounted_share` (line 322) and in `resolve_recorded` (`asset.rs:566`) after the
mappings. Accept a file only if its size is the recorded one or, without a size, if exactly one candidate exists.

Remember what the user locates: keep `RelinkPlan.mapping` per computer (a state file such as
`~/.local/state/bae/footage-mappings.json`, like the `footage-places` list there), append it to the project's own
mappings in `AssetFiles::for_location`, and pass the project's at the two `vec![]` places. A page in Preferences that
lists and removes them needs its texts in English with the Chinese translation in the crate's table.

**Edge cases.**
- `mountinfo` writes a space as `\040`, tab `\011`, backslash `\134`.
- An unreachable share makes every look-up wait. `Disk::known_missing` (`disk.rs:101`) helps; add a time limit as in
  `crates/bae-aex/src/lib.rs` (`recv_timeout`).
- Dual boot: footage on a shared NTFS disk is found at `/run/media/...`, and saving would write that Linux path into
  the `.aep` (`found.rs:154-157`: a path without a drive letter gets platform 0). Extend `place` so that a file reached
  through a mount counts as unchanged and `D:\...` stays in the file; then the project still opens on Windows.
- Untouched items keep their Windows path today **[M]**.
- Letter case: go through gap 1's helper.

**Test.** `unshare -m` as root gives a private place for mounts: `mount -t tmpfs tmpfs /run/media/test/DATA`, put the
appendix's footage there and a project that says `D:\...`. For shares, feed the parser a saved `mountinfo` text; no
server is needed.

---

## 3. Extension panels and HTML plug-in panels are absent (major, L)

**What happens.** After Effects extensions (Bodymovin, AEUX, Motion and the like) cannot be shown at all, and BAE's own
plug-ins with an HTML panel (`plugins/examples/stagger/bae-plugin.toml:14-17`) have a menu entry with nothing in it.
`apps/bae/src/shell/cep_views_stub.rs` is 94 lines of empty functions, and it follows an older interface: its `sync`
(line 25) lacks the `frame` and `cache` arguments of the real one (`cep_views.rs:170`).

### 3a. What the macOS and Windows side takes from its web view [R]

macOS uses WKWebView, Windows WebView2, both through wry 0.57.3 (`crates/bae-shell/Cargo.toml:75-80`).

| Need | Where |
| --- | --- |
| A view placed over the panel's area each frame, hidden, shown, moved between windows | `cep_views.rs:170` `sync`, `:332` `follow`, `:482` `move_out` |
| Page from a `file:` address; from `bae-cep://localhost/<token>/...` when it has a content policy | `cep.rs:1051` `page_url`, `:1023` `PAGE_ORIGIN` |
| A script that runs in the main frame before the page's own | `cep_views.rs:535` |
| A private scheme answered later from any thread, request bodies included | `cep_views.rs:539` |
| **Synchronous** `XMLHttpRequest` POST from the page to that scheme: every `cep.fs`, Node `fs`, `process`, `net` and dialog call is one | `cep.rs:1201` `call` |
| Reading other sites and the computer's own servers without CORS, as After Effects allows every extension | `cep_views.rs:47-65` |
| Module scripts, neighbour files and canvases of `file:` pages | `cep_views.rs:90-93`; Windows `--allow-file-access-from-files` `:519` |
| Sound without a click, no browser keys (F5, Ctrl+P), no focus on creation | `:519-523`, `:533` |
| Running a script in the page: replies, events, sockets | `:596` `run`, `:605` `broadcast` |
| Menus and dialogs of BAE drawn over the page, page inert under a dialog | `cep_cut.rs:14` `apply` |
| Handing the keyboard back, knowing whether a text field has it | `:448`, `:462`, `:681`, `:693` |
| Context menu and panel menu from the page's description | `:615`, `:630`, `:732` (muda) |
| Hidden background pages, `localStorage` that stays, reopening after a crash | `:661`, `:711`, `cep-stored.json` (`shell/mod.rs:3825`) |
| BAE's own HTML panels: scheme `bae-panel`, no navigation, no new windows, no developer tools | `cep_views/web.rs:146-223` |

The file, process, socket and signature parts in `crates/bae-cep` are portable (`cfg(unix)`); `/usr/bin/curl`
(`crates/bae-platform/src/curl.rs:15`) has to be a dependency of the package.

### 3b. WebKitGTK can do it: measured

Probe with WebKitGTK 2.52.6 and GTK 3, under Xvfb (X11) and under a headless Weston (Wayland), set up as wry sets
its views up. Appendix B has the program.

| Asked | With the two file switches | Without them (as wry leaves it) |
| --- | --- | --- |
| Synchronous call before the page loads, text beyond ASCII | works | works |
| 300 000 byte body, status 404 | works | works |
| Time for one call | 0.3 to 0.8 ms | the same |
| Asynchronous call | works | works |
| Module script, file beside the page | works | **fails** |
| Other site without CORS headers, canvas of a picture | works | **fails** |
| `localStorage` kept for the next start | works | works |
| `navigator.platform` replaced before the page's scripts | works | works |

So `allow-file-access-from-file-urls` and `allow-universal-access-from-file-urls` have to be set through
`webview.webview()` (webkit2gtk's own object): wry has no option for them (nothing in `src/webkitgtk` sets them).

### 3c. Ways to do it on CachyOS

wry on Linux: `build_as_child` accepts only an Xlib window (`src/webkitgtk/mod.rs:151-152`, else
`UnsupportedWindowHandle`), so it cannot sit inside BAE's window on Wayland. `build_gtk` (`src/lib.rs:2041`) needs a
GTK window. Request bodies need the feature `linux-body` (`Cargo.toml:52`, `web_context.rs:176-200`).

| Way | Docked on Wayland | Cost | Judgement |
| --- | --- | --- | --- |
| **Helper process with wry + webkit2gtk-4.1, one window per panel** | no, own window | about 1 new binary, optional package webkit2gtk-4.1; BAE itself links no GTK | **recommended first** |
| The same, embedded as a child when BAE runs on X11/XWayland | yes, there | little on top | second step |
| WPE WebKit or CEF drawn off-screen into a texture of BAE | yes | buffers, input, input methods, drop-down lists, cursor all by hand; CEF about 200 MB [G] | best result, by far the most work |
| A small Wayland compositor inside BAE that takes the helper's surface | yes | large, new kind of code | not now |
| Chromium with `--app` and a server on 127.0.0.1 | no | no library, but Chromium must be installed; a token must guard the server | fallback if WebKitGTK is not wanted |

**Recommended design.** A separate program, `/usr/lib/bae/bae-web`, started with the first panel. A socket pair
carries length-prefixed JSON:

- BAE to helper: `create {view, url, start_script, background, size, title, data_dir}`, `eval {view, script}`, `show`,
  `hide`, `raise`, `title`, `background`, `close`, `answer {request, status, headers, body}`.
- Helper to BAE: `request {request, view, method, url, headers, body}`, `closed`, `crashed`, `focus`, `key`.

`cep.rs`, `HostCalls` and `run_cep_messages` stay as they are; only a new `cep_views` for Linux takes the stub's
place, and its functions become messages. A synchronous call blocks the page's own process, not the helper's loop, so
the helper keeps the wry responder until `answer` arrives. In the panel's area BAE shows "This panel is open in its
own window" with a button that raises it. GTK must not enter BAE's own process: it wants its own main loop and its
own Wayland connection.

Points that cost time if missed:
- **The page must believe it runs on a Mac.** The bridge says `platform: "darwin"` (`cep.rs:990`). Adobe's own
  `CSInterface.js`, which extensions bring along, decides by `navigator.platform` and strips `file://` only for
  `MacIntel` (read in Bodymovin's copy, `getSystemPath` and `getOSInformation`). With `Linux x86_64` every path from
  `getSystemPath` stays a `file://` address and nothing is found. BAE's bridge does not touch `navigator` today, so
  the Linux start script has to define `platform` as `MacIntel`, and the user agent has to contain `Mac OS X`.
- The network process of WebKitGTK ends at once when the GSettings schemas are not installed [M]. Depend on
  `gsettings-desktop-schemas`, and on `glib-networking` for https [G].
- NVIDIA: an empty window is a known fault, `WEBKIT_DISABLE_DMABUF_RENDERER=1` the known remedy [G]. Set it in the
  helper when the NVIDIA driver is loaded.
- `WebContext` needs a data folder (`~/.local/share/bae/web`), one for all extensions, or `localStorage` is lost.
- Keep the panel above BAE's window: `xdg-foreign` with a parent handle. rfd shows how to export it
  (`src/backend/xdg_desktop_portal/window_identifier`). Whether KWin accepts it from GTK 3 is not checked.
- Pages that want Chromium features may fail in WebKit. The macOS version has the same limit, since it uses WebKit too.

**Tests that exist and can be used:** `apps/bae/src/acceptance/cep.rs`; `crates/bae-cep/tests/panel` (an extension with
`checks.js` and `expected.json`, taken from After Effects 26.2); `crates/bae-cep/tests/node.test.cjs`. In a container:
`xvfb-run` for X11, or `weston --backend=headless --renderer=pixman --socket=t` with `WAYLAND_DISPLAY=t
GDK_BACKEND=wayland`. Ubuntu packages used here: `libwebkit2gtk-4.1-0 gir1.2-webkit2-4.1 gsettings-desktop-schemas
glib-networking`.

---

## 4. What surrounds extension panels does not exist on Linux (major, M)

Needed before gap 3 is of any use, and testable without a web view.

| Now [R] | Should be |
| --- | --- |
| No folder is searched: `crates/bae-cep/src/discover.rs:26-28` returns an empty list | `~/.local/share/bae/CEP/extensions`, `/usr/lib/bae/CEP/extensions`; also the folders of a Wine prefix or Windows disk (gap 11) |
| Unsigned extensions never load: `apps/bae/src/cep.rs:882-884` always `false`. macOS and Windows read `PlayerDebugMode` | a switch in Preferences > Plug-in & Script Folders, off at first, with what it means |
| Paths told to the page are a Mac's: `~/Library/Application Support`, `/Library/Application Support` (`cep.rs:926-939`) | user data `~/.config` as scripts get it (`Folder.userData`, [M]), common files as in gap 8 |
| Font `.AppleSystemUIFont` (`cep.rs:917-921`), unknown on Linux | the font of BAE's interface, or `sans-serif` |
| `cep.fs.showOpenDialog`, `showSaveDialogEx` give nothing: `file_dialog` is compiled only for macOS and Windows (`cep.rs:1222`, `:1276`) | remove the condition; it uses rfd only, which Linux has |
| Documents are `home/Documents` (`cep.rs` `PageInfo::new`) | `bae_platform::dirs::documents_dir()` |
| No command installs an extension, on any system (no `zxp` in the sources) | File > Scripts > Install Extension...: a `.zxp` is a zip with `CSXS/manifest.xml`; unpack into `<folder>/<bundle id>`, refuse paths that leave it, keep the signature check (`crates/bae-cep/src/signature.rs`) |

`crate::cep::install(app)` (`shell/mod.rs:241`) already runs on Linux and finds nothing. The stub functions behind
`cfg(any(target_os = "macos", windows))` are listed with
`grep -n 'cep' apps/bae/src/shell/mod.rs`: lines 1254, 3719, 3813-3831, 3959, 4089, 4106, 4488, 4862,
5008-5137, 6057, 6211, 6258, 6402-6404.

**Test.** `BAE_HOME=<folder>` makes BAE search `<folder>/data/CEP/extensions` only (`cep.rs:326-329`; the folder
`data` is made there **[M]**). Copy `crates/bae-cep/tests/panel` there and look for its entry in
Window > Extensions with `tools/linux/window.sh`.

---

## 5. File > Import turns every numbered picture into a sequence (major, M)

**What happens [M].** The Linux dialog has no options, so BAE takes its default "as a sequence"
(`crates/bae-actions/src/files.rs:80-88`: `sequences: true`; `crates/bae-ui-motion/src/import.rs:398-406`):

- `Logo v3.png` alone becomes `Logo v[3-3].png`, 0.03 s long and no still picture.
- `Holiday 2024.png` beside `Holiday 2023.png` becomes a clip `Holiday [2023-2024].png` of two frames.

Replace Footage and Set Proxy go the same way (`choose_one`, `import.rs:410`). There is no way to import a folder, to
force alphabetical order or to create a composition. Dropping files does the right thing (`import.rs:160`: single).

**macOS and Windows.** Their dialogs carry After Effects' options (`apps/bae/src/shell/dialogs.rs:332-342`,
`mac_panels.rs`, `win_import.rs`): "<format> Sequence", ticked only when the next or previous number is there, "Force
alphabetical order", "Create Composition", and Import Folder. The rules are in `apps/bae/src/shell/import_options.rs`
(`in_series` line 32, `sequence_check` line 42), compiled only for macOS, Windows and tests (`shell/mod.rs:36-37`).
Photoshop's question (footage or composition) is asked by BAE's own dialog afterwards and works on Linux.

**How on Linux.**
1. At once, S: implement `import` for Linux in `NativePicker` with `sequences: in_series(first)` and compile
   `import_options` for Linux. That alone removes the wrong sequences.
2. Then the options. The file portal has `choices` for check boxes (`org.freedesktop.portal.FileChooser.OpenFile`);
   rfd 0.18 does not offer them, so the call would be made with zbus (5.19 is in `Cargo.lock`). KDE's portal is said to
   show them [G]. Without a portal, or if that is unwanted: a small BAE dialog "How to import" after the choice. It
   always works and can show what was recognised.
3. Import Folder: a second menu entry or a button in that dialog, through `pick_folder` (`dialogs.rs:344-351`, works on
   Linux). The portal cannot offer files and folders in one dialog.

**Test.** `bae_script.py` (appendix A) with `ImportOptions.sequence` true and false gives both readings without a
window. For what comes after the dialog: a picker of the test's own, as `ImportPicker` in
`apps/bae/src/acceptance/import_preferences.rs:33`.

---

## 6. A sequence with `.png` and `.PNG` mixed shows colour bars (minor, S)

**What happens [M].** `s_0001.png`, `s_0002.PNG`, `s_0003.png` import as `s_[0001-0003].png`, not marked as missing.
Rendering frame 1 draws colour bars: "`.../s_0002.png` ... could not be read: No such file or directory".

**Why [R].** `crates/bae-media/src/sequence.rs:273-287` `same_sequence` ignores the case of the ending, but
`path_for` (`:221-233`) builds every frame's name with one ending. Windows and macOS open the other file anyway.

**How.** In `detect_sequence` (`:306`) keep the real path of each frame whose ending differs from the common one, in a
`BTreeMap<i64, PathBuf>` of `ImageSequence`, and let `path_for` look there first. The stored pattern stays as it is.
The grouping for folders (`:255-271`) has the same trait.

**Test.** The three files above, `bae render --frames all --json`: no `warnings`, second frame green. Add a unit test
beside those in `sequence.rs`.

---

## 7. Files dragged from Dolphin do nothing on Wayland (major, M)

May also be on the list of the window area. Listed here because it is the usual way to bring in footage, projects and
presets.

**What happens [R], not tried with a real Plasma.** winit 0.30.13 has no drag and drop on Wayland: no file under
`src/platform_impl/linux/wayland` mentions it; only `x11/dnd.rs` and `x11/event_processor.rs:547` do. BAE waits for
`WindowEvent::DroppedFile` (`apps/bae/src/shell/mod.rs:5482`), and everything that takes drops reads egui's
`dropped_files` (`crates/bae-ui-motion/src/import.rs:55`, `:79`, `:150`, `project.rs:2477`). winit prefers Wayland when
`WAYLAND_DISPLAY` is set (`src/platform_impl/linux/mod.rs:735-752`).

**Stop-gap.** `env -u WAYLAND_DISPLAY bae` makes winit choose X11 (XWayland), where drops exist. It costs sharp scaling
at fractional sizes [G]. A switch in Preferences could do the same with `EventLoopBuilderExtX11::with_x11`.

**How.** A `wl_data_device` of BAE's own on winit's display and seat (`wayland-client` with a foreign display, as
smithay-clipboard does for the clipboard; both are in `Cargo.lock`): accept `text/uri-list`, on `drop` read it, turn
`file://` addresses into paths (percent signs, `localhost`), and add them to egui's `hovered_files` and
`dropped_files` with the pointer's place. Sandboxed programs send `application/vnd.portal.filetransfer`, which is
resolved through the documents portal.

**Edge cases.** Several windows (the surface of `enter` says which); drops from BAE to itself; the serial needed for
`accept`; the end of the offer must be destroyed or Dolphin waits.

**Test.** A headless Weston and a small client that offers `text/uri-list`. On X11: Xvfb with a client that speaks
XDND. By hand on Plasma: a `.aep`, a folder of pictures, an `.ffx` on a layer.

---

## 8. `Folder.desktop`, `appData`, `commonFiles`, `system`, `trash` can be null (minor, S)

**What happens [M].** `Folder.appData`, `commonFiles`, `system`, `trash` are always null on Linux.
`Folder.desktop` and `myDocuments` are null when `~/.config/user-dirs.dirs` is missing, even if `~/Desktop` exists.
A script that uses a member of them ends with "null is not an object". Bodymovin does exactly that for the first
destination of an animation: `Folder.desktop.absoluteURI + '/' + fileName` (`bundle/jsx/compsManager.jsx:47`, read).
Plasma normally writes `user-dirs.dirs` at login [G]; a bare window manager may not.

**Code [R].** `crates/bae-ui-motion/src/script_services.rs:115-150`: `ProgramData`, `CommonProgramFiles`, `SystemRoot`
are Windows' environment variables, `trash` exists only for macOS.

**How.** Desktop and documents: fall back to `~/Desktop`, `~/Documents`. `trash`: `~/.local/share/Trash/files`.
`appData` and `commonFiles`: a folder that exists and can be written, `~/.local/share/bae/Common`; scripts keep
licences and settings there. `system`: `/usr`.

**Test.** Appendix A's `bae_script.py` with `[Folder.desktop, Folder.appData].join()`, once with and once without
`user-dirs.dirs`. There is a test of the names at `script_services.rs:1536` to extend.

---

## 9. Scripts are told two different systems, and a Mac's commands are missing (minor, M)

| Asked [M] | Answer on Linux | On a Mac |
| --- | --- | --- |
| `$.os`, `system.osName` | `Macintosh OS/64` | the same kind |
| `File.fs`, `Folder.fs` | `Unix` | `Macintosh` |
| `$.version`, `app.version` | 4.5.6, 26.2.1x2 | |
| `File.lineFeed` | `unix` | `unix` |
| `system.osVersion`, `userName`, `machineName` | undefined | |
| `Folder.userData` | `~/.config` | `~/Library/Application Support` |
| `Folder.startup`, `current`, `appPackage` | the program's folder | |

A script that asks `File.fs == "Windows"` else `"Macintosh"` lands in neither branch [M]. One that sees a Mac then
calls a Mac's programs: AEUX opens links with `system.callSystem('open "' + url + '"')` (`Ae/AEUX/src/host/AEFT/
host.jsx:1510`, read). Others use `osascript`, `pbcopy`, `afplay`, `defaults` [G].

**Code [R].** `crates/bae-extendscript/src/vm.rs:388-392`; `crates/bae-script/src/host.rs:2104-2112`;
`script_services.rs:160-190` `call_system` runs `/bin/sh -c`.

**How.** Stay a Mac: scripts know only two systems, and with "Mac" the paths have the right slashes. Then be one
everywhere: `File.fs` = `Macintosh`. For the commands put a private folder first in `PATH` for `callSystem` and the
extensions' `process` calls, with small stand-ins: `open` (to `xdg-open`, also `open -a`, `open -R`), `pbcopy` and
`pbpaste` (wl-clipboard or xclip), `afplay` (`pw-play`), and `osascript` that answers only `do shell script` and
`display dialog`, everything else with an error text. Never shadow a program that exists.

**Test.** `bae_script.py` for the values. `callSystem` is off in `bae mcp`, so test it in the window (File > Scripts >
Run Script File) or in `crates/bae-ui-motion/src/script_services/call_system_tests.rs`.

---

## 10. Old text encodings are read as UTF-8 (minor, S)

**What happens [M].** `File.isEncodingAvailable("SHIFT-JIS")` and `("WINDOWS-1252")` are false. A script or data file in
Shift-JIS, GBK, Windows-1252 or Mac Roman shows replacement characters; UTF-8, UTF-16, Latin-1 and CR line ends are
fine. Older Japanese and Chinese scripts are often written that way [G].

**Code [R].** `crates/bae-ui-motion/src/script_services/text.rs:38-45`: named code pages only on Windows and macOS;
`sockets.rs:100-101` the same; `crates/bae-platform/src/lib.rs:26-27` `code_page` has a file for each of the two.

**How.** `crates/bae-platform/src/code_page_linux.rs` with the same `named`, `decode`, `encode`, on the crate
`encoding_rs` (not in `Cargo.lock` yet; pure Rust). Then drop the conditions in `text.rs` and `sockets.rs`. For a script
without a mark that is not valid UTF-8, guess by the user's language, not by the computer's.

**Test.** `call_system_tests.rs:8-12` shows the pattern for a round trip.

---

## 11. "Import from After Effects" finds nothing by itself (minor, M)

**What happens.** The window opens empty; "Choose Folder..." works with a copied settings folder. Recent projects are
taken only if their recorded path exists (`apps/bae/src/ae_import/mod.rs:71-76`), which a Windows path never does.

**Code [R].** `crates/bae-host/src/ae_prefs.rs:21-27` `root` looks in `~/Library/Preferences/Adobe`. `in_folder`
(`:72-103`) goes three levels below the chosen folder: `Roaming` and `Adobe` work, `AppData`, `Users/<name>` and the
whole disk do not.

**How.** On Linux gather the `Adobe` folders of: mounted Windows disks (`<mount>/Users/*/AppData/Roaming/Adobe`); Wine
prefixes (`drive_c/users/*/AppData/Roaming/Adobe`) in `$WINEPREFIX`, `~/.wine`, `~/Games/*` (Lutris),
`~/.local/share/bottles/bottles/*` and `~/.var/app/com.usebottles.bottles/data/bottles/bottles/*` (Bottles),
`~/.local/share/Steam/steamapps/compatdata/*/pfx` (Proton) [G]. Name each by where it is. When the user picks a disk, a
`Users/<name>` folder or a prefix, step down to `AppData/Roaming/Adobe` instead of counting levels. Send recent projects
through gap 2's mapping.

**Edge cases.** A Windows with fast start leaves its disk locked; it can be read only [G]. Only read, never write there.

**Test.** `BAE_HOME` with a made-up tree; `apps/bae/src/acceptance/ae_import.rs` has settings files to copy.

---

## 12. The folder of a Windows After Effects is not recognised (minor, S)

**What happens [R].** Preferences > Plug-in & Script Folders accepts an After Effects folder, but on Linux a Mac's
layout is expected: `Support Files` counts only on Windows, "is it there" looks for an `.app`. So its Scripts, Presets
and camera LUTs stay unused although the user has them on a mounted disk or in a Wine prefix.

**Code.** `crates/bae-aex-host/src/scan.rs:76-85` `ae_in_folder`, `:98-108` `ae_script_folders`, `:165-173` `is_there`,
`:183` `INNER`, `:216-225` `camera_folder`, `:246-250` `applications`, `:411` `ae_preset_folders`.

**How.** Decide by what is in the folder, not by the system BAE runs on: `Support Files/AfterFX.exe` or `AfterFX.exe`
means Windows' layout, `*.app` a Mac's. The plug-in part (`.aex`) belongs to the plug-in area; keep both on one
function.

**Test.** A folder with empty files `Support Files/AfterFX.exe`, `Support Files/Presets/a.ffx`,
`Support Files/Scripts/b.jsx`; the tests in `scan.rs` build such trees.

---

## 13. Disks under `/run/media` are not seen as disks (minor, S)

`crates/bae-model/src/asset/places.rs:327-334` `volume` knows `/Volumes`, `/mnt` and `/media/<user>/<label>` but not
`/run/media/<user>/<label>`, where Arch and Fedora mount [G]; such a disk counts as the same as the home folder. The
Media Browser lists only `/` (`crates/bae-ui-motion/src/media_browser.rs:429-442`). Add
`["", "run", "media", _, _, ..] => 5` and list the mounted disks from gap 2's module. Test: `volume` is a pure function;
its tests are in the same file.

## 14. A project given by a relative path loses its footage (minor, S)

**[M]** `bae film.aep`, typed in the project's own folder, opens with "4 file(s) missing since the project was last saved";
`bae render film.aep` has the same fault. With the whole path all four files are found. File managers pass whole paths,
so a double click is fine.

The path is used as it was typed: `apps/bae/src/shell/mod.rs:671` and `:680` for the window,
`apps/bae/src/windowless.rs:46` for the commands. Only what is handed to a BAE that runs already is made absolute
(`shell/mod.rs:520`). `crates/bae-interop-ae/src/import.rs:262` then gives the search the folder name `""`, and once a
recorded `C:\...` was looked up (its parent is `""` too on Linux), `""` is noted as missing in `disk.rs:101-128` and every
relative folder with it.

Make the paths absolute once, where the arguments are read (`std::path::absolute`), and let `disk.rs` treat `""` as `.`.
Test: appendix A's folder `same`, once `film.aep` and once the whole path; for the window `tools/linux/window.sh start`.

## 15. The installer makes a plug-in folder the program never reads (minor, S)

**[M]** `assets/linux/install.sh:31` creates `<prefix>/lib/bae/Plug-ins`; on Linux the program reads
`<its folder>/plugins` (`crates/bae-platform/src/dirs.rs:317-329`). A plug-in in the first is not listed by
`bae plugin list`, in the second it is. Best: let Linux use `Plug-ins` too, as the texts in the program say
(`apps/bae/src/folders.rs:162`), and accept `plugins` beside it; otherwise change lines 25 and 31 of the script.

## 16. Show in folder does not select the file (cosmetic, S)

`crates/bae-platform/src/lib.rs:185-188` opens the parent folder with `xdg-open`. Dolphin, Nautilus and others answer
`org.freedesktop.FileManager1.ShowItems` over D-Bus and select the file [G]. Call that first, `xdg-open` when nobody
answers. Test: `dbus-run-session` with a small service that notes the call.

## 17. Replacing missing Windows footage keeps the old item name (cosmetic, S)

**[M]** `Logo.png`, missing, replaced by `Logo v3.png`: recorded as `/Users/joe/Film/Logo.png` the item becomes
`Logo v3.png`, recorded as `C:\Users\Joe\Film\Logo.png` it stays `Logo.png`. `AssetFile::file_name`
(`crates/bae-model/src/asset.rs:187`) splits only at `/`; `name_of` (`:761`) knows both. The same on all systems, but on
Linux every Windows item starts as missing. Use `name_of` in `file_name`. Test: `crates/bae-motion/src/import.rs:556`.

---

## Where things go on Linux today

| What | Folder | How the user adds it |
| --- | --- | --- |
| Presets `.ffx` | `~/.local/share/bae/Presets`; `<Documents>/Adobe/After Effects <year>/User Presets` | copy them there; shown in Effects & Presets |
| Scripts `.jsx`, `.jsxbin` | `~/.local/share/bae/Scripts`, `/usr/lib/bae/Scripts`, `<program folder>/Scripts` | File > Scripts > Install Script File... |
| ScriptUI panels | `Scripts/ScriptUI Panels` in each of these, exactly so written | File > Scripts > Install ScriptUI Panel..., then Window menu |
| BAE plug-ins | `~/.local/share/bae/plugins`, `/usr/lib/bae/plugins`, `<program folder>/plugins` | `bae plugin install`, Plug-in Market |
| Extensions (CEP) | none; with `BAE_HOME` `<data>/CEP/extensions` | gap 4 |
| `.mogrt` | none, it is opened like a project and unpacked beside the file; a folder that cannot be written gives an error (`crates/bae-interop-ae/src/mogrt.rs:45-73`) | File > Open |
| LUTs | those inside a project are unpacked beside it (`crates/bae-interop-ae/src/aep/lumetri.rs`); camera LUTs only from an After Effects folder (gap 12) | chosen in the effect |
| Workspaces | `~/.local/state/bae/workspaces.json` | Import from After Effects, Choose Folder... |
| Preferences, templates, script settings | `~/.config/bae/` | |

A fixed letter case is worth a line in the user's instructions: `scriptui panels` is another folder on Linux.

## Scripts and extensions people use

| Tool | What it needs | On Linux now |
| --- | --- | --- |
| Bodymovin (Lottie), source read | CEP panel with Node (`--enable-nodejs`), an own server on 127.0.0.1 (`bundle/server/main.js:454`), `Folder.desktop`, `Folder.userData`, open and save dialogs | nothing without gaps 3, 4, 8 |
| AEUX, source read | CEP panel with Node; `Folder.userData + '/.../ffx/'`; `open <address>` | nothing without gaps 3, 4; links need gap 9 |
| ScriptUI tools in one file (Ease and Wizz, rd scripts and others) [G] | the script engine | expected to work, not tried |
| Duik [G] | ScriptUI; its source host codeberg.org is blocked here | not tried |
| Motion, Overlord, Flow, Motion Bro, Animation Composer [G] | CEP panels, some with programs for Windows or Mac inside | need gaps 3 and 4; parts with such programs will not run |

Bodymovin and AEUX contain no programs for Windows or Mac (searched for `.exe`, `.dll`, `.dylib`, `.node`).

## Works already

Measured: Windows paths are split correctly; footage beside or below the project is found on opening, even if a folder
was renamed; locating one file brings all others with the same change of folder; Windows paths of untouched items are
kept on saving; `.bae`, `.baez`, `.aep` are saved; script engine, `$.evalFile`, `getFiles` (its masks ignore case),
UTF-8, UTF-16, Latin-1, CR line ends; the folders `Scripts`, `Presets` and `plugins`.

Read: package names are made safe for Windows (`crates/bae-package/src/pack.rs:1483`); embedded LUTs are unpacked;
Install Script File and ScriptUI Panel; `callSystem` through `/bin/sh`; portal dialogs; "Choose Folder..." in the import
window; Photoshop's question; `bae-cep` is portable.

## Not checked

- A real Plasma session: drops, the portal's `choices` in KDE's dialog, `xdg-foreign` between two programs.
- The wry helper itself. The probe is Python with the same WebKitGTK calls.
- Real extensions in a page, WPE, CEF, Chromium; WebKitGTK on NVIDIA.
- Names and versions of Arch packages: archlinux.org is blocked here.
- `callSystem` and writing files from scripts at run time (switched off in `bae mcp`).
- Real SMB and NTFS mounts, Wine prefixes.
- `#include` with another letter case (only `$.evalFile` was tried).
- `.mogrt` in a folder that cannot be written (read only).
- `.aex` files: another area.

---

## Appendix A: footage and script tests without a window

Tested as printed (the scripts were taken out of this file and run). Needs only a built `bae` and Python 3. Save the
blocks below under their names, then:

```sh
export BAE=/whole/path/to/bae T=/tmp/bae-test; export BAE_TEST_HOME=$T/home
R=$T/a-folder-with-a-rather-long-name/film-source        # has to be longer than C:\Users\Joe\Film
mkdir -p $BAE_TEST_HOME $R/Bilder $R/Seq $T/empty; python3 pictures.py $R
sed "s|@ROOT@|$R|" make.jsx > $T/made.jsx; python3 bae_script.py $T/made.jsx                  # writes $R.aep
python3 other_computer.py $R.aep $T/film.aep $R 'C:\Users\Joe\Film'
cp $T/film.aep $T/empty/; python3 bae_script.py list.jsx $T/empty/film.aep                    # 1
cp -r $R $T/same; cp $T/film.aep $T/same/; python3 bae_script.py list.jsx $T/same/film.aep     # 2
cp -r $T/same $T/other; mv $T/other/Bilder/Logo.png $T/other/Bilder/logo.PNG
mv $T/other/Bilder/Café.png $T/other/Bilder/$(printf 'Cafe\xcc\x81.png'); python3 bae_script.py list.jsx $T/other/film.aep   # 3
```

1. `film.aep` in an empty folder: four times missing.
2. Beside a copy of the footage: four times found.
3. Beside a copy with `Bilder/logo.PNG` and `Café.png` renamed to its decomposed form: today two missing (gap 1).

**pictures.py**

```python
import struct, sys, zlib
def png(path, rgb, w, h=36):
    def part(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    rows = (b"\0" + bytes(rgb) * w) * h
    open(sys.argv[1] + "/" + path, "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))
png("Bilder/Logo.png", (255, 0, 0), 64); png("Bilder/Caf\u00e9.png", (0, 255, 0), 72); png("Clip A.png", (0, 0, 255), 80)
for n in (1, 2, 3): png("Seq/frame_%04d.png" % n, (n * 60, 0, 0), 96)
```

**make.jsx**

```js
// makes a small project whose footage lies in ROOT, and saves it as ROOT.aep
var root = "@ROOT@";
var files = ["Bilder/Logo.png", "Bilder/Caf\u00e9.png", "Clip A.png"];
for (var i = 0; i < files.length; i++) app.project.importFile(new ImportOptions(new File(root + "/" + files[i])));
var o = new ImportOptions(new File(root + "/Seq/frame_0001.png")); o.sequence = true; app.project.importFile(o);
app.project.save(new File(root + ".aep")); "saved " + app.project.file.fsName;
```

**list.jsx**

```js
var o = [];
for (var i = 1; i <= app.project.numItems; i++) { var it = app.project.item(i); if (it instanceof FootageItem) o.push((it.footageMissing ? "missing  " : "found    ") + it.name + "   <- " + (it.file ? it.file.fsName : "?")); }
o.join("\n");
```

**bae_script.py**

```python
#!/usr/bin/env python3
"""Runs an ExtendScript file in BAE without a window and prints its last value.
usage: BAE=/path/to/bae bae_script.py FILE.jsx [PROJECT.aep|.bae]    (give absolute paths)
It uses a HOME of its own, so nobody's settings are read or changed."""
import json, os, subprocess, sys, tempfile
bae, script, project = os.environ["BAE"], sys.argv[1], sys.argv[2:3]
home = os.environ.get("BAE_TEST_HOME") or tempfile.mkdtemp(prefix="bae-home-")
env = {k: v for k, v in os.environ.items() if not k.startswith("XDG_") or k == "XDG_RUNTIME_DIR"}
env["HOME"] = home
log = open(os.path.join(home, "mcp.log"), "w")
p = subprocess.Popen([bae, "mcp", *project, "--permission", "any-layer", "--no-autosave"], env=env,
                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True)
def send(m): p.stdin.write(json.dumps(m) + "\n"); p.stdin.flush()
def ask(n, method, params):
    send({"jsonrpc": "2.0", "id": n, "method": method, "params": params})
    for line in p.stdout:
        m = json.loads(line)
        if m.get("id") == n: return m
    sys.exit("BAE ended, see " + log.name)
ask(1, "initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}})
send({"jsonrpc": "2.0", "method": "notifications/initialized"})
source = open(script, encoding="utf-8").read()
answer = ask(2, "tools/call", {"name": "script_run", "arguments": {"source": source}})
p.stdin.close(); p.wait(30)
if "error" in answer: sys.exit(json.dumps(answer["error"]))
text = "\n".join(c.get("text", "") for c in answer["result"]["content"])
try: print((json.loads(text).get("output") or {}).get("result", text))
except ValueError: print(text)
```

**other_computer.py**

```python
#!/usr/bin/env python3
"""Makes an .aep look as if it came from another computer: footage paths below OLD are written as
paths below NEW, which must not be longer. usage: other_computer.py IN.aep OUT.aep OLD NEW
e.g. ... /tmp/a-long-enough-folder/src 'C:\\Users\\Joe\\Film'   or   '/Volumes/Raid/Film'"""
import json, re, sys
source, target, old, new = sys.argv[1:5]
windows = not new.startswith("/")
data = open(source, "rb").read()
def one(m):
    path = json.loads(m.group(1).decode("utf-8"))
    if not path.startswith(old): return m.group(0)
    path = new + path[len(old):]
    if windows: path = path.replace("/", "\\")
    text = json.dumps(path, ensure_ascii=False).encode("utf-8")
    room = len(m.group(1)) - len(text)          # the chunk keeps its length
    assert room >= 0, "NEW is too long for " + path
    return b'"fullpath":' + text + b" " * room
data = re.sub(rb'"fullpath":("(?:[^"\\]|\\.)*")', one, data)
if windows: data = data.replace(b'"platform":0', b'"platform":1')
open(target, "wb").write(data)
```

## Appendix B: what WebKitGTK can do

Tested as printed under Xvfb with WebKitGTK 2.52.6 (an earlier version of the same probe under a headless Weston as
well). `xvfb-run -a python3 view_probe.py`; twice with the same `PROBE_DATA=<folder>` shows whether `localStorage` is
kept; `noaccess` shows what fails without the two file switches.

**view_probe.py**

```python
#!/usr/bin/env python3
"""Asks WebKitGTK what BAE's extension bridge needs of a web view, and prints the answers.
Needs gir1.2-webkit2-4.1, python3-gi, gsettings-desktop-schemas. Runs under Xvfb or a headless Weston.
usage: view_probe.py [noaccess] [PICTURE.png]     noaccess: the two file switches as wry leaves them"""
import http.server, json, os, sys, tempfile, threading
import gi
gi.require_version("Gtk", "3.0"); gi.require_version("WebKit2", "4.1"); gi.require_version("Soup", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gio, GLib, Gtk, Soup, WebKit2
access = "noaccess" not in sys.argv
picture = next((a for a in sys.argv[1:] if a.endswith(".png")), None)
START = r"""
Object.defineProperty(Navigator.prototype, "platform", { get: function () { return "MacIntel"; } });
window.probe = {};
function tried(name, f) { try { probe[name] = f(); } catch (e) { probe[name] = "THROWS " + e; } }
async function later(name, f) { try { probe[name] = await f(); } catch (e) { probe[name] = "THROWS " + e; } }
function sync(path, body) { var x = new XMLHttpRequest(); x.open("POST", "bae-cep://localhost/token" + path, false); x.send(body); return x.status + " " + x.responseText; }
tried("synchronous call", function () { return sync("/echo", "h\u00e9llo \u6f22"); });
tried("synchronous call, 300 kB", function () { return sync("/size", new Array(300001).join("y")); });
tried("synchronous call, refused", function () { return sync("/fail", "x"); });
tried("ms for one call", function () { var t = performance.now(); for (var i = 0; i < 200; i++) sync("/echo", "1"); return ((performance.now() - t) / 200).toFixed(2); });
addEventListener("load", async function () {
  probe.platform = navigator.platform; probe.origin = String(self.origin); probe["module script"] = !!window.moduleLoaded;
  await later("asynchronous call", async function () { var r = await fetch("bae-cep://localhost/token/echo", { method: "POST", body: "async" }); return r.status + " " + await r.text(); });
  await later("file beside the page", function () { var x = new XMLHttpRequest(); x.open("GET", "data.json", false); x.send(); return x.responseText; });
  await later("other site without CORS", async function () { return await (await fetch("http://127.0.0.1:" + PORT + "/")).text(); });
  await later("canvas of a picture", function () { var c = document.createElement("canvas"), g = c.getContext("2d"); g.drawImage(document.images[0], 0, 0); return Array.from(g.getImageData(0, 0, 1, 1).data).join(); });
  await later("localStorage: runs so far", function () { var n = +(localStorage.runs || 0) + 1; localStorage.runs = n; return n; });
  document.querySelector("pre").textContent = JSON.stringify(probe, null, 1);
  await fetch("bae-cep://localhost/token/done", { method: "POST", body: JSON.stringify(probe) });
});
"""
class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.send_response(200); self.end_headers(); self.wfile.write(b"other site")
    def log_message(self, *_): pass
site = http.server.HTTPServer(("127.0.0.1", 0), Site)
threading.Thread(target=site.serve_forever, daemon=True).start()
home = os.environ.get("PROBE_DATA") or tempfile.mkdtemp(prefix="view-probe-")   # the same one twice: localStorage is kept
page = os.path.join(home, "page"); os.makedirs(page, exist_ok=True)
for name, text in {"index.html": '<body style="background:#234;color:#fff"><script type="module" src="m.js"></script><img src="p.png"><pre></pre>',
                   "m.js": "window.moduleLoaded = true;", "data.json": '{"a":1}'}.items():
    open(os.path.join(page, name), "w").write(text)
dot = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, False, 8, 8, 8); dot.fill(0xff8000ff)
dot.savev(os.path.join(page, "p.png"), "png", [], [])
context = WebKit2.WebContext(website_data_manager=WebKit2.WebsiteDataManager(base_data_directory=home + "/data", base_cache_directory=home + "/cache"))
context.get_security_manager().register_uri_scheme_as_secure("bae-cep")
def answer(request, status, text):
    raw = text.encode()
    r = WebKit2.URISchemeResponse.new(Gio.MemoryInputStream.new_from_bytes(GLib.Bytes.new(raw)), len(raw))
    r.set_status(status, None); r.set_content_type("text/plain; charset=utf-8")
    h = Soup.MessageHeaders.new(Soup.MessageHeadersType.RESPONSE); h.append("Access-Control-Allow-Origin", "*")
    r.set_http_headers(h); request.finish_with_response(r)
def called(request, *_):
    stream, body = request.get_http_body(), b""
    while stream and (part := stream.read_bytes(65536, None).get_data()): body += part
    path = request.get_uri().split("/token", 1)[1]
    if path == "/fail": return answer(request, 404, "not there")
    if path == "/size": return answer(request, 200, "%d bytes" % len(body))
    answer(request, 200, body.decode())
    if path == "/done": print(body.decode()); GLib.timeout_add(1000, finish)
def finish():
    window = top.get_window()
    if picture and window: Gdk.pixbuf_get_from_window(window, 0, 0, top.get_allocated_width(), top.get_allocated_height()).savev(picture, "png", [], [])
    print("on", type(Gdk.Display.get_default()).__name__, "WebKitGTK %d.%d.%d" % (WebKit2.get_major_version(), WebKit2.get_minor_version(), WebKit2.get_micro_version()))
    Gtk.main_quit()
context.register_uri_scheme("bae-cep", called)
scripts = WebKit2.UserContentManager()
scripts.add_script(WebKit2.UserScript.new("var PORT = %d;" % site.server_port + START, WebKit2.UserContentInjectedFrames.TOP_FRAME, WebKit2.UserScriptInjectionTime.START, None, None))
view = WebKit2.WebView(web_context=context, user_content_manager=scripts)
settings = view.get_settings()
settings.set_property("allow-file-access-from-file-urls", access)
settings.set_property("allow-universal-access-from-file-urls", access)
settings.set_property("user-agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15")
top = Gtk.Window(title="Panel"); top.set_default_size(420, 520); top.add(view); top.show_all()
view.load_uri(GLib.filename_to_uri(page + "/index.html"))
GLib.timeout_add_seconds(40, lambda: (print("no answer in 40 s"), Gtk.main_quit()))
Gtk.main()
```

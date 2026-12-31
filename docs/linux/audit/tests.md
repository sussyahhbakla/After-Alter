# Tests on Linux: audit notes

Read: `/home/user/wt/aa`, commits b2beb67 to 5f0a03c, on 2026-12-31. Machine: Ubuntu 24.04, 4 cores, 15 GB, no graphics
card, everything as root. Other jobs were running (load 5 to 10), so the times are on the high side.

- **[run]** I ran it here. **[read]** I read it in the code. **[count]** A script of mine counted it in the sources, with
  the `cfg` conditions applied.
- I was not allowed to build. Every [run] uses programs that were already there: the app, and the tests of bae-interop-ae,
  bae-text, bae-vector, bae-render, bae-effects and the library part of bae-media. All other crates have counts here, but
  neither results nor times.
- Those test programs and my copy of the app were built at about 08:39, before commit 5f0a03c. Where I used the app of
  5f0a03c, I say so.
- When I wrote this, the file was in no repository. Commit it together with the scripts of section 11.

## 1. In short

1. A quick gate of seven steps takes 106 s once everything is built, and it passes [run]. See section 7.
2. The container's software card takes another drawing path for shapes and text than a real card. The shim in section 4
   makes the program take the real card's path. Run both.
3. 516 tests are compiled out on Linux. The most useful 265 are the acceptance suite (233) and the command line suite (32).
4. Wayland, the file dialogs and movies can all be tested in this container. Working recipes are in section 6.
5. At least 13 tests fail on this machine. Section 8 lists them, so that a gate can tell them from new failures.

## 2. What there is [count]

352 test programs in 47 crates. Tests: Linux 7176, macOS 7563, Windows 7349. 102 are ignored on Linux.

| Crate | Programs | Linux | macOS | Windows | Ignored | Needs | Time here |
|---|---|---|---|---|---|---|---|
| bae-ui-motion | 1 | 1397 | 1399 | 1403 | 24 | card; `rustc` for one | not measured |
| bae-effects | 61 | 675 | 675 | 675 | 5 | card | over 20 min, section 12 |
| bae-shell (227 of them: acceptance suite) | 1 | 552 | 795 | 654 | 14 | card | not measured |
| bae-render | 41 | 489 | 498 | 494 | 10 | card | 3 min 15 s |
| bae-sync | 18 | 430 | 429 | 424 | 3 | | not measured |
| bae-interop-ae | 9 | 365 | 365 | 366 | 0 | | about 1 min |
| bae-media | 23 | 322 | 393 | 367 | 19 | card; for movies the decoder and `ffmpeg` | library part 16 to 20 s |
| bae-motion | 30 | 317 | 317 | 317 | 2 | | not measured |
| bae-model | 16 | 259 | 259 | 256 | 1 | | not measured |
| bae-ui | 1 | 238 | 239 | 239 | 0 | | not measured |
| bae-anim | 12 | 234 | 234 | 234 | 1 | | not measured |
| bae-aex-runner | 17 | 233 | 237 | 254 | 4 | never built here, see tests-9 | |
| bae-script | 3 | 184 | 184 | 184 | 1 | (a macro adds 14 more) | not measured |
| bae-interop-ai | 11 | 137 | 137 | 137 | 0 | | not measured |
| bae-text | 11 | 117 | 120 | 117 | 1 | card, fonts | 3 to 5 s |
| bae-aex | 3 | 114 | 118 | 114 | 6 | | not measured |
| bae-aex-host | 1 | 102 | 109 | 97 | 1 | | not measured |
| bae-vector | 11 | 101 | 104 | 103 | 1 | card | 1 s |
| bae-plugin | 10 | 98 | 98 | 98 | 2 | `cc`, `cargo` | not measured |
| bae-agent | 11 | 96 | 96 | 96 | 0 | | not measured |
| bae-hub | 6 | 75 | 75 | 76 | 1 | | not measured |
| bae-color | 5 | 69 | 69 | 69 | 0 | | not measured |
| bae-extendscript | 2 | 66 | 66 | 66 | 1 | | not measured |
| bae-platform | 1 | 62 | 63 | 61 | 2 | | not measured |
| bae-gpu | 10 | 52 | 54 | 60 | 0 | card | not measured |
| xtask | 1 | 51 | 52 | 47 | 0 | | not measured |
| bae-cep, bae-package, bae-host, bae-market | 1, 5, 1, 5 | 47, 45, 43, 41 | 47, 45, 43, 41 | 42, 44, 41, 41 | 1 | | not measured |
| bae-update | 3 | 31 | 36 | 38 | 1 | | not measured |
| bae (apps/bae/tests) | 5 | 14 | 46 | 14 | 0 | the built `bae` | not measured |

The other crates have 24 tests or fewer each.

Pictures and numbers from the real After Effects (26.2.1), all in the tree, nothing to install:

- `crates/bae-effects/tests/ae`: 1054 cases, 1022 files. Test `ae_golden`.
- `crates/bae-render/tests/ae`: 115 pictures and `blend_depths.txt` (36 modes, 223 colours, 2 depths). Test `ae_golden`.
- `crates/bae-text/tests/ae`: 127 layouts, 227 proportional, 182 styles, 3 optical. The layout comparison needs Arial.
- `crates/bae-vector/tests/ae/golden`: 21 files. `crates/bae-anim`: keyframes, expressions, transforms.
- `crates/bae-interop-ae/tests/aep`: 202 files, 93 of them packed projects. `crates/bae-media/tests/fixtures`: 64 files.
- `tests/projects/lottiefiles`: whole projects with 143 frames After Effects rendered, checked by
  `tools/linux/projects_check.py`.
- `tools/ae-compare` makes new pictures. It needs macOS and After Effects, so it is of no use here.

No test that runs by default asks the internet. Ignored ones that do: bae-update fetch.rs:431, bae-market github.rs:373 and
the decoder download (`crates/bae-media/src/component/install.rs:191`).

## 3. What is compiled out on Linux

### 3.1 The acceptance suite, `apps/bae/src/acceptance` (built in bae-shell)

It runs the real interface without a window: `Gui` in `mod.rs` is the shell without winit, `Script` answers file dialogs,
`Gui::menu` stands for the native menus, and widgets are found by their label. 227 run on Linux (14 ignored), 460 on macOS,
312 on Windows [count].

| Module | Condition in `mod.rs` | Tests | What is in the way on Linux [read] |
|---|---|---|---|
| timeline | 110, macOS and Windows | 25 | no system calls seen |
| menus | 67, macOS and Windows | 25 | branches for macOS already (menus.rs:45, 85, 596) |
| layout | 61, macOS and Windows | 9 | no system calls seen |
| timeline_marquee | 112, macOS and Windows | 4 | no system calls seen |
| shortcuts_dialog | 99, macOS and Windows | 4 | branches for macOS already (:197) |
| responsiveness | 90, macOS and Windows | 2 | not looked at closely |
| audio_preferences | inside the file | 1 | not looked at closely |
| files_flow | 50, macOS | 30 | `chflags` (:1241); folders of mode 0o555 need a user who is not root |
| startup | 104, macOS | 29 | Mac key chord (:227) |
| render_queue | 87, macOS | 25 | Mac key chord (:107), "Show in Finder" (:126-128, :606), mode 0o555 |
| layers | 59, macOS | 22 | not looked at closely |
| dialogs | 44, macOS | 17 | branches for macOS already (:53, :259) |
| release_001 | 84, macOS | 16 | the Mac shortcut column (:25, 156, 204, 258) |
| tools | 114, macOS | 10 | not looked at closely |
| i18n_retest, i18n_scan | 53, 55, macOS | 6, 1 | Mac key chords (:555, :249) |
| stress, soak | 106, 102, macOS | 5, 2 | not looked at closely |
| builtin_scripts | 35, Windows | 12 | not looked at closely |

Some ignored macOS tests use `hdiutil` and `diskutil`. Leave those out.

Running on Linux today: script_services 30, comp_navigation 14, import_preferences 15 (2 ignored), settings 9,
expression_preferences 8, says_why 7, switches_respond 7, project_keys 7, version_history 7, window_import_from_ae 7,
preference_controls 6, type_preferences 6, silent_commands 6 (all ignored), a11y_focus 5, ae_moves 5, one_undo 5,
preview_properties 5, quick_apply 4, vision 4, ae_import 3, cep 3, collab_faces 3, export_preferences 3,
memory_preferences 3, panel_parity 3, project_preferences 3, shortcut_sweep 3, viewer_clicks 3, and one or two each in
activity_log, ae_pictures, another_project, appearance_colors, appearance_preferences, audio_preferences, audio_stop,
camera_preferences, camera_tracker, classic_effects, essential_graphics, expression_coverage, layer_creation_preferences,
liquify, marker_label_preferences, media_panels, menus_over_panels, modal_text_edit, monkey, plugin_waits,
preview_preferences, preview_switches, render_autosave, render_templates, shape_anchor, text_orientation,
window_workspaces. Ignored: aex_commands, aex_examiner, corpus, first_use, project_playback, random_projects.

### 3.2 The command line suite, `apps/bae/tests/acceptance_cli.rs`

32 tests behind `#![cfg(target_os = "macos")]` in line 8: opening, broken files, rendering, packing, MCP editing with locks,
messages in both languages. I found nothing in it that needs a Mac: it starts `bae` and once `kill` (:68), and it already has
a `system_locale()` for other systems (:1672).

### 3.3 The rest

Section 13 has every place with its line. The largest groups:

- bae-media, 101 tests: video.rs 14, encode.rs 12, library.rs 8, trim_movie.rs 7, prores_movie.rs 3 and 39 in the library.
  The feature `movie-tests` (`crates/bae-media/Cargo.toml:91`) brings back 8 of them.
- bae-gpu: `surface_callbacks.rs` (line 10, macOS and Windows), `stopped_submissions.rs` (line 4, macOS),
  `shipped_shaders.rs` (line 5, Windows).
- bae-update: 8 in `tests/updating.rs`, 3 in the library.
- bae-shell outside the acceptance suite: mostly window code that exists only on the other systems.

## 4. The software card: what it hides, and how to see it

Mesa's lavapipe reports `DeviceType::Cpu`. The program and its tests then behave differently from a real card:

- `VectorBackend::for_adapter` (`crates/bae-vector/src/render.rs:288`) draws shapes and text on the processor. A real card
  gets Vello's compute shaders instead.
- The tests of that path skip themselves: `crates/bae-vector/tests/gpu.rs:18`, `crates/bae-text/tests/gpu.rs:15`,
  `crates/bae-vector/tests/evaluated.rs:134`, `crates/bae-vector/tests/cpu.rs:174`. The reason given is a crash of
  Windows' software card. Lavapipe does not crash [run].
- bae-effects allows four times the tolerance (`tests/common/mod.rs:31`) and tries fewer settings
  (`tests/integer_range.rs:46`).
- Edges of layers are read texel by texel. A real card samples them (`BAE_GPU_EDGES`, docs/BUILDING.md:63).

**The shim** (`pretend/card.c` in section 11) is a `libvulkan.so.1` that passes everything on to the real loader and only
changes the device type from processor to discrete card. `bae gpu-info` then says "Vulkan / discrete" and "software
rasterizer no" [run].

```sh
mkdir -p target/pretend_card && cc -shared -fPIC -o target/pretend_card/libvulkan.so.1 tools/linux/pretend_card/card.c -ldl
LD_LIBRARY_PATH=$PWD/target/pretend_card BAE_GPU_ADAPTER= <program or test>     # REAL_VULKAN=<path> if the loader is elsewhere
```

Results with it [run]:

- Shape and text tests (`gpu`, `cpu`, `evaluated`): 41 passed, none failed, 15 s. Ten of the text ones still skip for fonts.
- Whole projects, my older copy of the app: 140 of 143 frames match, and the same three fail as on the processor path
  (pucker, bloat, round offset path). Average difference 0.33 against 0.46. 111 s instead of 32 s, because every process
  compiles Vello's shaders.
- Whole projects, app of 5f0a03c, folders `shapes` and `shape-modifiers`: 20 of 20 match.

What it cannot show: faults of the NVIDIA, AMD or Intel drivers, real memory sizes, real speed.

## 5. Switches

| Variable | Use |
|---|---|
| `BAE_REQUIRE_GPU=1` | a test without a card fails instead of passing silently (`crates/bae-gpu/src/testing.rs:19, 68`). Always set it |
| `BAE_GPU_BACKEND=vulkan`, `BAE_GPU_ADAPTER=software` | choose lavapipe (`crates/bae-gpu/src/context.rs:13, 16`) |
| `VK_LOADER_DRIVERS_SELECT='*lvp*'` | the Vulkan loader leaves the other drivers alone |
| `BAE_HOME=<folder>` | settings, data, logs and crash reports go there. Always set it |
| `BAE_GPU_VALIDATION=0/1` | validation layer; on by default in debug builds |
| `BAE_GPU_MEMORY`, `BAE_FRAME_MEMORY`, `BAE_GPU_SIDE` | pretend a small card, small frames, a small largest picture |
| `BAE_LANG=en`, `BAE_FONTS=<folders>`, `BAE_LOG=warn` | language, extra fonts, log |
| `BAE_DEBUG_PANIC=ui` or `thread`, `BAE_DEBUG_LOSE_CARD` | crash on purpose, lose the card on purpose |
| `BAE_UPDATE_DOCS`, `BAE_UPDATE_AE_BASELINE` | write into the tree. Never set them in a gate |
| `BAE_CORPUS`, `BAE_DECODER_SAMPLES`, `BAE_AE_REF_DIR`, `BAE_AE_HEVC_DIR`, `BAE_SOAK_*`, `BAE_BENCH_*` | material for ignored tests |

libtest hides what passing tests print, so a test that skipped itself looks like a pass. Use `-- --show-output` and count
the lines with "skipping".

Proposed `tools/linux/test_env.sh`, to be sourced. I ran the same steps from my own scripts, but not this file, and
`build` needs cargo, which I could not use:

```sh
root=$(git rev-parse --show-toplevel)
export BAE_REQUIRE_GPU=1 BAE_GPU_BACKEND=vulkan BAE_GPU_ADAPTER=software VK_LOADER_DRIVERS_SELECT='*lvp*'
export BAE_HOME=$root/target/test-home TMPDIR=$root/target/test-tmp RUST_BACKTRACE=1
mkdir -p "$BAE_HOME" "$TMPDIR"
plain="python3 $root/tools/linux/offline.py --plain"      # no network, no file override of root; leave empty for a normal user
build() { cargo test --locked --no-run --message-format=json-render-diagnostics "$@" | python3 -c '
import json, sys
for l in sys.stdin:
    m = json.loads(l)
    if m.get("executable") and m["profile"]["test"]: print(m["executable"])' > "$root/target/programs.txt"; }
run() { local re=$1 e c; shift; for e in $(grep -E "$re" "${LIST:-$root/target/programs.txt}"); do
    c=$(echo "$e" | sed -E 's#.*/build/([^/]+)/.*#\1#')
    (cd "$root/crates/$c" && $plain "$e" "$@") || echo "$c $(basename "$e")" >> "$root/target/failed.txt"; done; }
card() { ( export LD_LIBRARY_PATH=$root/target/pretend_card BAE_GPU_ADAPTER=; "$@" ); }
```

Why run the built programs and not `cargo test -p` each time: cargo picks features by the packages named on the command
line, so `-p bae-render` alone can build other variants than the five crates together (docs/spec/ci.md says so). That costs
minutes and gigabytes. Always build the same set:

```sh
build -p bae-text -p bae-vector -p bae-render -p bae-effects -p bae-interop-ae     # 133 programs, 4 min, 16.4 GB [run by the coordinator]
```

## 6. Running and driving the program without a screen

### 6.1 No window at all [run]

```sh
bae --headless --smoke-test 3 P.aep                       # 0.7 s; BAE_SMOKE_SCREENSHOT=x.bmp saves the workbench as a picture
bae --headless P.aep                                      # 0.3 s; opens it and prints what is in it
bae export-json P.aep -o x.json                           # 0.3 s
bae render P.aep -c 'Eyes 1' --frame 3 -o f.png --json    # 0.55 s; exit 2 when an effect, footage or characters failed
```

More for the smoke test [read]: `BAE_SMOKE_SIZE=WxH`, `BAE_SMOKE_SCALE`, `BAE_SMOKE_PANELS=<panel>@WxH,...`,
`BAE_SMOKE_INVOKE='action{json},...'`, `BAE_SMOKE_POINTER='x,y,down|x,y,up|type:abc|key:Enter'`, `BAE_SMOKE_DEMO=1`.

### 6.2 MCP, the best way to ask what happened [run]

`bae mcp x.bae --create` speaks JSON-RPC over stdin and stdout, one message per line: ready after 0.3 s, 216 tools. Useful:
`script_run` (argument `source`, ExtendScript), `render_frame` (`comp`, `frame`, `scale`; there is no `time`), `prim_find`,
`selection_get` (selected layers and current frame). Example: `mcp_stdio.py`.

A running window has the same tools over HTTP on the loopback. Its address and token are in `mcp-endpoint.json` somewhere
below `BAE_HOME`. Send `Authorization: Bearer <token>`, `Accept: application/json, text/event-stream`, and hand back the
`Mcp-Session-Id` header. Example: class `Mcp` in `window_try.py`.

### 6.3 A window on X11 [run]

`tools/linux/window.sh`, or `window_try.py`: Xvfb, openbox, xdotool, state read back over MCP. 18 to 20 s. A click selects a
layer, Ctrl+D duplicates (0.5 s), Ctrl+Z takes it back (0.3 s), Page Down, Shift+Page Down, End and Home give frames 1, 11,
the last and 0, Space plays, Ctrl+S saves, Ctrl+Q ends with exit code 0, no crash report.

### 6.4 A window on Wayland [run]

`wayland_try.py`: Weston in a window of Xvfb (`weston --backend=x11 --renderer=pixman`, package `weston`), the program with
`WAYLAND_DISPLAY` set and `DISPLAY` unset, xdotool on the outer screen. 20 s. All keys above arrive, Ctrl+A selects both
layers, the program draws its own title bar.

Closer to the user is KWin 6. Another auditor runs it nested from an unpacked Arch root with
`dbus-run-session -- kwin_wayland --x11-display :N --width 1600 --height 1000 --no-lockscreen --no-global-shortcuts --socket bae-kwin`
(their script: `/tmp/claude-0/s/824852907853/scratchpad/run/kwin.sh`). I did not run that.

### 6.5 File dialogs [run]

`fake_portal.py` stands in for the desktop's file chooser (`org.freedesktop.portal.FileChooser`). It logs each request and
answers with the next queued path, or "cancel". It needs `python3-dbus` and `python3-gi` and runs inside `dbus-run-session`.
With it (`dialogs_try.py`), Ctrl+Shift+S asked after 0.1 s and the .aep was written 0.15 s later, and Ctrl+O opened another
project. The log also shows what the desktop is told: parent window, name, folder and filters. The filters list lower-case
endings only and name no current one, so saving an .aep starts with "BAE Project (*.bae)". What KDE makes of that is not
checked.

### 6.6 Movies [run]

The decoder component (FFmpeg 8.1.3 libraries, pinned by hash) installs into a private `BAE_HOME` in 4 s from GitHub. After
that `movies_try.py` needs 16 s. It imports 12 fixture movies through a script, compares one frame of each with FFmpeg's own
decode, writes every format and reads it back with ffprobe. Ten movies agree (average difference 0 to 0.4), the two ProRes
ones do not: see tests-6. Written correctly: H.264, HEVC, both also in .mov, Animation, all six ProRes kinds, GIF, WAV,
AIFF, PSD, EXR. Refused: AVI, M4A, MP3 (see media-7 and media-10 in media.md). The container's `ffmpeg` is 6.1.1; the user
has 8.1.2.

### 6.7 Buttons by name

The window publishes its widgets through AT-SPI (`crates/bae-shell/Cargo.toml:62`), so a script could find a button by its
label. That needs `at-spi2-core` and `gir1.2-atspi-2.0`. I did not get to try it.

### 6.8 Traps

- Start with a project. Without one the Home screen covers the workspace and swallows keys.
- Press Return first: the notice about missing fonts is modal and swallows keys.
- The title changes before a project has finished opening. Wait for MCP to answer with the new layers.
- Ctrl+Q with changes asks whether to save.
- Do not pipe the program into `head`: a closed pipe makes it panic, write a crash report and say at the next start that the
  previous session crashed [run]. That is a small fault of the program itself.
- Without a sound card every start prints ALSA errors, even `--version`. Filter them.

## 7. The gates

### Quick: 106 s [run], after every change

| Step | Command (after `. tools/linux/test_env.sh`) | Time |
|---|---|---|
| program | `bae --version`, the smoke test and `bae render` of 6.1 | 1.5 s |
| whole projects | `python3 tools/linux/projects_check.py` | 32 to 48 s |
| .aep | `run '/bae-interop-ae/.*/(aep\|aep_layout\|import\|versions\|write_aep\|update_aep\|format)-' -q` | 16.5 s, 249 tests |
| renderer pictures | `run '/bae-render/.*/ae_golden-' -q` | 4.7 s |
| text and shapes | `run '/bae-(text\|vector)/.*/(ae_\|cpu\|graph\|faux\|animators\|font_fallback)' -q` | 2.1 s, 36 tests |
| the same as a real card | `card run '/bae-(text\|vector)/.*/(gpu\|cpu\|evaluated)-' -q` | 15 s, 41 tests |
| window | `window_try.py` | 18 s |

(In the table `\|` stands for `|`.) My draft is `quick.sh` in section 11. Its first two steps used the app of 5f0a03c: 143 of
143 frames matched. Its window step used my older copy, and it only reports: make it compare and fail.

### By area

```sh
# Projects and presets
run '/bae-interop-ae/'                                                     # about 1 min, edit_aep 33 s of it
cargo test --locked -p bae-import -p bae-interop-psd -p bae-interop-ai     # 154 tests, not measured
python3 tools/linux/projects_check.py                                      # 32-48 s

# Effects
run '/bae-effects/.*/ae_golden-'                                           # 203 s, After Effects' own pictures
run '/bae-effects/.*/bae_effects-'                                         # 71 s, 2.5 GB of memory
run '/bae-effects/.*/blur-'                                                # 173 s
run '/bae-effects/.*/color-'                                               # 157 s
run '/bae-effects/.*/ink-' --skip an_input_cropped_to_the_ink_draws_the_same                   # 85 s with it
run '/bae-effects/.*/integer_range-' --skip effects_cut_off_what_8_and_16_bpc_cannot_hold      # 351 s with it
run '/bae-effects/.*/pool_reuse-'                                          # over 150 s, had not finished
grep '/bae-effects/' target/programs.txt | grep -vE '/(ae_golden|bae_effects|blur|color|ink|integer_range|pool_reuse)-' > target/rest.txt
LIST=target/rest.txt run . --skip what_is_around_an_image_does_not_show --skip effects_get_all_of_a_picture
                                                                           # about 2.5 min for the 35 that had finished

# Renderer
run '/bae-render/.*/(ae_golden|bae_render)-'                               # 30 s
run '/bae-render/.*/kept_pictures-' --skip look_the_same --skip hands_it_on    # 96 s with them; the skips are too wide, see section 8
grep '/bae-render/' target/programs.txt | grep -vE '/(ae_golden|bae_render|kept_pictures)-' > target/rest.txt
LIST=target/rest.txt run . --skip pictures_beyond_the_cards_memory         # about 70 s

# Shapes and text, both ways
run '/bae-(text|vector)/' --show-output                                    # 5 s; two known failures
card run '/bae-(text|vector)/.*/(gpu|cpu|evaluated)-' --show-output        # 15 s
python3 tools/linux/projects_check.py --bae <a wrapper that sets the variables of section 4>   # 111 s

# Media (the first line needs GitHub, so not through offline.py)
export BAE_HOME=$PWD/target/movie-home
cargo test --locked -p bae-media --lib -- --ignored the_component_is_downloaded    # 4 s
cargo test --locked -p bae-media --features movie-tests                            # not measured
python3 movies_try.py target/debug/bae $PWD/crates/bae-media/tests/fixtures target/movies    # 16 s

# Scripts and interface, none of it measured
cargo test --locked -p bae-extendscript -p bae-script                      # 250 tests
cargo test --locked -p bae-ui -p bae-ui-motion                             # 1635 tests
cargo test --locked -p bae-shell acceptance::                              # 227 tests; about 3 min on upstream's Mac
cargo test --locked -p bae-shell -- --skip acceptance::                    # 325 tests
cargo test --locked -p bae                                                 # 14 tests

# Desktop
python3 offline.py --plain python3 window_try.py P.aep                     # 18 s, X11
python3 offline.py --plain python3 wayland_try.py P.aep                    # 20 s, Wayland
dbus-run-session -- python3 offline.py --plain python3 dialogs_try.py      # 35 s

# Package
cargo xtask dist && tools/linux/start_check.sh dist/BAE-<version>-x86_64-linux.tar.gz target/start     # not measured
```

### Full, before a new version goes to the user

1. `cargo fmt --all --check`, then `cargo clippy --workspace --exclude bae-aex-runner --all-targets --locked -- -D warnings`
   (upstream's Linux command, docs/spec/ci.md:50), then `python3 -m unittest discover -s tools/ci`.
2. Every area above, in that order.
3. The remaining crates in three groups:
   - `-p bae-model -p bae-motion -p bae-anim -p bae-color -p bae-track -p bae-package -p bae-app -p bae-catalog -p bae-prefs -p bae-i18n -p bae-delta -p bae-actions`
   - `-p bae-sync -p bae-hub -p bae-agent -p bae-host -p bae-market -p bae-update -p bae-platform -p bae-ipc`
   - `-p bae-plugin -p bae-plugin-sdk -p bae-aex -p bae-aex-host -p bae-cep -p bae-gpu -p bae-ui-collab -p bae-ui-market -p bae-vision -p xtask`
4. The package on X11 and Wayland, then on a CachyOS system.

**Disk.** A test program is about 123 MB, so all 352 need roughly 43 GB, and 12 GB were free. Build one group, run it, delete
its programs, go on: `find target/debug/build/bae-<crate> -type f -perm -u+x -size +20M -delete` (not tried; cargo should
link them again when asked). `CARGO_INCREMENTAL=0` saves the 8 GB of `target/debug/incremental`, but probably rebuilds our
own crates once.

**Time.** The measured part is about 30 minutes, 20 of them bae-effects. Upstream's whole workspace takes 69 minutes on
Windows with a software card, 34 of them bae-effects.

**Release build.** It aborts on a panic (`Cargo.toml:356`), while all tests run with unwinding. Whatever relies on catching
a panic behaves differently there, so the window and package checks must use the release build.

## 8. Failures known here [run]

| Test | Where | What happens | What is known |
|---|---|---|---|
| soft_, hard_, opaque_pictures_look_the_same; pictures_as_far_as_their_edges_look_the_same; pictures_of_16_bits_look_the_same | bae-render kept_pictures.rs:338 | 0.1245/255 off, none allowed | exactly 2^-11, the last bit of a half float: rounding of the software card. Same with the shim |
| a_comp_that_shows_one_picture_hands_it_on | bae-render kept_pictures.rs:447 | 0.0085/255 off | smaller still |
| pictures_beyond_the_cards_memory_are_drawn_a_few_at_a_time | bae-render pictures.rs:133 | 8 pictures kept in memory, 12 expected | all frames before that are right, even after the files are deleted. Cause not found |
| what_is_around_an_image_does_not_show | bae-effects deep_glow.rs:496 | 0.0011 off, 0.001 allowed | probably the software card's sampling |
| an_input_cropped_to_the_ink_draws_the_same (was _3: the three share the list of effects) | bae-effects ink.rs:489 | Smart Blur 0.0071 off, 1.8 of 255 levels | cause not found, worth a look |
| effects_cut_off_what_8_and_16_bpc_cannot_hold | bae-effects integer_range.rs:115 | Bezier Warp leaves values between two levels in 8 bit | cause not found: software card or Vulkan? |
| effects_get_all_of_a_picture | bae-effects kept_pictures.rs:113 | Box Blur: 3104 pixels with other bits | wants identical bits; probably rounding, not proven |
| vertical_columns_keep_punctuation_and_combined_digits_together | bae-text layout.rs:460 | too few lines (:473) | after "ICU4X data error: No segmentation model for complex script". Cause not found |
| instances_are_as_wide_and_as_large_as_in_after_effects | bae-text named_instances.rs:58 | "NotoSansSyriac-Thin is not found" | Ubuntu's font has no such instance |

Only as root: `a_read_only_file_is_refused_before_rendering` (`crates/bae-media/src/movie_file.rs:403`) fails as root and
passes with `offline.py --plain` [run]. By reading, three more should: `crates/bae-host/src/file_error.rs:558` (it asks
`USER`, which is empty here), `crates/bae-sync/src/dir.rs:7737`, `apps/bae/src/sharing_followups.rs:235`. The backup test in
`crates/bae-interop-ae/tests/update_aep.rs:175` looks alike but passes as root [run], because the program reads the mode
itself (`src/aep/update/backups.rs:29`).

## 9. The gaps

**tests-1, 265 tests of everyday work are switched off (major, M).** Places and obstacles: 3.1 and 3.2. macOS runs all of them,
Windows 312 of the acceptance suite. Order: acceptance_cli.rs; the six modules Windows already runs; then dialogs, layers,
tools, stress, startup, render_queue, files_flow, release_001. Use `cfg!(target_os = "macos")` for chords, as menus.rs does,
instead of copies. Watch out: files_flow and render_queue need `--plain`.

**tests-2, the real card's drawing path is skipped (major, S).** Section 4. Add `tools/linux/pretend_card/card.c`, use `card` in
the gates, and turn the skips in the four test files into a skip for Windows only: Vello runs on lavapipe.

**tests-3, nothing tests Wayland (major, S).** `tools/linux/start_check.sh:14` and `tools/linux/window.sh:51` unset
`WAYLAND_DISPLAY`. Add a `--wayland` switch to both, as in 6.4. The gate should cover start, keys, a dialog, copy and paste,
resizing, a floating panel and quitting; then the same under KWin 6, with a scale of 1.25 or 1.5, which Weston does not
offer in the same way.

**tests-4, movie tests are off or missing (major, M).** 3.3 and 6.6. Turn `movie-tests` on in the gate, with the component in a
`BAE_HOME` of its own. The three decoder tests that are ignored for lack of it pass [run]. Then open video.rs, encode.rs,
trim_movie.rs and library.rs for Linux: they make their movies with the Mac's or Windows' encoders, so give them the fixture
files or BAE's own writer. Repeat exports with FFmpeg 8.

**tests-5, file dialogs are untested (minor, S).** `crates/bae-shell/Cargo.toml:85` uses the desktop portal,
`apps/bae/src/shell/dialogs.rs:69` opens it. macOS and Windows call their own dialogs. Recipe in 6.5. Cover Open, Save As,
Import with several files, the render output, Cancel, names with spaces and Chinese letters, and no portal at all: then the
library tries `zenity`, and without that nothing happens on screen.

**tests-6, ProRes ignores the file's colour tag (minor, S, not in media.md).** BAE's own ProRes reader is used on Windows and
Linux. It takes the matrix from the frame header (`crates/bae-media/src/prores.rs:76, 126`), and
`crates/bae-media/src/mov_animation.rs:1022` takes the other colour tags from there too. The `colr` atom is read for
Animation movies only (:989). Files FFmpeg writes say "unspecified" in the header, so the picture size decides: BT.601 below
HD. Measured against the source pixels [run, `colors_try.py`]: 640x360 made and tagged BT.709 is 7.4 levels off on average, 23
at most; 1920x1080 tagged BT.601 is 7.1 off. The fixture `prores4444-alpha.mov` is 2.5 off, FFmpeg 0.4. H.264 with the same
tags is right. Fix: use `colr` when the header is silent. macOS uses the system's decoder.

**tests-7, tests that fail here hide new failures (minor, S).** Section 8. Keep `tools/linux/known_failures.txt` (name, reason).
The gate fails on any other failure, and also when a listed test passes, so that the list shrinks.

**tests-8, silent passes (minor, S).** Section 5. Without Arial 8 text programs or tests skip
(`crates/bae-text/tests/ae_layouts.rs:78`, `gpu.rs:167` and others), so the comparison with After Effects' line layout does
not run. Ubuntu's package is `ttf-mscorefonts-installer`; I did not try its download.

**tests-9, window surface, updates, plug-in runner (minor, M).** `surface_callbacks.rs` checks that losing or resizing a window's
surface does not crash; it needs a small winit window on X11 and Wayland. The updater tests wait until updates exist on
Linux. `bae-aex-runner` was never built here, and docs/spec/ci.md:53 says it builds only on Windows and macOS, so its 233
counted tests are not proven to compile.

**tests-10, no one command (minor, M).** docs/spec/ci.md:14 describes `.github/workflows/linux.yml`, which is not in our tree; it
exists in the branches pr/2752, pr/2752m and cachy of `/home/user/port/up`. `tools/ci/system_libraries.py:64` refuses Linux
programs. Write `tools/linux/check.sh quick|<area>|full` from section 7. A job on GitHub is possible, but a private
repository has limited free minutes, so ask the owner first.

## 10. Upstream's own checks (`/home/user/port/up/.github/workflows`)

- **ci-fast.yml**, Windows: unit tests of `tools/ci` and `tools/git`, `node --test crates/bae-cep/tests/node.test.cjs`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --locked <changed crates> -- --skip acceptance::`
  with `BAE_GPU_VALIDATION=0`.
- **ci.yml**, macOS and Windows: `cargo fmt --all --check`; clippy; `cargo test --workspace --locked --no-fail-fast`; bae-ui,
  bae-ui-motion, bae-shell and bae each alone; one wgpu and one set of font crates (`cargo tree`);
  `cargo xtask size`; `bae --headless --smoke-test 30`; a crash on purpose; `cargo xtask dist --no-build`; a second pass with
  `BAE_GPU_VALIDATION=1`; 33 window tests on Windows (`tools/windows/run_all.py`, Win32 only).
- **Linux**: no workflow runs tests there. linux.yml only builds the package and starts it on three Ubuntu versions.
- Movies on Linux: docs/BUILDING.md:45.

## 11. Scripts

As I ran them. `S` at the top is my scratch folder, and `$S/bae` was a copy of the built program: change both.
The two projects used by the window scripts are in the tree as: crates/bae-interop-ae/tests/aep/settings.aep.gz crates/bae-interop-ae/tests/aep/eyes.aep.gz 

### offline.py

```python
#!/usr/bin/env python3
"""Runs a program without any network but the loopback; --plain: without root's right to
read and write what file modes forbid; --readonly DIR: with DIR mounted read-only.
Usage: offline.py [--plain] [--readonly DIR]… cmd args…"""
import ctypes, fcntl, os, socket, struct, subprocess, sys
args = sys.argv[1:]
plain, readonly = False, []
while args and args[0].startswith("--"):
    if args[0] == "--plain":
        plain = True; args = args[1:]
    elif args[0] == "--readonly":
        readonly.append(args[1]); args = args[2:]
    else:
        break
os.unshare(os.CLONE_NEWNET | (os.CLONE_NEWNS if readonly else 0))
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
SIOCGIFFLAGS, SIOCSIFFLAGS, IFF_UP = 0x8913, 0x8914, 1
flags = struct.unpack("16sh14x", fcntl.ioctl(s, SIOCGIFFLAGS, struct.pack("16sh14x", b"lo", 0)))[1]
fcntl.ioctl(s, SIOCSIFFLAGS, struct.pack("16sh14x", b"lo", flags | IFF_UP))
s.close()
if readonly:
    subprocess.run(["mount", "--make-rprivate", "/"], check=True)
    for d in readonly:
        subprocess.run(["mount", "--bind", d, d], check=True)
        subprocess.run(["mount", "-o", "remount,bind,ro", d], check=True)
    os.chdir(os.getcwd())
if plain:
    libc = ctypes.CDLL(None, use_errno=True)
    for cap in (1, 2):  # CAP_DAC_OVERRIDE, CAP_DAC_READ_SEARCH
        if libc.prctl(24, cap, 0, 0, 0):
            raise OSError(ctypes.get_errno(), "prctl")
os.execvp(args[0], args)

```

### pretend/card.c

```c
/* Test aid: a libvulkan.so.1 that hands everything on to the real loader, but says of a
 * processor that draws (lavapipe) that it is a graphics card. So the code for real cards runs
 * on a machine without one. Build: cc -shared -fPIC -o libvulkan.so.1 card.c -ldl
 * Use: LD_LIBRARY_PATH=<its folder> <program> */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef void (*Fn)(void);
typedef Fn (*Gipa)(void *, const char *);
typedef void (*Props)(void *, void *);
static Props next1, next2;
static Gipa real(void) {
  static Gipa g;
  if (!g) {
    const char *at = getenv("REAL_VULKAN");
    void *h = dlopen(at ? at : "/usr/lib/x86_64-linux-gnu/libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (h) g = (Gipa)dlsym(h, "vkGetInstanceProcAddr");
    if (!g) abort();
  }
  return g;
}
/* VkPhysicalDeviceProperties: apiVersion, driverVersion, vendorID, deviceID, deviceType */
static void card(uint32_t *p) { if (p[4] == 4 /* CPU */) p[4] = 2 /* discrete */; }
static void one(void *d, void *p) { next1(d, p); card(p); }
static void two(void *d, void *p) { next2(d, p); card((uint32_t *)((char *)p + 16)); }
Fn vkGetInstanceProcAddr(void *instance, const char *name) {
  Fn f = real()(instance, name);
  if (!f) return f;
  if (!strcmp(name, "vkGetPhysicalDeviceProperties")) { next1 = (Props)f; return (Fn)one; }
  if (!strcmp(name, "vkGetPhysicalDeviceProperties2") || !strcmp(name, "vkGetPhysicalDeviceProperties2KHR")) {
    next2 = (Props)f; return (Fn)two;
  }
  return f;
}

```

### fake_portal.py

```python
#!/usr/bin/python3.12
"""A stand-in for the desktop's file chooser (org.freedesktop.portal.FileChooser), for tests without a desktop.
Every call is written to LOG as one line of JSON; the answer is the next line of ANSWERS: a path, several paths with
tabs between them, or "cancel". No line there: cancelled.   fake_portal.py ANSWERS LOG
Needs python3-dbus and python3-gi; runs in the session bus of `dbus-run-session`."""
import json, os, sys, urllib.parse
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
answers, log = sys.argv[1:3]
DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
def plain(v):
    if isinstance(v, dbus.Array) and v.signature == "y": return bytes(v).rstrip(b"\0").decode(errors="replace")
    if isinstance(v, dict): return {str(k): plain(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)): return [plain(x) for x in v]
    if isinstance(v, dbus.Boolean): return bool(v)
    if isinstance(v, int): return int(v)
    return str(v)
class Request(dbus.service.Object):
    @dbus.service.signal("org.freedesktop.portal.Request", signature="ua{sv}")
    def Response(self, code, results): pass
    @dbus.service.method("org.freedesktop.portal.Request")
    def Close(self): pass
class Chooser(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, interface, name): return dbus.UInt32(4)
    def answer(self, kind, parent, title, options, sender):
        path = "/org/freedesktop/portal/desktop/request/%s/%s" % (sender[1:].replace(".", "_"), options.get("handle_token", "t"))
        lines = open(answers).read().splitlines() if os.path.exists(answers) else []
        said = lines[0] if lines else "cancel"
        open(answers, "w").write("\n".join(lines[1:]) + ("\n" if lines[1:] else ""))
        with open(log, "a") as f: f.write(json.dumps({"call": kind, "parent": str(parent), "title": str(title), "options": plain(options), "answer": said}, ensure_ascii=False) + "\n")
        request = Request(bus, path)
        def respond():
            if said == "cancel": request.Response(dbus.UInt32(1), dbus.Dictionary({}, signature="sv"))
            else:
                uris = dbus.Array(["file://" + urllib.parse.quote(p) for p in said.split("\t")], signature="s")
                request.Response(dbus.UInt32(0), dbus.Dictionary({"uris": uris}, signature="sv"))
            request.remove_from_connection(); return False
        GLib.timeout_add(100, respond)
        return dbus.ObjectPath(path)
    @dbus.service.method("org.freedesktop.portal.FileChooser", in_signature="ssa{sv}", out_signature="o", sender_keyword="sender")
    def OpenFile(self, parent, title, options, sender=None): return self.answer("OpenFile", parent, title, options, sender)
    @dbus.service.method("org.freedesktop.portal.FileChooser", in_signature="ssa{sv}", out_signature="o", sender_keyword="sender")
    def SaveFile(self, parent, title, options, sender=None): return self.answer("SaveFile", parent, title, options, sender)
name = dbus.service.BusName("org.freedesktop.portal.Desktop", bus)
Chooser(bus, "/org/freedesktop/portal/desktop")
print("ready", flush=True)
GLib.MainLoop().run()

```

### window_try.py

```python
"""Opens the program on a display of its own and works it: keys and mouse through xdotool, the
state read back through the window's own MCP endpoint. Run inside offline.py (no network)."""
import glob, json, os, subprocess, sys, time, urllib.request
S = "/tmp/claude-0/s/824852907853/scratchpad/tests"; D = ":78"; home = f"{S}/home-window"
subprocess.run(["rm", "-rf", home]); os.makedirs(home); os.makedirs(f"{S}/shots", exist_ok=True)
env = dict(os.environ, DISPLAY=D, BAE_HOME=home, VK_LOADER_DRIVERS_SELECT="*lvp*", BAE_LANG="en", RUST_BACKTRACE="1")
env.pop("WAYLAND_DISPLAY", None)
x = subprocess.Popen(["Xvfb", D, "-screen", "0", "1600x1000x24", "-dpi", "96"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1); wm = subprocess.Popen(["openbox"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
t0 = time.time(); bae = subprocess.Popen([f"{S}/bae", *sys.argv[1:]], env=env, stdout=open(f"{S}/out/window.log", "w"), stderr=subprocess.STDOUT)
def do(*a): return subprocess.run(["xdotool", *map(str, a)], env=env, capture_output=True, text=True).stdout.strip()
def shot(n): subprocess.run(["import", "-window", "root", f"{S}/shots/{n}.png"], env=env); return n
class Mcp:
    session = None; n = 0
    def at(self):
        for f in glob.glob(home + "/**/mcp-endpoint.json", recursive=True): return json.load(open(f))
    def ask(self, method, params):
        at = self.at(); self.n += 1; body = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"): body["id"] = self.n
        head = {"Authorization": "Bearer " + at["token"], "Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.session: head["Mcp-Session-Id"] = self.session
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(urllib.request.Request(at["url"], json.dumps(body).encode(), head), timeout=60) as r:
            self.session = r.headers.get("Mcp-Session-Id") or self.session; d = r.read()
        return json.loads(d) if d.strip() else None
    def tool(self, name, **a):
        if not self.session:
            self.ask("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}); self.ask("notifications/initialized", {})
        r = self.ask("tools/call", {"name": name, "arguments": a}).get("result", {})
        return "".join(c.get("text", "") for c in r.get("content", []))
m = Mcp()
try:
    w = ""
    while not w and time.time() - t0 < 60:
        w = (do("search", "--onlyvisible", "--pid", bae.pid) or "").split("\n")[0]; time.sleep(.1)
    print("window", w, "after", round(time.time() - t0, 2), "s; title", do("getwindowname", w))
    do("windowsize", w, 1600, 1000, "windowmove", w, 0, 0, "windowfocus", w)
    while not m.at() and time.time() - t0 < 60: time.sleep(.1)
    print("endpoint after", round(time.time() - t0, 2), "s:", {k: (v if k != "token" else "…") for k, v in m.at().items()})
    layers = lambda: [l["path"].split("/")[-1] for l in json.loads(m.tool("prim_find", prim_type="Layer", limit=50))["matches"]]
    def until(what, seconds=8):
        end = time.time() + seconds; t = time.time()
        while time.time() < end:
            if what(): return round(time.time() - t, 2)
            time.sleep(.05)
        return "NOT within %s s" % seconds
    time.sleep(3); do("key", "Return"); time.sleep(.6); shot("1-open"); print("layers", layers())
    do("mousemove", 200, 795+18); do("click", 1); time.sleep(.6); print("selection", json.loads(m.tool("selection_get")).get("layers"))
    before = layers(); do("key", "--clearmodifiers", "ctrl+d"); print("ctrl+d: another layer after", until(lambda: len(layers()) == len(before) + 1), layers())
    do("key", "--clearmodifiers", "ctrl+z"); print("ctrl+z: back after", until(lambda: layers() == before))
    do("key", "--clearmodifiers", "t"); time.sleep(.6); shot("2-t")
    do("key", "--clearmodifiers", "Page_Down"); time.sleep(.6); print("frame after Page Down", json.loads(m.tool("selection_get")).get("frame"))
    do("key", "--clearmodifiers", "shift+Page_Down"); time.sleep(.6); print("frame after Shift+Page Down", json.loads(m.tool("selection_get")).get("frame"))
    do("key", "--clearmodifiers", "End"); time.sleep(.6); print("frame after End", json.loads(m.tool("selection_get")).get("frame"))
    do("key", "--clearmodifiers", "Home"); time.sleep(.6); print("frame after Home", json.loads(m.tool("selection_get")).get("frame"))
    do("key", "--clearmodifiers", "space"); time.sleep(3); do("key", "--clearmodifiers", "space"); time.sleep(.5); shot("3-played"); print("frame after 3 s of preview", json.loads(m.tool("selection_get")).get("frame"))
    do("key", "--clearmodifiers", "ctrl+s"); time.sleep(1.5); shot("4-saved")
finally:
    do("key", "Escape"); time.sleep(.3)
    t = time.time(); do("windowfocus", w); do("key", "--clearmodifiers", "ctrl+q"); time.sleep(1.5); shot("5-ctrl-q")
    try: print("ended with", bae.wait(8))
    except subprocess.TimeoutExpired: print("still open (a question?)"); bae.terminate(); print("terminated:", bae.wait(20))
    for p in (wm, x): p.terminate(); p.wait()
    print("crash reports", glob.glob(home + "/logs/crashes/*"), "in all", round(time.time() - t0, 1), "s")

```

### wayland_try.py

```python
"""The program as a Wayland client (no X11 for it at all): Weston in a window of a virtual X screen, worked with xdotool
through that X screen; what happened is read back through the program's MCP endpoint. Run inside offline.py."""
import glob, json, os, subprocess, sys, time, urllib.request
S = "/tmp/claude-0/s/824852907853/scratchpad/tests"; D = ":79"; home = f"{S}/home-way"; run = f"{S}/run-way"
subprocess.run(["rm", "-rf", home, run]); os.makedirs(home); os.makedirs(run, 0o700); os.makedirs(f"{S}/shots", exist_ok=True)
xenv = dict(os.environ, DISPLAY=D, XDG_RUNTIME_DIR=run); xenv.pop("WAYLAND_DISPLAY", None)
env = dict(os.environ, WAYLAND_DISPLAY="tests-way", XDG_RUNTIME_DIR=run, BAE_HOME=home, VK_LOADER_DRIVERS_SELECT="*lvp*", BAE_LANG="en", RUST_BACKTRACE="1", XDG_SESSION_TYPE="wayland"); env.pop("DISPLAY", None)
open(f"{run}/weston.ini", "w").write("[core]\nidle-time=0\n[shell]\nlocking=false\npanel-position=none\nbackground-color=0xff202020\n")
x = subprocess.Popen(["Xvfb", D, "-screen", "0", "1600x1000x24", "-dpi", "96"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1)
wl = subprocess.Popen(["weston", "--backend=x11", "--renderer=pixman", "--width=1600", "--height=1000", "--socket=tests-way", f"--config={run}/weston.ini"], env=xenv, stdout=open(f"{S}/out/weston.log", "w"), stderr=subprocess.STDOUT)
while not os.path.exists(f"{run}/tests-way"): time.sleep(.05)
time.sleep(.5); t0 = time.time(); bae = subprocess.Popen([f"{S}/bae", *sys.argv[1:]], env=env, stdout=open(f"{S}/out/way.log", "w"), stderr=subprocess.STDOUT)
def do(*a): return subprocess.run(["xdotool", *map(str, a)], env=xenv, capture_output=True, text=True).stdout.strip()
def shot(n): subprocess.run(["import", "-window", "root", f"{S}/shots/way-{n}.png"], env=xenv)
class Mcp:
    session = None; n = 0
    def at(self):
        for f in glob.glob(home + "/**/mcp-endpoint.json", recursive=True): return json.load(open(f))
    def ask(self, method, params):
        at = self.at(); self.n += 1; body = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"): body["id"] = self.n
        head = {"Authorization": "Bearer " + at["token"], "Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.session: head["Mcp-Session-Id"] = self.session
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(urllib.request.Request(at["url"], json.dumps(body).encode(), head), timeout=60) as r:
            self.session = r.headers.get("Mcp-Session-Id") or self.session; d = r.read()
        return json.loads(d) if d.strip() else None
    def tool(self, name, **a):
        if not self.session:
            self.ask("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}); self.ask("notifications/initialized", {})
        r = self.ask("tools/call", {"name": name, "arguments": a}).get("result", {})
        return "".join(c.get("text", "") for c in r.get("content", []))
m = Mcp()
def until(what, seconds=8):
    t = time.time()
    while time.time() - t < seconds:
        if what(): return round(time.time() - t, 2)
        time.sleep(.05)
    return "NOT within %s s" % seconds
try:
    while not m.at() and time.time() - t0 < 60 and bae.poll() is None: time.sleep(.1)
    print("endpoint after", round(time.time() - t0, 2), "s"); time.sleep(4); shot("1-open")
    layers = lambda: [l["path"].split("/")[-1] for l in json.loads(m.tool("prim_find", prim_type="Layer", limit=50))["matches"]]
    frame = lambda: json.loads(m.tool("selection_get")).get("frame")
    do("mousemove", 800, 500); do("key", "Return"); time.sleep(.8); shot("2-return"); print("layers", layers())
    print("frame", frame())
    for keys in ("Page_Down", "shift+Page_Down", "End", "Home"): do("key", keys); time.sleep(.7); print("frame after", keys, frame())
    before = layers(); do("key", "ctrl+a"); time.sleep(.5); print("selected by Ctrl+A", json.loads(m.tool("selection_get")).get("layers"))
    do("key", "ctrl+d"); print("ctrl+d: more layers after", until(lambda: len(layers()) > len(before)), len(layers()))
    do("key", "ctrl+z"); print("ctrl+z: back after", until(lambda: layers() == before)); shot("3-end")
finally:
    t = time.time(); do("key", "ctrl+q"); time.sleep(1.5); shot("4-ctrl-q")
    try: print("ended with", bae.wait(8))
    except subprocess.TimeoutExpired: print("still open (a question?)"); bae.terminate(); print("terminated:", bae.wait(20))
    for p in (wl, x): p.terminate(); p.wait()
    print("crash reports", glob.glob(home + "/**/crashes/*", recursive=True), "in all", round(time.time() - t0, 1), "s")

```

### dialogs_try.py

```python
"""Save As and Open through the stand-in file chooser, in a real window on X11. Run: dbus-run-session -- python3 offline.py … dialogs_try.py"""
import glob, json, os, subprocess, sys, time
S = "/tmp/claude-0/s/824852907853/scratchpad/tests"; D = ":78"; home = f"{S}/home-dialogs"; q = f"{S}/out/answers"; log = f"{S}/out/portal.log"
subprocess.run(["rm", "-rf", home, q, log, f"{S}/out/Saved As.aep", f"{S}/out/Saved As.bae"]); os.makedirs(home)
env = dict(os.environ, DISPLAY=D, BAE_HOME=home, VK_LOADER_DRIVERS_SELECT="*lvp*", BAE_LANG="en", RUST_BACKTRACE="1"); env.pop("WAYLAND_DISPLAY", None)
portal = subprocess.Popen(["/usr/bin/python3.12", f"{S}/fake_portal.py", q, log], stdout=subprocess.PIPE, text=True); print("portal", portal.stdout.readline().strip())
x = subprocess.Popen(["Xvfb", D, "-screen", "0", "1600x1000x24", "-dpi", "96"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(1)
wm = subprocess.Popen(["openbox"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
subprocess.run(["cp", f"{S}/aep/eyes.aep", f"{S}/out/start.aep"])
bae = subprocess.Popen([f"{S}/bae", f"{S}/out/start.aep"], env=env, stdout=open(f"{S}/out/dialogs.log", "w"), stderr=subprocess.STDOUT)
def do(*a): return subprocess.run(["xdotool", *map(str, a)], env=env, capture_output=True, text=True).stdout.strip()
def title(): return do("getwindowname", w)
def calls(): return [json.loads(l) for l in open(log)] if os.path.exists(log) else []
def until(what, s=12):
    t = time.time()
    while time.time() - t < s:
        if what(): return round(time.time() - t, 2)
        time.sleep(.05)
    return "NOT within %s s" % s
def key(k, n): do("key", "--clearmodifiers", k); print(k, "-> the chooser is asked after", until(lambda: len(calls()) > n)); c = calls(); print("  ", json.dumps(c[-1], ensure_ascii=False)[:900] if len(c) > n else "nothing")
try:
    w = ""
    while not w: w = (do("search", "--onlyvisible", "--pid", bae.pid) or "").split("\n")[0]; time.sleep(.1)
    do("windowsize", w, 1600, 1000, "windowmove", w, 0, 0, "windowfocus", w); time.sleep(4); do("key", "Return"); time.sleep(.6); print("title:", title())
    open(q, "w").write(f"{S}/out/Saved As.aep\n{S}/aep/settings.aep\n")
    key("ctrl+shift+s", 0); print("saved after", until(lambda: glob.glob(f"{S}/out/Saved As.*")), [os.path.basename(f) for f in glob.glob(f"{S}/out/Saved As.*")]); time.sleep(1); print("title:", title())
    subprocess.run(["import", "-window", "root", f"{S}/shots/dialog-saved.png"], env=env)
    key("ctrl+o", 1); print("opened after", until(lambda: "settings" in title())); print("title:", title())
    subprocess.run(["import", "-window", "root", f"{S}/shots/dialog-opened.png"], env=env)
    key("ctrl+o", 2); time.sleep(1); print("cancelled, title:", title())
finally:
    do("key", "--clearmodifiers", "ctrl+q")
    try: print("ended with", bae.wait(8))
    except subprocess.TimeoutExpired: print("still open"); bae.terminate(); bae.wait(20)
    for p in (wm, x, portal): p.terminate(); p.wait()

```

### movies_try.py

```python
"""Movies through the real program, without a screen: reads the fixture movies and compares a frame with
FFmpeg's own decode; writes every movie format and reads it back with ffprobe.
Usage: movies_try.py BAE FIXTURES OUT   (BAE_HOME has the decoder component, or the system has FFmpeg 8)"""
import json, os, re, subprocess, sys, time
import numpy as np
from PIL import Image
BAE, FIX, OUT = sys.argv[1:4]
os.makedirs(OUT, exist_ok=True)
FILES = sys.argv[4].split(",") if len(sys.argv) > 4 else ["h264-192x128.mp4", "hevc-192x128.mp4", "hevc-192x128.mov", "hevc10-192x128.mp4",
    "h264-422-10.mp4", "hevc-444-10-rows.mp4", "prores422.mov", "prores4444-alpha.mov", "hevc-open-gop.mp4", "fragmented.mp4", "late-picture.mkv", "late-picture.ts"]
def run(*a, **k): return subprocess.run([str(x) for x in a], capture_output=True, text=True, **k)
def probe(f):
    r = json.loads(run("ffprobe", "-v", "error", "-show_streams", "-count_frames", "-of", "json", f).stdout or "{}")
    return r.get("streams", [])
project = f"{OUT}/movies.bae"
run("rm", "-rf", project)
p = subprocess.Popen([BAE, "mcp", project, "--create"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(f"{OUT}/mcp.err", "w"), text=True)
n = 0
def ask(method, params, notify=False):
    global n
    msg = {"jsonrpc": "2.0", "method": method, "params": params}
    if not notify: n += 1; msg["id"] = n
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    while not notify:
        r = json.loads(p.stdout.readline())
        if r.get("id") == n: return r.get("result", r.get("error"))
ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}); ask("notifications/initialized", {}, True)
def script(js):
    r = ask("tools/call", {"name": "script_run", "arguments": {"source": js}})
    return "".join(c.get("text", "") for c in r.get("content", [])) or json.dumps(r)
comps = {}
for f in FILES:
    c = re.sub(r"\W", "_", f)
    t = script('var i=app.project.importFile(new ImportOptions(new File(%s))); var c=app.project.items.addComp(%s,i.width,i.height,i.pixelAspect,Math.max(i.duration,0.04),i.frameRate); c.layers.add(i); [i.width,i.height,i.duration,i.frameRate,i.hasAudio].join(" ")' % (json.dumps(os.path.join(FIX, f)), json.dumps(c)))
    comps[f] = c
    if '"ok":true' not in t: print("IMPORT", f, t[:300])
p.stdin.close(); p.wait(60)
bad = 0
for f, c in comps.items():
    info = next(x for x in probe(f"{FIX}/{f}") if x["codec_type"] == "video"); N = min(10, int(info["nb_read_frames"]) // 2)
    t0 = time.time(); png = f"{OUT}/{c}.png"
    r = run(BAE, "render", project, "-c", c, "--frame", N, "-o", png, "--json"); s = time.time() - t0
    if r.returncode: bad += 1; print("RENDER", f, r.returncode, (r.stdout + r.stderr)[-300:].replace("\n", " ")); continue
    run("ffmpeg", "-v", "error", "-y", "-i", f"{FIX}/{f}", "-vf", rf"select=eq(n\,{N})", "-fps_mode", "passthrough", "-frames:v", 1, "-sws_flags", "bilinear+accurate_rnd+full_chroma_int+full_chroma_inp", "-pix_fmt", "rgba", f"{OUT}/{c}.ref.png")
    a = np.asarray(Image.open(png).convert("RGBA")).astype(float); b = np.asarray(Image.open(f"{OUT}/{c}.ref.png").convert("RGBA")).astype(float)
    if a.shape != b.shape: print("SIZE", f, a.shape, b.shape); bad += 1; continue
    a[..., :3] *= a[..., 3:] / 255; b[..., :3] *= b[..., 3:] / 255; d = np.abs(a - b)
    print(f"read  {f:28} frame {N:2} mean {d.mean():6.2f} max {d.max():4.0f}  {s:.2f} s")
src = comps[FILES[0]]
for fmt, ext in [("h264","mp4"),("hevc","mp4"),("mov-h264","mov"),("mov-hevc","mov"),("mov-animation","mov"),("prores-proxy","mov"),("prores-lt","mov"),("prores422","mov"),("prores-hq","mov"),("prores422-hq","mov"),("prores4444","mov"),("gif","gif"),("wav","wav"),("aiff","aif"),("m4a","m4a"),("mp3","mp3")]:
    out = f"{OUT}/out-{fmt}.{ext}"; run("rm", "-f", out); t0 = time.time()
    r = run(BAE, "render", project, "-c", src, "--frames", "all", "-f", fmt, "-o", out, "--json"); s = time.time() - t0
    if not os.path.exists(out): print("WRITE", fmt, r.returncode, (r.stdout + r.stderr)[-260:].replace("\n", " ")); bad += 1; continue
    print("wrote", fmt, f"{s:.2f} s", " | ".join(f"{x.get('codec_name')} {x.get('profile','')} {x.get('width','')}x{x.get('height','')} {x.get('pix_fmt','')} frames {x.get('nb_read_frames')} {x.get('color_space','')}" for x in probe(out)))
print("bad", bad)

```

### colors_try.py

```python
import json, os, re, subprocess, sys, glob
import numpy as np
from PIL import Image
S="/tmp/claude-0/s/824852907853/scratchpad/tests"; D=f"{S}/out/colors"; BAE=f"{S}/run_bae.sh"
files=sorted(os.path.basename(f) for f in glob.glob(D+"/*.m*") )
pr=f"{D}/c.bae"; subprocess.run(["rm","-rf",pr])
p=subprocess.Popen([BAE,"mcp",pr,"--create"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=open(D+"/err","w"),text=True); n=0
def ask(method,params,notify=False):
    global n
    m={"jsonrpc":"2.0","method":method,"params":params}
    if not notify: n+=1; m["id"]=n
    p.stdin.write(json.dumps(m)+"\n"); p.stdin.flush()
    while not notify:
        r=json.loads(p.stdout.readline())
        if r.get("id")==n: return r.get("result",r.get("error"))
ask("initialize",{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}); ask("notifications/initialized",{},True)
for f in files:
    c=re.sub(r"\W","_",f)
    r=ask("tools/call",{"name":"script_run","arguments":{"source":"var i=app.project.importFile(new ImportOptions(new File(%s))); var c=app.project.items.addComp(%s,i.width,i.height,1,0.2,25); c.layers.add(i); 1"%(json.dumps(D+"/"+f),json.dumps(c))}})
p.stdin.close(); p.wait(60)
for f in files:
    c=re.sub(r"\W","_",f); h=1080 if "1080" in f else 360; w=1920 if h==1080 else 640
    o=np.frombuffer(open(f"{D}/src{h}.rgb","rb").read(w*h*3),np.uint8).reshape(h,w,3).astype(float)
    r=subprocess.run([BAE,"render",pr,"-c",c,"--frame","2","-o",f"{D}/{c}.png","--json"],capture_output=True,text=True)
    if r.returncode: print(f,"exit",r.returncode,r.stderr[-200:]); continue
    a=np.asarray(Image.open(f"{D}/{c}.png").convert("RGB")).astype(float)
    m=np.zeros((h,w),bool)
    for i in range(6): m[:, i*w//6+12:(i+1)*w//6-12]=True   # away from the borders of the bars
    d=np.abs(a-o)[m]; print(f"{f:36} mean {d.mean():6.2f} max {d.max():4.0f}  {'WRONG COLOURS' if d.mean()>1.5 else 'ok'}")

```

### mcp_stdio.py

```python
import json, subprocess, sys, time, base64
S = "/tmp/claude-0/s/824852907853/scratchpad/tests"
t0 = time.time()
p = subprocess.Popen([f"{S}/run_bae.sh", "mcp", f"{S}/out/mcp.bae", "--create"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                     stderr=open(f"{S}/out/mcp.err", "w"), text=True)
n = 0
def ask(method, params=None, notify=False):
    global n
    msg = {"jsonrpc": "2.0", "method": method}
    if params is not None: msg["params"] = params
    if not notify:
        n += 1; msg["id"] = n
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    if notify: return
    while True:
        line = p.stdout.readline()
        if not line: raise SystemExit("closed: " + open(f"{S}/out/mcp.err").read()[-800:])
        r = json.loads(line)
        if r.get("id") == n: return r.get("result", r.get("error"))
def tool(name, **args):
    t = time.time(); r = ask("tools/call", {"name": name, "arguments": args}); return r, round(time.time() - t, 2)
r = ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}})
print("server", r["serverInfo"], "after", round(time.time() - t0, 2), "s"); ask("notifications/initialized", {}, notify=True)
tools = ask("tools/list")["tools"]; print(len(tools), "tools")
js = '''var c = app.project.items.addComp("Test", 320, 180, 1, 2, 25);
var s = c.layers.addSolid([1,0,0], "Red", 320, 180, 1);
var t = c.layers.addText("Hello"); 
var fx = s.property("ADBE Effect Parade").addProperty("ADBE Gaussian Blur 2"); fx.property(1).setValue(20);
s.property("ADBE Transform Group").property("ADBE Opacity").setValueAtTime(0, 0);
s.property("ADBE Transform Group").property("ADBE Opacity").setValueAtTime(1, 100);
app.version + " layers " + c.numLayers;'''
schema = [t for t in tools if t["name"] == "script_run"][0]["inputSchema"]; print("script_run takes", list(schema["properties"]))
key = "code" if "code" in schema["properties"] else "source" if "source" in schema["properties"] else list(schema["properties"])[0]
r, s = tool("script_run", **{key: js}); print(s, "s", json.dumps(r)[:600])
schema = [t for t in tools if t["name"] == "render_frame"][0]["inputSchema"]; print("render_frame takes", list(schema["properties"]), schema.get("required"))
r, s = tool("render_frame", comp="/comps/Test", frame=20); print(s, "s", [c["type"] for c in r.get("content", [])], json.dumps(r)[:300])
for c in r.get("content", []):
    if c["type"] == "image": open(f"{S}/out/mcp.png", "wb").write(base64.b64decode(c["data"]))
p.stdin.close(); print("exit", p.wait(60), "in all", round(time.time() - t0, 1), "s")

```

### run_programs.py

```python
#!/usr/bin/env python3
"""Runs built test programs one after the other and writes one line for each."""
import json, os, re, subprocess, sys, time, resource
S = "/tmp/claude-0/s/824852907853/scratchpad/tests"
TREE = "/home/user/wt/aa"
want = sys.argv[1]                       # regex on "crate program"
limit = int(sys.argv[2]); threads = sys.argv[3]; out = f"{S}/{sys.argv[4]}"
extra = sys.argv[5:]
os.makedirs(out, exist_ok=True)
env = dict(os.environ, BAE_REQUIRE_GPU="1", BAE_GPU_BACKEND="vulkan", BAE_GPU_ADAPTER="software",
           VK_LOADER_DRIVERS_SELECT="*lvp*", BAE_HOME=f"{S}/home-tests", TMPDIR=f"{S}/tmp",
           RUST_BACKTRACE="1", BAE_LOG="warn", CI="1")
os.makedirs(env["BAE_HOME"], exist_ok=True); os.makedirs(env["TMPDIR"], exist_ok=True)
for exe in open(f"{S}/exes.txt").read().split():
    m = re.search(r"/build/([^/]+)/[^/]+/out/(.*)-[0-9a-f]+$", exe)
    crate, name = m[1], m[2]
    if not re.search(want, f"{crate} {name}"): continue
    path = f"{TREE}/{exe}"
    if not os.path.exists(path): print(crate, name, "gone", flush=True); continue
    cwd = f"{TREE}/crates/{crate}"
    log = f"{out}/{crate}.{name}.txt"
    t = time.time(); before = resource.getrusage(resource.RUSAGE_CHILDREN)
    with open(log, "w") as f:
        p = subprocess.Popen(["nice", "-n", "15", "python3", f"{S}/offline.py", "--plain", "--readonly", TREE,
                              path, f"--test-threads={threads}", *extra], cwd=cwd, env=dict(env, CARGO_MANIFEST_DIR=cwd),
                             stdout=f, stderr=subprocess.STDOUT, start_new_session=True)
        try: code = p.wait(limit)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, 9); p.wait(); code = "TIMEOUT"
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    text = open(log, errors="replace").read()
    r = re.findall(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", text)
    done = len(re.findall(r"^test .* \.\.\. ok$", text, re.M)); bad = re.findall(r"^test (\S+) \.\.\. FAILED$", text, re.M)
    bad += [b for b in re.findall(r"^    ([\w:]+)$", text, re.M) if "::" in b or b in text] if not bad and r and int(r[0][1]) else []
    skip = len(re.findall(r"skipp(?:ing|ed)", text))
    print(json.dumps(dict(crate=crate, program=name, exit=code, wall=round(time.time()-t, 1),
        cpu=round(after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime, 1), maxrss_mb=after.ru_maxrss//1024,
        passed=r[0][0] if r else done, failed=r[0][1] if r else None, ignored=r[0][2] if r else None, skips=skip, bad=sorted(set(bad))[:40])), flush=True)

```

### quick.sh

```sh
#!/bin/bash
# the proposed quick gate, with the test programs as they are built (cargo would only find that they are fresh)
S=/tmp/claude-0/s/824852907853/scratchpad/tests; T=/home/user/wt/aa; B=/home/user/tmp/bae-5f0a03c; O=$S/out/quick; mkdir -p $O; cd $T
export BAE_REQUIRE_GPU=1 VK_LOADER_DRIVERS_SELECT='*lvp*' BAE_HOME=$S/home-quick TMPDIR=$S/tmp BAE_LANG=en RUST_BACKTRACE=1
plain="python3 $S/offline.py --plain"; all=$(date +%s.%N); bad=0
step() { local n=$1; shift; local t=$(date +%s.%N); if "$@" > $O/$n.txt 2>&1; then r=ok; else r=FAILED; bad=1; fi; printf "%-28s %-7s %5.1f s  %s\n" $n $r $(echo "$(date +%s.%N) - $t" | bc) "$(grep -hE "^test result|frames match" $O/$n.txt | awk '/frames match/{print} /test result/{p+=$4;f+=$6} END{if(p) print p " passed, " f " failed"}')"; }
tests() { local re=$1; shift; local rc=0; for e in $(grep -E "$re" $S/exes.txt); do (cd $T/crates/$(echo $e | cut -d/ -f4) && "$@" $T/$e -q) || rc=1; done; return $rc; }
step program      bash -c "$plain $B --version && $plain env BAE_SMOKE_SCREENSHOT=$O/smoke.bmp $B --headless --smoke-test 3 $S/aep/eyes.aep && $plain $B render $S/aep/eyes.aep -c 'Eyes 1' --frame 3 -o $O/frame.png --json"
step projects     $plain python3 tools/linux/projects_check.py --bae $B
step aep          tests '/bae-interop-ae/.*/(aep|aep_layout|import|versions|write_aep|update_aep|format)-' $plain
step render-golden tests '/bae-render/.*/ae_golden-' $plain
step text-vector  tests '/bae-(text|vector)/.*/(ae_|cpu|graph|faux|animators|font_fallback)' $plain
step as-a-card    env LD_LIBRARY_PATH=$S/pretend bash -c "$(declare -f tests); S=$S T=$T; tests '/bae-(text|vector)/.*/(gpu|cpu|evaluated)-' $plain"
step window       $plain python3 $S/window_try.py $S/tmp/eyes-way.aep
printf "in all %.0f s, %s\n" $(echo "$(date +%s.%N) - $all" | bc) "$([ $bad = 0 ] && echo passed || echo FAILED)"

```

## 12. Results of the runs

Lavapipe, debug build, 2 or 3 threads, no network, tree mounted read-only. "Skipped" counts the tests that said so; it is
known only where the output was shown (text and vector, renderer, effects).

bae-interop-ae, bae-text, bae-vector:

| Program | Exit | Seconds | Passed | Failed | Ignored | Skipped | Failing tests |
|---|---|---|---|---|---|---|---|
| bae-interop-ae bae_interop_ae | 0 | 0.2 | 106 | 0 | 0 | 1 |  |
| bae-interop-ae aep_layout | 0 | 4.2 | 44 | 0 | 0 | 0 |  |
| bae-interop-ae edit_aep | 0 | 32.5 | 10 | 0 | 0 | 0 |  |
| bae-interop-ae update_aep | 0 | 0.1 | 10 | 0 | 0 | 0 |  |
| bae-interop-ae write_aep | 0 | 0.2 | 23 | 0 | 0 | 0 |  |
| bae-text bae_text | 0 | 0.5 | 45 | 0 | 1 | 0 |  |
| bae-text ae_layouts | 0 | 0.2 | 4 | 0 | 0 | 0 |  |
| bae-text ae_styles | 0 | 0.2 | 1 | 0 | 0 | 0 |  |
| bae-text animators | 0 | 0.3 | 13 | 0 | 0 | 0 |  |
| bae-text cpu | 0 | 0.3 | 5 | 0 | 0 | 0 |  |
| bae-text faux | 0 | 0.2 | 4 | 0 | 0 | 0 |  |
| bae-text font_fallback | 0 | 0.2 | 3 | 0 | 0 | 0 |  |
| bae-text fonts_later | 0 | 0.2 | 1 | 0 | 0 | 0 |  |
| bae-text gpu | 0 | 0.3 | 16 | 0 | 0 | 0 |  |
| bae-text layout | 101 | 0.6 | 19 | 1 | 0 | 0 | vertical_columns_keep_punctuation_and_combined_digits_together |
| bae-text named_instances | 101 | 0.4 | 3 | 1 | 0 | 0 | instances_are_as_wide_and_as_large_as_in_after_effects |
| bae-vector bae_vector | 0 | 0.1 | 59 | 0 | 0 | 0 |  |
| bae-vector cpu | 0 | 0.1 | 4 | 0 | 1 | 0 |  |
| bae-vector cuts | 0 | 0.2 | 3 | 0 | 0 | 0 |  |
| bae-vector direction | 0 | 0.0 | 2 | 0 | 0 | 0 |  |
| bae-vector effect_parts | 0 | 0.1 | 4 | 0 | 0 | 0 |  |
| bae-vector evaluated | 0 | 0.1 | 3 | 0 | 0 | 0 |  |
| bae-vector gpu | 0 | 0.1 | 13 | 0 | 0 | 0 |  |
| bae-vector graph | 0 | 0.1 | 2 | 0 | 0 | 0 |  |
| bae-vector package | 0 | 0.0 | 0 | 0 | 0 | 0 |  |
| bae-vector plug_in_ink | 0 | 0.1 | 1 | 0 | 0 | 0 |  |
| bae-vector shape_operators | 0 | 0.1 | 9 | 0 | 0 | 0 |  |

bae-text and bae-vector, output shown:

| Program | Exit | Seconds | Passed | Failed | Ignored | Skipped | Failing tests |
|---|---|---|---|---|---|---|---|
| bae-text bae_text | 0 | 1.2 | 45 | 0 | 1 | 1 |  |
| bae-text ae_layouts | 0 | 0.4 | 4 | 0 | 0 | 1 |  |
| bae-text ae_styles | 0 | 0.3 | 1 | 0 | 0 | 0 |  |
| bae-text animators | 0 | 0.5 | 13 | 0 | 0 | 0 |  |
| bae-text cpu | 0 | 0.3 | 5 | 0 | 0 | 1 |  |
| bae-text faux | 0 | 0.4 | 4 | 0 | 0 | 0 |  |
| bae-text font_fallback | 0 | 0.2 | 3 | 0 | 0 | 0 |  |
| bae-text fonts_later | 0 | 0.3 | 1 | 0 | 0 | 1 |  |
| bae-text gpu | 0 | 0.3 | 16 | 0 | 0 | 14 |  |
| bae-text layout | 101 | 0.9 | 19 | 1 | 0 | 3 | vertical_columns_keep_punctuation_and_combined_digits_together |
| bae-text named_instances | 101 | 0.6 | 3 | 1 | 0 | 0 | instances_are_as_wide_and_as_large_as_in_after_effects |
| bae-vector bae_vector | 0 | 0.2 | 59 | 0 | 0 | 0 |  |
| bae-vector cpu | 0 | 0.1 | 4 | 0 | 1 | 1 |  |
| bae-vector cuts | 0 | 0.1 | 3 | 0 | 0 | 0 |  |
| bae-vector direction | 0 | 0.1 | 2 | 0 | 0 | 0 |  |
| bae-vector effect_parts | 0 | 0.1 | 4 | 0 | 0 | 0 |  |
| bae-vector evaluated | 0 | 0.1 | 3 | 0 | 0 | 1 |  |
| bae-vector gpu | 0 | 0.1 | 13 | 0 | 0 | 13 |  |
| bae-vector graph | 0 | 0.1 | 2 | 0 | 0 | 0 |  |
| bae-vector package | 0 | 0.1 | 0 | 0 | 0 | 0 |  |
| bae-vector plug_in_ink | 0 | 0.1 | 1 | 0 | 0 | 0 |  |
| bae-vector shape_operators | 0 | 0.1 | 9 | 0 | 0 | 0 |  |

bae-render without ae_golden:

| Program | Exit | Seconds | Passed | Failed | Ignored | Skipped | Failing tests |
|---|---|---|---|---|---|---|---|
| bae-render bae_render | 0 | 23.3 | 202 | 0 | 4 | 0 |  |
| bae-render aimed_layers | 0 | 0.1 | 3 | 0 | 1 | 0 |  |
| bae-render bitrate_encoding | 0 | 0.3 | 1 | 0 | 0 | 0 |  |
| bae-render blend_depths | 0 | 3.4 | 1 | 0 | 0 | 0 |  |
| bae-render collapse | 0 | 0.9 | 15 | 0 | 0 | 0 |  |
| bae-render coming_footage | 0 | 0.4 | 1 | 0 | 0 | 0 |  |
| bae-render comp_switches | 0 | 1.1 | 4 | 0 | 0 | 0 |  |
| bae-render effect_failures | 0 | 0.3 | 11 | 0 | 0 | 0 |  |
| bae-render effect_inputs | 0 | 1.0 | 21 | 0 | 0 | 0 |  |
| bae-render eval | 0 | 0.1 | 8 | 0 | 1 | 0 |  |
| bae-render export_over_footage | 0 | 0.4 | 1 | 0 | 0 | 0 |  |
| bae-render export_without_memory | 0 | 0.4 | 1 | 0 | 0 | 0 |  |
| bae-render fbx | 0 | 0.8 | 8 | 0 | 0 | 0 |  |
| bae-render footage_color | 0 | 3.0 | 13 | 0 | 0 | 0 |  |
| bae-render footage_failures | 0 | 0.3 | 5 | 0 | 0 | 0 |  |
| bae-render footage_frame_blend | 0 | 0.6 | 4 | 0 | 1 | 0 |  |
| bae-render footage_memory | 0 | 0.1 | 0 | 0 | 0 | 0 |  |
| bae-render gltf | 0 | 5.5 | 8 | 0 | 1 | 0 |  |
| bae-render kept_pictures | 101 | 96.4 | 5 | 6 | 2 | 0 | a_comp_that_shows_one_picture_hands_it_on, hard_pictures_look_the_same, opaque_pictures_look_the_same, pictures_as_far_as_their_edges_look_the_same, pictures_of_16_bits_look_the_same, soft_pictures_look_the_same |
| bae-render late_pictures | 0 | 0.3 | 1 | 0 | 0 | 0 |  |
| bae-render layer_cache | 0 | 0.9 | 13 | 0 | 0 | 0 |  |
| bae-render layer_quality | 0 | 0.4 | 4 | 0 | 0 | 0 |  |
| bae-render lighting | 0 | 3.7 | 20 | 0 | 0 | 0 |  |
| bae-render many_layers | 0 | 8.1 | 5 | 0 | 0 | 0 |  |
| bae-render masks | 0 | 7.7 | 31 | 0 | 0 | 0 |  |
| bae-render motion_blur | 0 | 1.1 | 11 | 0 | 0 | 0 |  |
| bae-render movie_segments | 0 | 0.1 | 0 | 0 | 0 | 0 |  |
| bae-render odd_sizes | 0 | 0.1 | 0 | 0 | 0 | 0 |  |
| bae-render parallel_export | 0 | 0.8 | 1 | 0 | 0 | 0 |  |
| bae-render pictures | 101 | 1.1 | 0 | 1 | 0 | 0 | pictures_beyond_the_cards_memory_are_drawn_a_few_at_a_time |
| bae-render render | 0 | 13.4 | 32 | 0 | 0 | 0 |  |
| bae-render samples | 0 | 0.9 | 4 | 0 | 0 | 0 |  |
| bae-render sequence_range | 0 | 0.3 | 1 | 0 | 0 | 0 |  |
| bae-render shared_pictures | 0 | 2.4 | 2 | 0 | 0 | 0 |  |
| bae-render small_card | 0 | 0.1 | 0 | 0 | 0 | 0 |  |
| bae-render source_items | 0 | 0.3 | 2 | 0 | 0 | 0 |  |
| bae-render stopped_submissions | 0 | 0.9 | 1 | 0 | 0 | 0 |  |
| bae-render three_d | 0 | 2.2 | 22 | 0 | 0 | 0 |  |
| bae-render top_node | 0 | 2.2 | 2 | 0 | 0 | 0 |  |
| bae-render unseen | 0 | 0.6 | 7 | 0 | 0 | 0 |  |

bae-effects without ae_golden:

| Program | Exit | Seconds | Passed | Failed | Ignored | Skipped | Failing tests |
|---|---|---|---|---|---|---|---|
| bae-effects bae_effects | 0 | 71.0 | 113 | 0 | 0 | 2 |  |
| bae-effects adjustment_edges | 0 | 5.2 | 3 | 0 | 0 | 0 |  |
| bae-effects adjustment_modes | 0 | 2.5 | 3 | 0 | 0 | 0 |  |
| bae-effects blur | 0 | 173.4 | 8 | 0 | 0 | 0 |  |
| bae-effects blur_sharpen | 0 | 9.7 | 12 | 0 | 0 | 0 |  |
| bae-effects cartoon | 0 | 0.7 | 2 | 0 | 0 | 0 |  |
| bae-effects cc | 0 | 10.1 | 36 | 0 | 0 | 0 |  |
| bae-effects cc_exact | 0 | 1.2 | 2 | 0 | 0 | 0 |  |
| bae-effects channel | 0 | 0.8 | 10 | 0 | 0 | 0 |  |
| bae-effects channel_3d | 0 | 0.9 | 3 | 0 | 0 | 0 |  |
| bae-effects color | 0 | 156.6 | 16 | 0 | 0 | 0 |  |
| bae-effects color_3 | 0 | 2.9 | 26 | 0 | 0 | 0 |  |
| bae-effects color_correction | 0 | 0.8 | 6 | 0 | 0 | 0 |  |
| bae-effects controls_channel | 0 | 1.7 | 12 | 0 | 0 | 0 |  |
| bae-effects covered | 0 | 8.9 | 1 | 0 | 0 | 0 |  |
| bae-effects deep_glow | 101 | 3.1 | 7 | 1 | 0 | 0 | what_is_around_an_image_does_not_show |
| bae-effects distort | 0 | 3.7 | 24 | 0 | 0 | 0 |  |
| bae-effects edge_texels | 0 | 4.6 | 1 | 0 | 0 | 0 |  |
| bae-effects effect_names | 0 | 0.4 | 4 | 0 | 0 | 0 |  |
| bae-effects elastic | 0 | 1.1 | 2 | 0 | 0 | 0 |  |
| bae-effects endless_values | 0 | 2.5 | 1 | 0 | 0 | 0 |  |
| bae-effects frame_parts | 0 | 10.6 | 7 | 0 | 0 | 0 |  |
| bae-effects generate | -11 | 8.2 | 14 | None | None | 0 |  |
| bae-effects grown_pictures | 0 | 3.0 | 2 | 0 | 0 | 0 |  |
| bae-effects huge_controls | 0 | 6.2 | 6 | 0 | 0 | 0 |  |
| bae-effects immersive | 0 | 4.9 | 11 | 0 | 0 | 0 |  |
| bae-effects ink | 101 | 85.1 | 8 | 1 | 0 | 0 | an_input_cropped_to_the_ink_draws_the_same_3 |
| bae-effects inner_outer | 0 | 1.5 | 2 | 0 | 0 | 0 |  |
| bae-effects integer_range | 101 | 350.7 | 2 | 1 | 0 | 0 | effects_cut_off_what_8_and_16_bpc_cannot_hold |
| bae-effects kept_pictures | 101 | 1.9 | 2 | 1 | 0 | 0 | effects_get_all_of_a_picture |
| bae-effects keying_matte | 0 | 37.8 | 33 | 0 | 0 | 0 |  |
| bae-effects layer_styles | 0 | 2.2 | 10 | 0 | 0 | 0 |  |
| bae-effects liquify | 0 | 0.6 | 3 | 0 | 0 | 0 |  |
| bae-effects long_shadow | 0 | 0.7 | 4 | 0 | 1 | 0 |  |
| bae-effects loops_end | 0 | 0.5 | 1 | 0 | 0 | 0 |  |
| bae-effects matte | 0 | 11.0 | 17 | 0 | 0 | 0 |  |
| bae-effects noise_grain | 0 | 8.5 | 16 | 0 | 0 | 0 |  |
| bae-effects obsolete | 0 | 0.6 | 13 | 0 | 0 | 0 |  |
| bae-effects old_software_card | 0 | 1.0 | 1 | 0 | 0 | 0 |  |
| bae-effects paint | 0 | 0.8 | 5 | 0 | 0 | 0 |  |
| bae-effects perspective | 0 | 2.3 | 13 | 0 | 0 | 0 |  |
| bae-effects pool_reuse | 0 | 388.2 | 6 | 0 | 0 | 0 |  |
| bae-effects pseudo_names | 0 | 0.3 | 1 | 0 | 0 | 0 |  |
| bae-effects puppet | 0 | 0.6 | 2 | 0 | 1 | 0 |  |

bae-effects programs that had not finished when this was written: reduced_resolution, registries, registry, simulation, spatial, stack, straight_inputs, stylize, text, time, time_reads, too_large, transition, unset_points, utility, whole_layers

## 13. Where each missing test is

Tests that macOS or Windows build and Linux does not: file, number, lines.

- apps/bae/src/acceptance/audio_preferences.rs (1): 128
- apps/bae/src/acceptance/builtin_scripts.rs (12): 8, 51, 73, 117, 193, 343, 401, 451, 514, 535, 598, 636
- apps/bae/src/acceptance/dialogs.rs (17): 40, 70, 92, 145, 190, 224, 256, 299, 337, 356, 399, 432, 487, 531, 563, 612, 658
- apps/bae/src/acceptance/files_flow.rs (30): 118, 186, 250, 333, 437, 463, 524, 567, 649, 685, 791, 844, 872, 915, 974, 1070, 1094, 1146, 1232, 1271, 1293, 1357, 1407, 1448, 1464, 1523, 1575, 1657, 1747, 1950
- apps/bae/src/acceptance/i18n_retest.rs (6): 210, 445, 614, 750, 925, 936
- apps/bae/src/acceptance/i18n_scan.rs (1): 210
- apps/bae/src/acceptance/import_preferences.rs (1): 8
- apps/bae/src/acceptance/layers.rs (22): 34, 58, 102, 126, 196, 312, 333, 369, 429, 484, 565, 634, 692, 785, 817, 833, 868, 907, 1003, 1059, 1113, 1141
- apps/bae/src/acceptance/layout.rs (9): 262, 271, 288, 306, 420, 426, 442, 526, 581
- apps/bae/src/acceptance/menus.rs (25): 149, 174, 194, 331, 383, 412, 462, 528, 560, 598, 616, 653, 693, 711, 760, 774, 810, 1003, 1009, 1024, 1106, 1156, 1179, 1239, 1254
- apps/bae/src/acceptance/release_001.rs (16): 173, 249, 296, 462, 635, 869, 880, 894, 978, 1076, 1127, 1282, 1377, 1422, 1439, 1582
- apps/bae/src/acceptance/render_queue.rs (25): 102, 152, 269, 330, 390, 436, 464, 491, 519, 597, 619, 712, 728, 764, 798, 821, 852, 893, 958, 1047, 1093, 1140, 1169, 1221, 1294
- apps/bae/src/acceptance/responsiveness.rs (2): 237, 244
- apps/bae/src/acceptance/script_services.rs (2): 1415, 1459
- apps/bae/src/acceptance/shortcuts_dialog.rs (4): 61, 154, 186, 273
- apps/bae/src/acceptance/soak.rs (2): 289, 332
- apps/bae/src/acceptance/startup.rs (29): 35, 66, 74, 85, 107, 135, 145, 255, 313, 343, 390, 396, 517, 543, 585, 645, 673, 706, 767, 815, 875, 919, 965, 996, 1012, 1023, 1046, 1069, 1087
- apps/bae/src/acceptance/stress.rs (5): 11, 54, 109, 129, 168
- apps/bae/src/acceptance/text_orientation.rs (1): 21
- apps/bae/src/acceptance/timeline.rs (25): 86, 129, 140, 155, 207, 225, 260, 319, 375, 390, 427, 441, 479, 510, 541, 566, 611, 654, 709, 739, 830, 890, 942, 983, 1037
- apps/bae/src/acceptance/timeline_marquee.rs (4): 138, 162, 191, 230
- apps/bae/src/acceptance/tools.rs (10): 82, 130, 216, 261, 317, 342, 370, 392, 425, 455
- apps/bae/src/pack_cli.rs (1): 424
- apps/bae/src/shell/cep_views/web.rs (1): 71
- apps/bae/src/shell/floating.rs (3): 76, 723, 744
- apps/bae/src/shell/mac_cursor.rs (2): 260, 298
- apps/bae/src/shell/mac_quit.rs (1): 87
- apps/bae/src/shell/menu.rs (6): 1547, 1572, 1587, 1621, 1687, 2044
- apps/bae/src/shell/numpad.rs (1): 239
- apps/bae/src/shell/open_documents.rs (2): 184, 195
- apps/bae/src/shell/quick_keys.rs (1): 109
- apps/bae/src/shell/win_dpi.rs (2): 85, 106
- apps/bae/src/shell/win_import.rs (3): 447, 483, 503
- apps/bae/src/shell/win_keys.rs (1): 228
- apps/bae/src/shell/win_menu_colors.rs (1): 291
- apps/bae/src/shell/win_save.rs (2): 318, 354
- apps/bae/src/ui_text.rs (1): 486
- apps/bae/tests/acceptance_cli.rs (32): 128, 137, 162, 190, 223, 264, 288, 436, 471, 501, 593, 665, 699, 726, 832, 943, 1090, 1147, 1232, 1326, 1354, 1373, 1444, 1465, 1487, 1551, 1578, 1685, 1813, 1862, 1967, 1974
- crates/bae-aex-host/src/binary.rs (1): 688
- crates/bae-aex-host/src/ipc.rs (1): 3370
- crates/bae-aex-host/src/scan.rs (9): 980, 1019, 1033, 1079, 1097, 1164, 1221, 1307, 1337
- crates/bae-aex-runner/src/crash.rs (1): 826
- crates/bae-aex-runner/src/gdiplus.rs (1): 49
- crates/bae-aex-runner/src/gpu/directx.rs (1): 295
- crates/bae-aex-runner/src/host.rs (6): 11401, 11429, 11478, 11608, 11627, 11656
- crates/bae-aex-runner/src/opengl.rs (1): 145
- crates/bae-aex-runner/src/spy.rs (1): 457
- crates/bae-aex-runner/tests/fast_card.rs (1): 8
- crates/bae-aex-runner/tests/not_here.rs (2): 34, 77
- crates/bae-aex-runner/tests/stays.rs (2): 209, 279
- crates/bae-aex-runner/tests/unseen.rs (5): 248, 420, 447, 452, 492
- crates/bae-aex-runner/tests/unseen_idle.rs (1): 27
- crates/bae-aex/src/catalog.rs (4): 1640, 1742, 2171, 2331
- crates/bae-cep/src/pipes.rs (1): 340
- crates/bae-gpu/src/display.rs (1): 309
- crates/bae-gpu/src/software_card.rs (1): 102
- crates/bae-gpu/tests/shipped_shaders.rs (2): 22, 60
- crates/bae-gpu/tests/stopped_submissions.rs (1): 13
- crates/bae-gpu/tests/surface_callbacks.rs (4): 78, 116, 245, 324
- crates/bae-import/src/lib.rs (1): 727
- crates/bae-interop-ae/tests/update_aep.rs (1): 299
- crates/bae-ipc/src/lib.rs (1): 84
- crates/bae-media/src/apple/direct.rs (2): 811, 836
- crates/bae-media/src/apple/encode.rs (2): 1215, 1224
- crates/bae-media/src/apple/mod.rs (5): 1841, 1954, 2032, 2050, 2067
- crates/bae-media/src/bitrate_encoding_tests.rs (1): 110
- crates/bae-media/src/library.rs (4): 3212, 3231, 3252, 3263
- crates/bae-media/src/media_foundation/encode.rs (3): 770, 799, 822
- crates/bae-media/src/media_foundation/tests.rs (19): 35, 61, 91, 115, 149, 181, 231, 271, 367, 414, 501, 531, 546, 583, 610, 624, 694, 711, 734
- crates/bae-media/src/playback.rs (1): 643
- crates/bae-media/src/small.rs (1): 825
- crates/bae-media/src/yuv.rs (1): 658
- crates/bae-media/tests/ae_hevc10.rs (1): 120
- crates/bae-media/tests/ae_reference.rs (1): 69
- crates/bae-media/tests/audio.rs (3): 197, 256, 689
- crates/bae-media/tests/decoder_throughput.rs (2): 27, 119
- crates/bae-media/tests/edited_movies.rs (1): 94
- crates/bae-media/tests/encode.rs (12): 77, 85, 112, 130, 153, 174, 192, 234, 258, 316, 336, 376
- crates/bae-media/tests/library.rs (8): 275, 306, 343, 396, 486, 528, 604, 769
- crates/bae-media/tests/movie_audio.rs (3): 11, 86, 143
- crates/bae-media/tests/orientation.rs (3): 23, 50, 95
- crates/bae-media/tests/playback.rs (1): 223
- crates/bae-media/tests/prores_movie.rs (3): 52, 138, 177
- crates/bae-media/tests/trim_movie.rs (7): 60, 82, 115, 133, 154, 199, 243
- crates/bae-media/tests/trim_sound.rs (1): 147
- crates/bae-media/tests/uneven_movies.rs (2): 120, 127
- crates/bae-media/tests/video.rs (14): 21, 58, 93, 124, 164, 438, 518, 540, 594, 691, 791, 826, 906, 936
- crates/bae-model/src/durable.rs (1): 303
- crates/bae-platform/src/alias.rs (1): 282
- crates/bae-platform/src/awake.rs (1): 276
- crates/bae-platform/src/clipboard.rs (1): 1053
- crates/bae-platform/src/code_page_mac.rs (1): 129
- crates/bae-platform/src/memory.rs (1): 627
- crates/bae-platform/src/process.rs (1): 864
- crates/bae-platform/src/registry.rs (1): 171
- crates/bae-platform/src/unseen.rs (3): 376, 396, 408
- crates/bae-render/src/gpu/mod.rs (1): 2172
- crates/bae-render/src/module.rs (1): 1304
- crates/bae-render/tests/footage_memory.rs (1): 143
- crates/bae-render/tests/gltf.rs (1): 989
- crates/bae-render/tests/movie_segments.rs (1): 14
- crates/bae-render/tests/odd_sizes.rs (2): 15, 94
- crates/bae-render/tests/render.rs (2): 766, 851
- crates/bae-render/tests/small_card.rs (1): 147
- crates/bae-sync/src/dir.rs (4): 5035, 5107, 5152, 5178
- crates/bae-sync/tests/single_file.rs (2): 469, 469
- crates/bae-text/tests/animators.rs (1): 624
- crates/bae-text/tests/faux.rs (1): 138
- crates/bae-text/tests/layout.rs (1): 295
- crates/bae-ui-motion/src/import.rs (1): 954
- crates/bae-ui-motion/src/presets.rs (1): 891
- crates/bae-ui-motion/src/render_queue.rs (2): 6338, 6532
- crates/bae-ui-motion/src/script_services/call_system_tests.rs (1): 7
- crates/bae-ui-motion/src/tests/project_rows.rs (1): 115
- crates/bae-ui-motion/src/thumbnails.rs (1): 187
- crates/bae-ui/src/settings/tests.rs (1): 245
- crates/bae-update/src/others.rs (1): 224
- crates/bae-update/src/patience.rs (1): 56
- crates/bae-update/src/windows.rs (1): 115
- crates/bae-update/tests/updating.rs (8): 1136, 1159, 1188, 1227, 1417, 1453, 1500, 1515
- crates/bae-vector/tests/gpu.rs (1): 102
- crates/bae-vector/tests/graph.rs (2): 123, 172
- crates/bae-vector/tests/package.rs (1): 8
- services/bae-hub/tests/hub.rs (1): 614
- xtask/src/dist.rs (1): 1063
- xtask/src/icon.rs (1): 848

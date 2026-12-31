# Area "gpu": graphics card, rendering, fonts on Linux

Read: `/home/user/wt/aa` at 5f0a03c (0.2.14 with the Linux work merged). Line numbers are of that state.
Paths without a leading slash are relative to that tree; `reg/` is
`/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`.

How sure each statement is:

- **tried** = I ran it here (Ubuntu 24.04, Mesa 25.2.8 lavapipe, Xvfb, weston 13; a copy of the debug build).
- **read** = from the code at the given place.
- **general knowledge** = neither read nor tried; check before relying on it.

No machine with a real graphics card was at hand. Everything about AMD, NVIDIA and Intel drivers is read or
general knowledge. Mesa and KWin were read from GitHub (`chaotic-cx/mesa-mirror`, an *unofficial* mirror, and
`KDE/kwin`), because gitlab.freedesktop.org, cgit.freedesktop.org, archive.mesa3d.org, invent.kde.org and
registry.khronos.org are blocked from here (403 by the proxy).

## Overview

| Id | Severity | Effort | What |
| --- | --- | --- | --- |
| gpu-1 | blocker on cards without Resizable BAR | M | false "out of memory": crash at start or with a large picture (tried) |
| gpu-2 | major | S, then M | KDE Wayland: windows are float/linear also on SDR monitors: dark tones too light; with Mesa 27 everything too dark |
| gpu-3 | major | S-M | missing Arial, Times, Courier, Helvetica are all drawn in Noto Sans Regular (tried) |
| gpu-4 | major | S-M | emoji invisible, cut off or black and white (tried) |
| gpu-5 | major | S-M | size of the card's memory not read: every card counts as 8 GB (tried) |
| gpu-6 | major | M | use of the card's memory unknown: limit, cache shrinking, notices, memory bar do nothing |
| gpu-7 | major | S | busy card: interface can stand still for 1-2 s, and no new frame is asked for after that |
| gpu-8 | minor | S-M | minimized, other desktop or locked screen on Wayland: preview, caching, scripts stand still (tried) |
| gpu-9 | minor | M | resizing and starting/stopping a preview wait for all work of the card |
| gpu-10 | minor | S-M | no pipeline cache of its own; some pipelines not warmed at start |
| gpu-11 | minor | S | background threads are not lowered in priority |
| gpu-12 | minor | S | fonts installed while BAE runs are not noticed |
| gpu-13 | minor | S | no usable Vulkan driver: the message needs `zenity`, which KDE does not install, so nothing is seen |
| gpu-14 | minor | S | a lost device is noticed late; that can end the program instead of recovering |
| gpu-15 | minor | M | plug-in frames are copied (no shared memory with the card) |
| gpu-16 | minor | S | vector drawings are not shared between renders |
| gpu-17 | minor | S | Noto Color Emoji is not written as an After Effects emoji font into .aep |
| gpu-18 | minor | S | tests that assume another system; one driver crash |
| gpu-19 | cosmetic | S | two cards of the same name cannot be told apart in Preferences |

Order I would work in: 1, 2 (its small part), 7, 3, 4, 5, 6, 8, 13, 14, then the rest.

---

## gpu-1 False "out of memory" on cards without Resizable BAR (blocker there)

**Who has it.** Cards whose processor-visible part of the memory is a small separate heap: NVIDIA before RTX 30,
newer ones and AMD cards with Resizable BAR off in the firmware (general knowledge: a window of about 246-256 MiB).
Integrated graphics and cards with Resizable BAR do not have it.

**What happens (tried, with the pretended card of the appendix):**

- `--headless --smoke-test 3`, window 256 MiB of which *other programs* use 200 or 240 MiB: BAE crashes at start,
  exit 101. A request of 518400 bytes is refused, the device is lost, then
  `'egui_uniform_buffer' label is invalid` (panic in wgpu `util/device.rs:72`). With 0 or 150 MiB used it starts.
- A comp with one 7680x4320 16-bit PNG, `bae render`: with a window of 8192 MiB exit 0 and the right picture; with
  246 MiB (and 8 GB of card memory free) exit 1: "Allocation would result in an OOM condition ... size: 265420800",
  "device lost: Out of memory".
- Six 4K 16-bit pictures with 246 MiB: fine.

**Why (read).**

1. `crates/bae-gpu/src/context.rs:1067` sets `memory_budget_thresholds.for_resource_creation = Some(95)` on all systems.
2. `vendor/wgpu-hal/src/vulkan/device.rs:894-981` guesses the heap. For memory the processor writes (`CpuToGpu`) it
   takes the first type that is HOST_VISIBLE + HOST_COHERENT + **DEVICE_LOCAL** (`:920-924`, `:933-941`): the small
   window. It refuses when `usage + size >= budget / 100 * 95` (`:966`). It has no second choice, although
   gpu-allocator itself falls back to ordinary memory when the preferred type fails
   (`reg/gpu-allocator-0.28.0/src/vulkan/mod.rs:853-876`). It also refuses what would fit into a block BAE has already.
3. On RADV the budget of that heap counts what **all** programs use of it (read in the mirror,
   `radv_physical_device.c:446-448` and about `:3444-3473`).
4. `vendor/wgpu-core/src/resource.rs:1264-1276` (`StagingBuffer::new`) hands the refusal to `handle_hal_error`, which
   loses the **whole device** (`vendor/wgpu-core/src/device/resource.rs:701-710`). Ordinary buffers and textures use the
   gentle way (`:712-717`). Staging buffers are behind `Queue::write_buffer` (`device/queue.rs:662`),
   `create_staging_buffer` (`:699`), `write_texture` (`:998`, `:1013`) and buffers mapped at creation
   (`device/resource.rs:1170`).
5. Release builds have `panic = "abort"`, and egui-wgpu panics when a buffer cannot be written
   (`reg/egui-wgpu-0.36.2/src/renderer.rs:976-984`, `:1022-1030`). BAE recovers from a lost device three times at most
   (`apps/bae/src/shell/mod.rs:490`, `:4454-4524`).

**macOS and Windows.** Metal has one memory. D3D12 writes through an upload heap in system memory, and BAE's patch
(`vendor/wgpu-hal/src/dx12/suballocation.rs`) never refuses a buffer up to 16 MiB (`SMALL_BUFFER`, `:122`), looks at the
budget at most every 10 ms (`Gate`, `:98-113`) and can move textures to system memory (`place`, `:732`).

**Do this on Linux**, in `vendor/wgpu-hal/src/vulkan/device.rs` (and note it in `vendor/wgpu-hal/BAE-PATCH.md`):

1. `error_if_would_oom_on_resource_allocation`: for `CpuToGpu` and `GpuToCpu`, when the preferred heap has no room, try the
   `required_flags` types that are not DEVICE_LOCAL (the list at `:943-960`) and accept if one of them has room.
2. The allocator must then really use that type, or it takes the window anyway and overfills it. gpu-allocator falls back only
   when `vkAllocateMemory` *fails*. The simplest sure way: mask `requirements.memory_type_bits` down to the accepted type(s)
   before `allocate` in `create_buffer` (`:1003-1018`; `requirements` is already `mut` there).
3. Never refuse buffers up to 16 MiB. Treat a budget of 0 as unknown (accept). Remember the budget for 10 ms.
4. Large transient staging buffers (over about 16 MiB) should prefer ordinary memory from the start: the window is for
   small uniforms. That also keeps other programs' share free.
5. In `vendor/wgpu-core/src/resource.rs:1274` and `:1276` use `handle_hal_error_with_nonfatal_oom`, so that running out of staging
   memory is an error of that call and not the end of the device. (`lose_if_oom` stays for the real case.)

Edge cases: integrated graphics (one heap that is DEVICE_LOCAL and HOST_VISIBLE: nothing may change there); drivers without
VK_EXT_memory_budget (`get_memory_properties` gives `None`: accept); read-back buffers want HOST_CACHED, which is never in the
window. Any `vkAllocateMemory` error other than out-of-device-memory is taken as "lost"
(`reg/gpu-allocator-0.28.0/src/vulkan/mod.rs:391-396`): out-of-host-memory should not be.

**Test.** The pretended card (appendix):
`PRETEND_BAR_MB=256 PRETEND_BAR_OTHERS_MB=240 bae --headless --smoke-test 3` must end with 0, and
`PRETEND_BAR_MB=246 bae render <project with an 8K 16-bit PNG>` must give the same picture as with `PRETEND_BAR_MB=8192`.
`PRETEND_LOG=1` shows which heap each block comes from: the large one must say "heap 1".

---

## gpu-2 KDE Wayland: every window is a floating-point linear surface, also on ordinary monitors (major)

**What happens (read).**

- The preference "Enable HDR previews" is on by default (`crates/bae-prefs/src/pages.rs:24`), so
  `apps/bae/src/shell/mod.rs:6589-6595` asks for an HDR surface.
- `crates/bae-gpu/src/surface.rs:216-225` takes the best HDR format if `extends()` says so, and `extends` (`:232-234`) is
  `!windows || display_hdr == Some(true)`: always true on Linux. `follows_display` (`:238-240`) and `white_in` (`:206-212`)
  act only on Windows.
- Mesa's Wayland code offers the "extended sRGB linear" colour space since 25.1 when the compositor has the colour protocol
  with `ext_linear`; KWin creates that protocol always since 6.4.0 (`wayland_server.cpp` v6.4.0:516) and for **every** display.
- So all of BAE's windows are `Rgba16Float`, on plain SDR monitors too. BAE decodes its sRGB values with the exact sRGB curve
  (`apps/bae/src/ui/renderer.rs:540-560`), while KWin shows SDR content with a gamma of 2.2
  (`colorspace.cpp` v6.4.0:442, v6.5.0:443; `drm_output.cpp` v6.5.0:555). BAE's dark tones come out lighter than the same colour
  in any other window. Calculated (8 bit): 5 -> 13, 10 -> 18, 16 -> 23, 20 -> 27, 30 -> 35, 40 -> 44, 64 -> 66, 128 -> 127.
  That is the dark interface *and the composition the user judges colours by*.
- It also costs an additional pass and float viewer frames (`crates/bae-ui-motion/src/display_color.rs:184-260`).
- **Coming with Mesa 27** (main, 27.0-devel): there the surface is described as "windows scRGB", where 1.0 means 80 nits;
  KWin's SDR white is 203 (`colormanagement_v1.cpp` master:99-112). BAE writes 1.0 for white, so everything would be at 0.39 of the
  brightness of other windows. CachyOS rolls: this arrives by an ordinary update.
- If a driver offers only HDR10/PQ, `best_hdr` (`surface.rs:142-150`) can return `Rgb10a2Unorm`/PQ, for which the interface renderer
  has no pipeline (`renderer.rs:83-119`): a broken window. Which driver does that: not checked.

**macOS and Windows.** macOS composites extended linear exactly and tells the headroom. On Windows BAE uses floats only on a display that
is in HDR, because of the same kind of trouble (comment at `surface.rs:227-231`, #2554, #2560).

**Do this.**

1. *Now, small:* make `extends(info, ...)` on Linux behave as on Windows: float only if `display_hdr == Some(true)`. wgpu does not know that on
   Linux, so the surface becomes ordinary 8-bit sRGB, the same as every other program. Never choose PQ. Keep `BAE`'s preference, but it then has no effect
   without step 2; say so in its hint, or hide it on Linux until step 2.
2. *Later, medium (real HDR on an HDR monitor):* ask the compositor with `wp_color_manager_v1` -> `get_surface_feedback` ->
   `get_preferred` -> image description information: reference luminance and maximum luminance. HDR is on when max > reference
   (KWin sends SDR displays with max = reference; check). `wayland-protocols` 0.32.13 with `staging/color-management` is in the lock file through winit. Set
   `display_hdr`, and call `follow_display` when `preferred_changed` arrives, so moving the window to another monitor works.
   White: 1.0 with the parametric description (Mesa up to 26.3), 203/80 = 2.54 with windows scRGB (Mesa 27 and a compositor that offers
   `windows_scrgb`). Better than guessing by version: create the surface as pass-through and set the image description ourselves.

Edge cases: two monitors, one in HDR; X11 sessions and XWayland (no colour protocol, stays SDR); NVIDIA's own Wayland code (not checked).

**Test.** Unit tests for `extends`, `output_of`, `white_in` for "Linux, unknown display" -> SDR format, `SurfaceColorSpace::Auto`. In the
container the programs from apt (weston 13, KWin 5.27) lack the protocol, so only the choice can be tested, not the look. On the real machine: BAE's
panel grey beside a picture viewer showing the same grey, or `BAE_LOG=info` for the chosen surface format.

---

## gpu-3 Missing Arial, Times, Courier, Helvetica are all drawn in Noto Sans Regular (major)

**What happens (tried**, with the fonts CachyOS installs by default: Noto, Noto CJK, Noto Emoji, Liberation, DejaVu, Vera, Open Sans, Cantarell,
Meslo): ArialMT, Arial-BoldMT, Helvetica, TimesNewRomanPSMT, CourierNewPSMT, Calibri, Georgia, Impact are all drawn as **Noto Sans Regular**: bold is not
bold, Times has no serifs, Courier is not monospaced, and all widths and line breaks differ from After Effects. Almost every .aep uses one of these.
`DEFAULT_FONT` is "ArialMT" too (`crates/bae-motion/src/text.rs:27`; the effect Basic Text: `crates/bae-effects/src/categories/text/legacy.rs:81`), so
every *new* text layer is concerned.
Yet Liberation Sans/Serif/Mono, made with the same widths as Arial/Times New Roman/Courier New, is installed, and `fc-match` names it.

**Why (read).** A face that is not found gets the list `[SansSerif, substitutes]` (`crates/bae-text/src/layout.rs:1953-1966`); the name, weight and
style asked for are not used. `resolve_uncached` (`crates/bae-text/src/fonts.rs:999-1080`) looks only for the exact name.
fontique's fontconfig backend has the matching rules of the system at hand but is not asked for a missing *family*
(`reg/fontique-0.13.0/src/backend/fontconfig.rs:772-832`).

**macOS and Windows.** Same code, but Arial, Times New Roman, Courier New, Georgia, Verdana and Impact are always installed there.

**Do this.**

1. In the "missing" case ask a small table first, by PostScript name: Arial* and Helvetica* -> Liberation Sans, TimesNewRoman*/Times-* -> Liberation Serif,
   CourierNew*/Courier* -> Liberation Mono, Calibri* -> Carlito, Cambria* -> Caladea, Georgia* -> Gelasio, each with Regular/Bold/Italic/BoldItalic read from
   the name (`-BoldMT`, `-ItalicMT`, `PS-BoldItalicMT`, `,Bold`). Take a row only if that family is installed.
2. Otherwise `FcFontMatch` with family + weight + slant (family and style split from the PostScript name). Accept the answer only when it is not just the default
   sans-serif, so today's behaviour remains the last step.
3. Keep the *stored* name (saving the .aep must still say ArialMT) and keep the font in the lists of missing fonts (`missing_fonts`, "Resolve Fonts",
   Find Missing Fonts, render queue). For metric-equal replacements of the table's first three rows I suggest no dialog at each opening: it would come with nearly
   every project. `crates/bae-ui-motion/src/dialogs/project_fonts.rs:49-105` opens it.
4. `faux` bold/italic must not be added on top of a real bold face (`layout.rs:1295-1346` decides about missing fonts).
5. Package: `optdepends` ttf-liberation (installed by default on CachyOS), ttf-carlito, ttf-caladea, and in the readme that the real fonts of the user's After Effects can be
   copied to `~/.local/share/fonts` or named with `BAE_FONTS` (works on Linux, `crates/bae-text/src/fonts/unlisted.rs:18-65`).

Edge cases: a project that has the font collected in its own folder (goes before the table), Adobe fonts (`Myriad`, `Minion`: only step 2), names with a
foundry suffix, variable fonts.

**Test.** `FONTCONFIG_FILE` with a folder that holds only those fonts; `bae render` of a project with one layer per name; the bold layer must be wider/darker than the
regular one, all lines of "Courier New" equally wide per letter. Unit test for the table without any font installed. `crates/bae-text/tests/ae_layouts.rs`
compares with positions measured in After Effects for ArialMT and skips without it (`:77-79`); with Liberation Sans, made with the same widths, it can run on Linux.

---

## gpu-4 Emoji invisible, cut off or black and white (major)

**What happens (tried**; Noto Color Emoji 2.057 as on Arch, whose glyphs are bitmaps only: tables CBDT/CBLC, no outlines, no COLR):

- a text layer with only an emoji draws **nothing**; an emoji at the end of a text is missing; between letters it is cut off at the letters' height;
- the smiley U+1F600 and the heart are black and white (from DejaVu Sans), while rocket, fire, flags and skin-tone sequences are in colour: a mix inside one line;
- the keycap 1 is drawn wrong;
- nothing tells the user: `undrawn_text` stays empty;
- on a software adapter (vello_cpu) no colour emoji at all.

**Why (read).**

1. fontique gives as "sans-serif" on Linux **every** family of `FcFontSort` (`reg/fontique-0.13.0/src/backend/fontconfig.rs:675-717`); on macOS and Windows it is one family.
   parley appends the emoji family last (`reg/parley-0.13.0/src/shape/mod.rs:322-336`), so DejaVu, Symbola or any font with a black and white picture wins.
2. `glyph_boxes` (`crates/bae-text/src/layout.rs:264-305`) asks for the *outline's* box. A bitmap glyph has none, so it counts as empty; `ink_bounds`, `source_rect`, `bounds`
   (`:532`, `:566`, `:602`) and the layer's picture leave no room for it.
3. The path for software adapters draws glyphs as outlines (`crates/bae-text/src/render.rs:695`).

**macOS and Windows.** Apple Color Emoji (sbix) and Segoe UI Emoji (COLR with ordinary outlines) have boxes in the font, and one sans-serif family.

**Do this.**

1. On Linux, in `with_collection` (`fonts.rs:666-689`) and after `reload_system_fonts` (`:225-246`), reduce the list to its first family:
   `collection.set_generic_families(GenericFamily::SansSerif, first)`. Script fallback still finds the others (`find_substitutes`, `:783-859`).
   The same for Serif and Monospace if they are used.
2. In `glyph_boxes`: when `metrics.bounds` is `None` or empty and the glyph has a bitmap (`look.rs` already tells picture, outline and nothing apart), take the bitmap's size and
   bearings scaled by `font_size / ppem` (skrifa `BitmapStrikes`/`BitmapGlyph`).
3. vello_cpu: draw the bitmap as an image, or leave it; only machines without a card are concerned.
4. Package: noto-fonts-emoji is installed by default on CachyOS; list it as `optdepends`.

Edge cases: text style "Fill off/stroke only", per-character animation of an emoji, vertical text, U+FE0E (asks for black and white) and U+FE0F.

**Test.** `BAE_FONTS` or `FONTCONFIG_FILE` with NotoColorEmoji + DejaVu + Noto Sans. A layer with only U+1F600: `source_rect` not empty, the frame contains yellow. Under lavapipe
BAE takes the software path, so run it with the pretended card (appendix) to get Vello's GPU path, which works on lavapipe.

---

## gpu-5 The size of the card's memory is not read (major)

**What happens (tried).** With pretended cards of 2048 MiB and 24576 MiB BAE logged `Card(8589934592)` and level "high" both times.

**Why (read).** `own_memory` returns 0 off Windows (`crates/bae-gpu/src/memory.rs:82-92`), `kind_of` makes 8 GB of it (`:64-74`), `small_card()` is false off Windows (`:44`).
`crates/bae-gpu/src/level.rs:22-26, 68-80, 152-192` picks the performance level from it. Consequences: a 2-4 GB card gets the settings of an 8 GB one and runs full (see
gpu-1 and gpu-6); a 16-24 GB card is not used beyond an 8 GB one's level. The preference "Performance" lets the user choose by hand. `BAE_GPU_MEMORY` has no effect on Linux.

**macOS and Windows.** macOS: unified memory from the system. Windows: DXGI `DedicatedVideoMemory`.

**Do this.** In `memory.rs` for Linux: `adapter.as_hal::<wgpu::hal::api::Vulkan>()`, then
`shared_instance().raw_instance().get_physical_device_memory_properties(raw_physical_device())` (`vendor/wgpu-hal/src/vulkan/adapter.rs:2500, 2512`, `instance.rs:180`); the sum of
the heaps with DEVICE_LOCAL. On AMD without Resizable BAR the visible window is a separate heap of the same memory, so the sum is the card's size; with NVIDIA the window heap
(about 246 MiB) is additional: harmless. Integrated graphics (`DeviceType::IntegratedGpu`) are "unified": `caps.rs:145-148` decides that. Then let `small_card()` work on
Linux: it also needs the counterparts of `small_memory_blocks` and `lend` (stubs `memory.rs:111-181`); start with the level only and leave small-card mode for later.

**Test.** `PRETEND_VRAM_MB=2048` and `=24576` with the pretended card, `bae gpu-info` or `BAE_LOG=info`: different sizes and levels. `BAE_GPU_MEMORY` honoured.

---

## gpu-6 What the card's memory is used for is unknown (major)

**What happens (read).** `gpu_memory()` and `graphics_card_total()` are `None` on Linux (`crates/bae-media/src/memory.rs:503-525`), and what hangs on them does nothing:

| Place | Effect on Linux |
| --- | --- |
| `crates/bae-media/src/memory.rs:253-316`, `:960-1010` | no watcher; preview frames on the card are not thrown away when it gets full |
| Preferences "Maximum GPU Memory" (`memory_cpu.max_gpu_memory_percent`) | no effect |
| `apps/bae/src/ui/card_memory.rs` | the bar for the card's memory stays empty |
| `memory.rs:366-461`, `apps/bae/src/shell/mod.rs` about `:3453-3476` | the notice "the card is full" never comes |
| `crates/bae-render/src/exec/steps.rs:902-923` (`NOT_KNOWN` 4 GiB), `pool.rs:33`, `renderer.rs:1182-1213`, `:1395-1475`, `:1489-1510` | fixed budgets instead of measured ones |
| `crates/bae-render/src/effect.rs:1880-1900` | effects over time get 1 GiB instead of 20 % of the card |

The last one changes a **picture**: Time Displacement takes fewer time steps when it has less room (`crates/bae-effects/src/effects/temporal/mod.rs:455-473`; it says so). With
1 GiB that is 64 pictures at 1080p half float, 16 at 4K half float, 8 at 4K float. Echo, Wide Time and Force Motion Blur only work in more parts (`:591-594`).

**macOS:** `crates/bae-media/src/apple/mod.rs:177-192`. **Windows:** DXGI `QueryVideoMemoryInfo` (`crates/bae-media/src/media_foundation/platform.rs:474`).

**Do this.** VK_EXT_memory_budget is already enabled by wgpu when present (`vendor/wgpu-hal/src/vulkan/adapter.rs:1359-1361`): `heapUsage` = this process, `heapBudget` = what it
may have now. Make `get_memory_properties` (`vulkan/device.rs:846-884`) public, sum the DEVICE_LOCAL heaps (without the small window), and give it to `gpu_memory()`: `bae-media` already depends on `bae-gpu`
(`crates/bae-media/Cargo.toml:20`), so the function can live there. Total: gpu-5. What other programs use = total - (budget - usage). Ask at most about every 100 ms.
For a bar that shows the whole card, amdgpu has `/sys/class/drm/card*/device/mem_info_vram_total` and `_used` (general knowledge), matched by `AdapterInfo.device_pci_bus_id`
(`adapter.rs:2257-2266`); not needed for the function. Integrated graphics: the heap is ordinary memory, so follow the rules macOS has for unified memory.

**Test.** `PRETEND_VRAM_MB=2048 PRETEND_VRAM_OTHERS_MB=1500` with a project of many 4K layers: the preview cache must shrink and the render must end without an error; the bar shows numbers.
Time Displacement at 1080p with `PRETEND_VRAM_MB=24576` must take all its steps.

---

## gpu-7 Busy card: the interface can stand still for 1-2 s, and stays behind afterwards (major)

**Why (read).** `vendor/wgpu-core/src/present.rs:32-34`: `FRAME_TIMEOUT_MS` is 50 on Windows and 1000 elsewhere (reason in `vendor/wgpu-core/BAE-PATCH.md:31`: while waiting the
interface can do nothing). On Vulkan the time counts **twice**: once for the fence, once for `vkAcquireNextImageKHR` (`vendor/wgpu-hal/src/vulkan/swapchain/native.rs:460-467`, `:472-499`).
On a timeout `acquire` gives `Ok(None)` (`crates/bae-gpu/src/surface.rs:569-572`), and only Windows asks for another picture then:
`if cfg!(windows) && !hidden && view.surface.behind()` (`apps/bae/src/shell/mod.rs:5105`), floating windows `:4585`. On Linux the picture is dropped and the window shows the old state until
something else asks. `wait_no_longer_than` (`surface.rs:601-615`) does nothing off Windows either.

When: heavy effects at full resolution while the user moves the pointer. Vulkan has one queue here (`vulkan/adapter.rs:2353-2358`), so a long submission holds up the interface.

**Do this.** `FRAME_TIMEOUT_MS`: 50 on Linux too. Drop `cfg!(windows)` at `mod.rs:4585` and `:5105` (use `cfg!(not(target_os = "macos"))`), and let `wait_no_longer_than` work on
Linux. Take care that a hidden Wayland window, where acquiring can wait for ever, does not become a loop of redraws: with gpu-8 it is not drawn at all.

**Test.** lavapipe: a comp with a slow effect (Fractal with 16 samples; Camera Lens Blur), play it, move the pointer with xdotool, and measure the time between passes with
`BAE_LOG=info,bae_why=debug`; no gap above about 150 ms. Then stop all input: the last picture must be the newest state.

---

## gpu-8 Not shown on Wayland = standing still (minor)

**What happens (tried** with weston 13; the screen lock makes it hide its windows). A preview is playing, about 10 interface passes a second. When the desktop stops showing the window the passes
end completely (08:59:45 to 09:00:22: none) and go on when it is shown again. Preview, filling of the cache and scripts are driven by those passes (`apps/bae/src/shell/seen.rs:19-21` says so
itself). The render queue has a thread of its own (`crates/bae-ui-motion/src/render_queue.rs:2839-2905`) and goes on.

On KDE this concerns a window that is **minimized, on another virtual desktop, or behind the lock screen** (read: KWin v6.5.0 `windowitem.cpp:153-182`, `item.cpp:717-727`: such windows get no frame callbacks).
One that is only covered by others still gets them.

**Why (read).** BAE calls `pre_present_notify` (`apps/bae/src/shell/mod.rs:5062`, `:4578`). winit then holds back `RedrawRequested` until the compositor's frame callback
(`reg/winit-0.30.13/src/platform_impl/linux/wayland/event_loop/mod.rs:486-488`), and `redraw` runs only from that event (`mod.rs:6069-6073`). `seen::hidden` on Linux asks `is_minimized()`
(`seen.rs:49-52`), which is always `None` on Wayland (`winit .../wayland/window/mod.rs:368-371`).

**macOS and Windows** had the same fault and got #2658 for it (`CHANGELOG.md:724`): no drawing, but ten passes a second without a picture.

**Do this.** In `about_to_wait` (`mod.rs:6373`): if a redraw was asked for and no `RedrawRequested` came for 250 ms after the last present, treat the windows as hidden and call `self.redraw(event_loop)`
directly. `is_hidden` must then say true, so nothing is acquired or presented. The first real `RedrawRequested` ends that state. This needs no change of winit. The state `suspended` of
xdg-shell would be more exact; smithay-client-toolkit 0.19.2 reads it (`shell/xdg/window/inner.rs:120`), winit ignores it. On X11 `Occluded` arrives (`x11/event_processor.rs:863-873`), but
`mod.rs:6121` uses it only when panels are separate windows.

Edge case: floating panels are windows of their own by default (`apps/bae/src/shell/floating.rs:84-103`), and all are drawn in one go (`mod.rs:4543-4601`). A floating window on *another*
desktop is presented without callbacks: with KWin from 6.4 its fallback timer lets the frames go at 20-30 a second (`surfaceitem_wayland.cpp` v6.5.0:74, :245-261); older compositors: can block, not
checked. Skip floats whose own callback is outstanding.

**Test.** What I did: Xvfb; `weston --backend=x11 --renderer=pixman` with `[core] idle-time=20`, `[shell] locking=true`; BAE with `WAYLAND_DISPLAY`, `BAE_LOG=info,bae_why=debug`; press Play;
count the `bae_why ... why=` lines per second. After 20 s without input weston locks. They must go on (about 10 a second).

---

## gpu-9 Resize and preview start/stop wait for all work of the card (minor)

`vendor/wgpu-hal/src/vulkan/swapchain/native.rs:379-416` calls `vkDeviceWaitIdle` whenever a surface is configured, and wgpu-core waits for everything submitted before it, on every system but
Metal (`vendor/wgpu-core/src/device/resource.rs:5264-5421`, wait `:5351-5372`). BAE configures at every resize step (`surface.rs:488-536`), when a preview starts and stops, because the present mode
changes between Mailbox and Fifo (`apps/bae/src/shell/mod.rs:4733-4747`), and after "suboptimal" (`:5089`). While the card works on heavy frames each of these is a pause.

**Do this.** Present mode: keep one mode on Linux. On Wayland Fifo never tears, and Mailbox is only for latency; or use VK_EXT_swapchain_maintenance1 / `VkSwapchainPresentModesCreateInfoEXT`, which allows a
change without a new swapchain (larger). Resize: configure at most once per presented frame. The full wait in wgpu-hal can become: create the new swapchain with `oldSwapchain`, destroy the
old one when its last present fence is done.

**Test.** Playing on lavapipe, count configures (log) at start/stop of a preview: 0. Drag the window's edge with xdotool, measure passes.

---

## gpu-10 Pipelines: no cache of its own, some not warmed (minor)

wgpu's `PIPELINE_CACHE` feature is asked for (`crates/bae-gpu/src/caps.rs:51`) but never used: `cache: None` at `crates/bae-vector/src/render.rs:507`, `crates/bae-media/src/gpu.rs:601, 633`; no
`create_pipeline_cache` in the tree. Windows has an own cache of compiled shaders (`crates/bae-gpu/src/module.rs:34-40`), macOS the system's. On Linux Mesa and NVIDIA keep a cache on disk themselves (general
knowledge: `~/.cache/mesa_shader_cache`, `~/.cache/nvidia`), so the second start is quick anyway; that is why this is minor. What is left: the work before the driver's cache and after its limit.
Also: Motion/Tinted/Lit pipelines are warmed at start only on Windows (`crates/bae-render/src/gpu/mod.rs:1064-1073`) and the effects of the opened project only there
(`project_warmup`, `crates/bae-effects/src/lib.rs:57-60`). The general warm-up of effects does run (`crates/bae-effects/src/module.rs:38-68, 116-119`).

**Do this.** Let those two run on Linux (remove the `cfg`), at low priority (gpu-11). Then, if starts are slow on a real card: one `wgpu::PipelineCache` in `GpuContext`, file name from
`wgpu::util::pipeline_cache_key(&info)` under `AppDirs.cache`, written at exit through a temporary file; `fallback: true`.

**Test.** Start twice with an empty `BAE_HOME` and `MESA_SHADER_CACHE_DIR`; compare the time to the first picture and the first frame with a 3D light.

## gpu-11 Background threads are not lowered (minor)

`lower_this_thread` and `raise_priority` do nothing on Linux (`crates/bae-platform/src/process.rs:342-356`, `crates/bae-gpu/src/warm_up.rs:152-179, 188-190`); about 25 callers (thumbnails, disk cache, warm-up).
On a machine with few cores the interface competes with them. **Do:** `libc::setpriority(PRIO_PROCESS, gettid(), 10)`; on Linux that is per thread. An ordinary user cannot raise it again, so use it only for threads
that live as background threads, never on pool threads that are raised later. Raising needs rtkit; leave it. **Test:** read `/proc/self/task/*/stat`, field 19, for the threads by name.

## gpu-12 Fonts installed while BAE runs are not noticed (minor)

`apps/bae/src/shell/font_changes.rs:6-91` is for macOS and Windows only (called in `shell/mod.rs` about `:614` and `:5938`). After installing a missing font the user must restart. **Do:** watch the folders of
`FcConfigGetFontDirs` with inotify (the crate `notify` 8.2.2 is in the lock file), wait 1 s for quiet, then `bae_ui_motion::installed_fonts_changed()` (`ae_panels/character.rs:74-75`). Cheaper: `FcConfigUptoDate` when the window gets the focus.
**Test:** `FONTCONFIG_FILE` with an own folder, start, copy a font in: the Character panel lists it and a missing layer is redrawn.

## gpu-13 No usable Vulkan driver: the message is written for a tool KDE does not install (minor)

BAE has a text for this case and tries to show it: `NO_CARD` (`apps/bae/src/shell/mod.rs:160`) goes into `last_words` (`:5974-5979`) and comes as a message box after the window is gone (`:1029-1036`, `rfd::MessageDialog`). On Linux rfd 0.18 shows
messages only with the program `zenity` (`reg/rfd-0.18.0/src/backend/xdg_desktop_portal.rs:291-343`, `linux/zenity.rs:39-43`); CachyOS' KDE set installs `kdialog`, not zenity. Another step of this work tried it in a CachyOS root:
"Failed to open zenity dialog: No such file or directory". Started from the menu, nothing appears. The same box is used when the card is lost for good (`:4529-4541`) and when a restart fails (`:1007-1014`).
Causes of "no driver" on CachyOS: `vulkan-radeon`, `vulkan-intel` or `nvidia-utils` missing, a kernel module that does not match after an update, a very old card. The text only says to update the driver.
`primary_backends` (`crates/bae-gpu/src/context.rs:189-197`) names GL too, but wgpu's `gles` is not compiled in for Linux (`crates/bae-gpu/Cargo.toml`), so there is no fallback, and the error text "VULKAN | GL" misleads.

**Do:** one small function for the last words on Linux: `kdialog --error`, else `zenity --error`, else `notify-send`; use it at the three places. On Linux add to the text which package to install for AMD, Intel, NVIDIA, and `vulkan-swrast` as the slow way without a card.
Remove GL from the list. Package: depend on `vulkan-icd-loader` and `vulkan-driver` (a virtual package). **Test:** `VK_LOADER_DRIVERS_DISABLE='*'`, Xvfb, a stand-in `kdialog` in `PATH` that writes its arguments to a file.

## gpu-14 A lost device is noticed late (minor)

`removed_reason` is always `None` off Windows (`context.rs:886-911`), so `notice_loss` (`:832-844`) before egui's buffers (`apps/bae/src/ui/renderer.rs:315-320`) sees a loss only if wgpu has reported it already. If the card is lost between that and
the buffer writes, egui-wgpu panics (places in gpu-1) and a release build ends without recovery. When: driver reset after a hang, suspend with NVIDIA. Autosave exists, so work is not all gone. **Do:** in `notice_loss` call `device.poll(PollType::Poll)` first (it asks the fence, and a lost device answers with an error: to be tried)
and then look at `is_lost`; and patch the two `expect`s through an own copy of the write (skip the picture if the buffer is refused). **Test:** `BAE_DEBUG_LOSE_CARD` (`simulate_device_loss`, `context.rs:848`) during a preview,
20 times: the window must come back each time.

## gpu-15 Plug-in frames are copied (minor)

`crates/bae-gpu/src/external.rs:144-150`: "external memory is only wrapped on Metal and Direct3D 12". `crates/bae-aex/src/gpu_frame.rs:458-485` then copies through buffers: right pictures, slower. The log says it once (tried). **Do:** VK_EXT_external_memory_host:
import the shared memory (page-aligned, size a multiple of `minImportedHostPointerAlignment`) as a buffer with `VkImportMemoryHostPointerInfoEXT`, wrap it with `create_buffer_from_hal`. The extension must be enabled in `vulkan/adapter.rs:1344-1364` (only fd and dma_buf are).
Only after plug-ins run at all. **Test:** lavapipe has the extension; compare frames of both ways.

## gpu-16 Vector drawings are not shared between renders (minor)

`SharedDrawings` exists only on Windows and macOS (`crates/bae-vector/src/render.rs:944, 1354-1393, 1492-1570, 1624`). On Linux parallel renders draw the same shape or text once each. Read only; I saw nothing in it that is tied to a system, but the reason for the `cfg` is not
known to me: read the commit's comment before removing it. **Test:** `crates/bae-vector/tests/gpu.rs` with the pretended card.

## gpu-17 Noto Color Emoji in .aep (minor)

`crates/bae-text/src/named.rs:14, 97-112` (writing) maps `AppleColorEmoji` and `SegoeUIEmoji` to `EmojiOneColor`, After Effects' own emoji font. `NotoColorEmoji` is missing there: such a project opened in After Effects shows a missing font. **Do:** add it. **Test:** unit test beside the existing one.

## gpu-18 Tests that assume another system, and a crash of the software driver (minor)

See "Tests on lavapipe" below for the list. To change: `bae-render` `kept_pictures` asks for equal bits (differences are at most 0.1245/255, one step of a half float): allow one step; `tests/pictures.rs:128-133` decides by `cfg(apple)`: ask
`unified_memory`; `deep_glow::what_is_around_an_image_does_not_show` misses its limit by a hair (0.00107 against 0.001): 0.0015 on software adapters. Tests for Arial skip in silence: with gpu-3 let them accept a metric-equal font for layout, and print the number of skipped ones.

**Crash (tried, every time):** `bae-effects` `generate::paint_bucket_connectivity_and_jump_flood_stroke` ends with SIGSEGV on lavapipe of Mesa 25.2.8. gdb: in code llvmpipe compiled, it reads a buffer's address for lane 0 of 8 although no lane is active, and that
entry is zero. The shader (`crates/bae-effects/src/categories/generate/native/bucket.wgsl`, loops with atomics) has no access out of bounds that I can see, so I take it for a fault of the driver. Real cards do not use this driver. The other 23 tests of that
program pass one by one; skip this one on software adapters. Not tried with a newer Mesa.

## gpu-19 Two cards of the same name (cosmetic)

`apps/bae/src/graphics_card.rs:22-65` stores the name; `adapter_rank` compares names (`context.rs:1149-1176`). Two equal cards cannot be chosen apart. Add the PCI address (`AdapterInfo.device_pci_bus_id`) when names repeat.

---

## Works already (read, or tried where it says so)

- Vulkan is the only backend compiled for Linux, and it starts, draws and renders on lavapipe (tried).
- Features: none is required (`caps.rs:30-52`). Storage textures are `rgba16float`, `rgba32float`, `rgba8unorm`, `r32float`: basic Vulkan. No subgroups. Immediates only in a macOS shader. f16 only for plug-ins that ask. 16-bit norm formats only for media import, with a
  test for support. lavapipe has all of it (tried with an own Vulkan query and `bae gpu-info`).
- Large pictures: BAE knows the largest texture side and draws layers coarser or in parts (`pool.rs:165-330`, `renderer.rs:1558-1561`).
- Two cards (PRIME laptops): the discrete one is preferred, only cards that can show the window are taken, a card that gives no device is skipped, the card can be chosen in Preferences, and a chosen one BAE cannot start with is given up at the next start
  (`context.rs:599-647, 1141-1176`, `graphics_card.rs`).
- Software Vulkan is recognised, vector drawing goes to the processor then (`bae-vector/src/render.rs:288-294`) (tried).
- Vello's GPU path works on Vulkan: 13 vector and 16 text tests pass when llvmpipe is shown as a card (run by another step of this work).
- A lost device is made again up to three times, with a notice.
- Fonts are found with fontconfig, variable fonts get their named instances, fallback for Chinese, Japanese, Korean, Arabic, Hebrew, Hindi, Thai and vertical text are right (tried).
- Missing fonts are told at opening ("Resolve Fonts", tried), in File > Find Missing Fonts, in the render queue and by `bae render` in its report (tried).

## Tests on lavapipe

Run by another step of this work with `BAE_REQUIRE_GPU=1 BAE_GPU_BACKEND=vulkan BAE_GPU_ADAPTER=software VK_LOADER_DRIVERS_SELECT='*lvp*'` and an own `BAE_HOME`; I read its logs. The ten single `generate` tests I ran myself.

| Crate | Result |
| --- | --- |
| bae-vector | all pass; the 13 GPU tests skip on a software adapter, pass when it is shown as a card |
| bae-text | all pass but `layout::vertical_columns_keep_punctuation_and_combined_digits_together` (`tests/layout.rs:473`; cause not established, the Chinese font there is WenQuanYi) and one of `named_instances` (NotoSansSyriac-Thin of that machine). Most comparisons with After Effects **skip**: no Arial (`tests/gpu.rs:167, 320, 392, 499, 657, 711, 814`, `ae_layouts.rs:78`), no Chinese font (`gpu.rs:88`), no STIX Two (`:578`) |
| bae-render | 38 of 40 programs pass; `kept_pictures` (6 tests) and `pictures` (1): see gpu-18. Without any test on Linux: footage_memory, movie_segments, odd_sizes, small_card |
| bae-effects | when I last looked 41 programs were through (up to `perspective`), 36 pass. Not all: `deep_glow`, `generate`, `ink`, `integer_range`, `kept_pictures`. `deep_glow` 7 of 8 and `generate` 23 of 24: see gpu-18. `ink`: Smart Blur on a cropped input is off by 0.0071 (`tests/ink.rs:489`). `integer_range`: Bezier Warp gives 0.498 of a level between two levels (`:115`). `kept_pictures`: Box Blur, 8 bit, Full, does not give equal bits (`:113`), like the program of that name in bae-render. The causes of these last three I did not look for. The rest, `ae_golden` included, was still running |

Limits are wider on software adapters: 4 times (`crates/bae-effects/tests/common/mod.rs:33`), golden frames +2 levels at most, +0.5 on average (`tests/ae_golden.rs:1-4`). BetterEffects' own checks never run GPU tests on Linux.

## Not checked

- Any real card or driver: RADV, ANV, NVIDIA (550 and later), NVK; suspend and resume; hybrid laptops; more than one monitor; variable refresh.
- How gpu-2 looks on a screen: from source and arithmetic only. NVIDIA's Wayland surfaces and X11 with HDR.
- Speed of anything on a real card; whether shader compile pauses are felt (gpu-10).
- Whether Mesa's present blocks for hidden windows with compositors older than KWin 6.4.
- `bae-effects` tests after `perspective`; why `vertical_columns...`, `ink` (Smart Blur) and `integer_range` (Bezier Warp) fail, and whether a real card shows the same.
- Third-party fonts with COLR v1 or SVG glyphs.

---

## Appendix: a pretended graphics card

It shows lavapipe as a discrete card with separate memory and a small processor-visible window. It tests gpu-1, 5, 6 and Vello's GPU path without a card.

```sh
mkdir -p pretend && gcc -O1 -shared -fPIC -o pretend/libvulkan.so.1 heaps.c -ldl -lpthread     # needs libvulkan-dev
LD_LIBRARY_PATH=$PWD/pretend VK_LOADER_DRIVERS_SELECT='*lvp*' BAE_GPU_BACKEND=vulkan BAE_HOME=$PWD/home \
  PRETEND_VRAM_MB=8192 PRETEND_BAR_MB=256 PRETEND_BAR_OTHERS_MB=240 bae --headless --smoke-test 3
```

The path of the real library in `real()` is Ubuntu's; on CachyOS it is `/usr/lib/libvulkan.so.1`.

```c
/* Test aid: a libvulkan.so.1 that hands everything on to the real loader, but shows the
 * processor's driver (lavapipe) as a graphics card with memory of its own and only a small
 * window of it the processor can write to, as cards without Resizable BAR have.
 *   heap 0: VRAM            type 0: DEVICE_LOCAL
 *   heap 1: system memory   type 1: HOST_VISIBLE|HOST_COHERENT   type 3: + HOST_CACHED
 *   heap 2: the window      type 2: DEVICE_LOCAL|HOST_VISIBLE|HOST_COHERENT
 * PRETEND_VRAM_MB (8192), PRETEND_BAR_MB (256), PRETEND_BAR_OTHERS_MB (0: what other
 * programs use of the window), PRETEND_VRAM_OTHERS_MB (0), PRETEND_LOG=1 (allocations). */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <vulkan/vulkan.h>
#define MB (1ull << 20)
static uint64_t env(const char *n, uint64_t d) { const char *v = getenv(n); return v ? strtoull(v, 0, 10) : d; }
static PFN_vkGetInstanceProcAddr real(void) {
  static PFN_vkGetInstanceProcAddr g;
  if (!g) {
    void *h = dlopen("/usr/lib/x86_64-linux-gnu/libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (h) g = (PFN_vkGetInstanceProcAddr)dlsym(h, "vkGetInstanceProcAddr");
    if (!g) abort();
  }
  return g;
}
static struct { VkDeviceMemory m; uint64_t size; int heap; } held[65536];
static uint64_t used[3];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static const int heap_of[4] = {0, 1, 2, 1};
static uint64_t others(int h) { return h == 0 ? env("PRETEND_VRAM_OTHERS_MB", 0) * MB : h == 2 ? env("PRETEND_BAR_OTHERS_MB", 0) * MB : 0; }
static uint64_t size_of(int h) { return h == 0 ? env("PRETEND_VRAM_MB", 8192) * MB : h == 2 ? env("PRETEND_BAR_MB", 256) * MB : 16384 * MB; }
static PFN_vkGetPhysicalDeviceProperties p1; static PFN_vkGetPhysicalDeviceProperties2 p2;
static PFN_vkAllocateMemory al; static PFN_vkFreeMemory fr; static PFN_vkGetDeviceProcAddr gdpa;
static PFN_vkGetBufferMemoryRequirements b1; static PFN_vkGetBufferMemoryRequirements2 b2;
static PFN_vkGetImageMemoryRequirements i1; static PFN_vkGetImageMemoryRequirements2 i2;
static void card(VkPhysicalDeviceProperties *p) { if (p->deviceType == VK_PHYSICAL_DEVICE_TYPE_CPU) p->deviceType = VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU; }
static void VKAPI_CALL props1(VkPhysicalDevice d, VkPhysicalDeviceProperties *p) { p1(d, p); card(p); }
static void VKAPI_CALL props2(VkPhysicalDevice d, VkPhysicalDeviceProperties2 *p) { p2(d, p); card(&p->properties); }
static void VKAPI_CALL mem1(VkPhysicalDevice d, VkPhysicalDeviceMemoryProperties *m) {
  (void)d; memset(m, 0, sizeof *m);
  const VkMemoryPropertyFlags L = VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT, H = VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT;
  const VkMemoryPropertyFlags f[4] = {L, H, L | H, H | VK_MEMORY_PROPERTY_HOST_CACHED_BIT};
  m->memoryTypeCount = 4; m->memoryHeapCount = 3;
  for (int i = 0; i < 4; i++) { m->memoryTypes[i].propertyFlags = f[i]; m->memoryTypes[i].heapIndex = heap_of[i]; }
  for (int h = 0; h < 3; h++) { m->memoryHeaps[h].size = size_of(h); m->memoryHeaps[h].flags = h == 1 ? 0 : VK_MEMORY_HEAP_DEVICE_LOCAL_BIT; }
}
static void VKAPI_CALL mem2(VkPhysicalDevice d, VkPhysicalDeviceMemoryProperties2 *m) {
  mem1(d, &m->memoryProperties);
  for (VkBaseOutStructure *s = m->pNext; s; s = s->pNext)
    if (s->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT) {
      VkPhysicalDeviceMemoryBudgetPropertiesEXT *b = (void *)s;
      memset(b->heapBudget, 0, sizeof b->heapBudget); memset(b->heapUsage, 0, sizeof b->heapUsage);
      pthread_mutex_lock(&lock);
      for (int h = 0; h < 3; h++) { /* as RADV: what is free, and what this program has */
        uint64_t all = used[h] + others(h), size = size_of(h);
        b->heapUsage[h] = used[h]; b->heapBudget[h] = (size > all ? size - all : 0) + used[h];
      }
      pthread_mutex_unlock(&lock);
    }
}
static VkResult VKAPI_CALL allocate(VkDevice d, const VkMemoryAllocateInfo *a, const VkAllocationCallbacks *c, VkDeviceMemory *out) {
  VkMemoryAllocateInfo b = *a; int h = heap_of[a->memoryTypeIndex & 3]; b.memoryTypeIndex = 0;
  if (getenv("PRETEND_LOG")) fprintf(stderr, "pretend: %llu KiB of heap %d (it has %llu MiB)\n", (unsigned long long)a->allocationSize >> 10, h, (unsigned long long)used[h] >> 20);
  VkResult r = al(d, &b, c, out);
  if (r == VK_SUCCESS) {
    pthread_mutex_lock(&lock);
    for (int i = 0; i < 65536; i++) if (!held[i].m) { held[i].m = *out; held[i].size = a->allocationSize; held[i].heap = h; used[h] += a->allocationSize; break; }
    pthread_mutex_unlock(&lock);
  }
  return r;
}
static void VKAPI_CALL release(VkDevice d, VkDeviceMemory m, const VkAllocationCallbacks *c) {
  if (m) {
    pthread_mutex_lock(&lock);
    for (int i = 0; i < 65536; i++) if (held[i].m == m) { used[held[i].heap] -= held[i].size; held[i].m = 0; break; }
    pthread_mutex_unlock(&lock);
  }
  fr(d, m, c);
}
static void VKAPI_CALL breq1(VkDevice d, VkBuffer b, VkMemoryRequirements *r) { b1(d, b, r); r->memoryTypeBits = 15; }
static void VKAPI_CALL breq2(VkDevice d, const VkBufferMemoryRequirementsInfo2 *i, VkMemoryRequirements2 *r) { b2(d, i, r); r->memoryRequirements.memoryTypeBits = 15; }
static void VKAPI_CALL ireq1(VkDevice d, VkImage b, VkMemoryRequirements *r) { i1(d, b, r); r->memoryTypeBits = 1; }
static void VKAPI_CALL ireq2(VkDevice d, const VkImageMemoryRequirementsInfo2 *i, VkMemoryRequirements2 *r) { i2(d, i, r); r->memoryRequirements.memoryTypeBits = 1; }
static PFN_vkVoidFunction swap(const char *n, PFN_vkVoidFunction f);
static PFN_vkVoidFunction VKAPI_CALL device_proc(VkDevice d, const char *n) { return swap(n, gdpa(d, n)); }
static PFN_vkVoidFunction swap(const char *n, PFN_vkVoidFunction f) {
  if (!f) return f;
#define IS(name, slot, fn) if (!strcmp(n, name)) { slot = (void *)f; return (PFN_vkVoidFunction)fn; }
  IS("vkGetPhysicalDeviceProperties", p1, props1) IS("vkGetPhysicalDeviceProperties2", p2, props2) IS("vkGetPhysicalDeviceProperties2KHR", p2, props2)
  IS("vkAllocateMemory", al, allocate) IS("vkFreeMemory", fr, release) IS("vkGetDeviceProcAddr", gdpa, device_proc)
  IS("vkGetBufferMemoryRequirements", b1, breq1) IS("vkGetBufferMemoryRequirements2", b2, breq2) IS("vkGetBufferMemoryRequirements2KHR", b2, breq2)
  IS("vkGetImageMemoryRequirements", i1, ireq1) IS("vkGetImageMemoryRequirements2", i2, ireq2) IS("vkGetImageMemoryRequirements2KHR", i2, ireq2)
  if (!strcmp(n, "vkGetPhysicalDeviceMemoryProperties")) return (PFN_vkVoidFunction)mem1;
  if (!strcmp(n, "vkGetPhysicalDeviceMemoryProperties2") || !strcmp(n, "vkGetPhysicalDeviceMemoryProperties2KHR")) return (PFN_vkVoidFunction)mem2;
  return f;
}
__attribute__((visibility("default"))) PFN_vkVoidFunction VKAPI_CALL vkGetInstanceProcAddr(VkInstance i, const char *n) {
  if (!strcmp(n, "vkGetInstanceProcAddr")) return (PFN_vkVoidFunction)vkGetInstanceProcAddr;
  return swap(n, real()(i, n));
}
```

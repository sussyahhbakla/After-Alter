# Faults found while the English manual was written (31 December 2026)

Whoever wrote a page had to read how the program does a thing, and often tried it. This is what was wrong. Most of it is
not about Linux: BetterEffects does it on every system. "Tried" means seen in the running program, "read" means read in
the code only and to be tried before it is repaired. Line numbers are of commit `e8edfa2`.

The last column names the package that repairs it (`PLAN.md`, section 4; `expressions` and `gaps` are new).

## Work is lost, or comes out wrong

| No. | What | Where | | Who |
| --- | --- | --- | --- | --- |
| man-1 | Named versions and branches of an After Effects project are gone after closing it: "Version 1" saved in an `.aep`, Ctrl+S, quit, opened again: the Version History is empty. No warning, no star in the title | `apps/bae/src/document.rs` (`save_versions` does nothing for them, `write`), `document/saving.rs` (`mark_versions_saved`) | tried | gaps |
| man-2 | File > Create Proxy > Movie, and Post-Render Action: Set Proxy with a picture sequence, set the proxy to the 30 frames per second of Preferences > Import, not to the rate of the render. In a comp of 10 fps frame 10 showed picture 19 | `crates/bae-ui-motion/src/import.rs` 639 (`set_proxy_to`); `import_rendered` below it does it right | tried | gaps; then step 6 of "Make a proxy of a composition" goes out of `docs/user/en/proxies.md` |
| man-3 | A file window that never appears: Create Proxy and "Output To:" propose a folder that often does not exist yet, zenity is started inside it and fails, and only the log says so | `render_queue.rs` (`create_proxy`), rfd's `zenity.rs` 69 | tried | session (the same with kdialog and the portal; a message whenever a file window cannot open) |
| man-4 | Layer > Create > Create Shapes from Vector Layer loses text, pictures and clipping of an Illustrator or PDF drawing without a word | `crates/bae-interop-ai/src/import.rs` (`write_vector_contents` returns warnings), `crates/bae-motion/src/vector_outlines.rs` 95 throws them away | tried | gaps |
| man-5 | Apply Color LUT: nothing in the interface chooses the file, so a newly applied one does nothing | `crates/bae-effects/definitions.tsv` 150 (`<LUT not set>`) | read | gaps |
| man-6 | Post-Render Action (Set Proxy, Import, Import & Replace Usage) runs only while the Render Queue panel is drawn: with another tab in front it waits | `render_queue.rs` ~3440 (`RenderQueuePanel::contents`) | read | gaps |
| man-7 | In an `.aep` with the folder "Solids" a new null layer makes a second folder "solids" | `crates/bae-motion/src/layer.rs` (`add_solid`), `crates/bae-ui-motion/src/common.rs` 2237 passes the name for solids and adjustment layers only | tried | gaps |
| man-8 | Fonts that pacman installed count as fonts of the system: `.baez` and Package Project never take one along, not even Arial from `ttf-ms-fonts` | `crates/bae-package/src/fonts.rs` (`is_system_font`) | read | gaps: take along what the usual distribution packages of free fonts do not have |

## Expressions

| No. | What | Where | | Who |
| --- | --- | --- | --- | --- |
| man-9 | The text style has `setHorizontalScale` and `setVerticalScale`; After Effects calls them `setHorizontalScaling`, `setVerticalScaling`. The right names end in an error | `crates/bae-anim/src/expr/prelude.js` 1287, `docs/spec/ae/transform-keyframes-expressions.md` 3541 | tried | expressions |
| man-10 | Words of After Effects 25 and 26 are missing: `nextKey`, `previousKey`, `layerByComment`, the text and the items of a dropdown, `replaceText`, the text style's kerning, ligatures, digits, paragraph margins and spacing | `prelude.js` | tried | expressions |
| man-11 | `transform("Position")`, `transform(2)`, `thisComp.layer("A").transform("Position")` give "TypeError: not a function"; `thisLayer("Transform")("Position")` works | `prelude.js` ~1583 (`get transform`) | tried | expressions |
| man-12 | `text.animator(1).selector("Range Selector 1")` fails for a selector made here although the Timeline shows this name: only the inner name `range_1` is stored, `.name` gives it, too. A script cannot rename the selector | `expr/mod.rs` 3218 (`content_name`), `crates/bae-motion/src/text_animators.rs` (`add_selector`) | tried | expressions |
| man-13 | One number on Position or Scale of a layer without 3D: "must be of dimension 3, not 1". After Effects says 2 (`expressions-compat.md` 118) | `expr/mod.rs` ~873 | tried | expressions |
| man-14 | `transform.xPosition` without separated dimensions: "property transform:position_x does not exist", an inner name in a message for the user | `prelude.js` | tried | expressions |
| man-15 | The parameters of a marker are always empty | `prelude.js` 1833 (`this.parameters = {}`) | read | expressions |
| man-16 | The Graph Editor never draws the result of an expression, and the row of an expression has no Show Post-Expression Graph button | `crates/bae-ui-motion/src/graph.rs` ~577 (`sample`), the spec 1119 | read | expressions |
| man-17 | The pick whip of an expression and Copy with Property Links do nothing for Audio Levels, text animators and selectors, the options of cameras, lights and materials, although the engine reads most of them | `crates/bae-ui-motion/src/expr.rs` ~32 (`property_ref`) | read | expressions |
| man-18 | Preferences > Scripting & Expressions > Folding changes only the preview in that window, not the field in the Timeline | `crates/bae-ui/src/settings/expression_preview.rs` 14 | read | expressions |

## After Effects can do it, here it is missing

| No. | What | Where | | Who |
| --- | --- | --- | --- | --- |
| man-19 | An effect cannot be limited to a mask: Compositing Options has only Effect Opacity. Masks that come with an `.aep` are drawn, but not seen and not to be changed | `crates/bae-ui-motion/src/props.rs` ~985 | read | gaps |
| man-20 | Dropdown Menu Control: no Edit... for its entries | `crates/bae-ui-motion/src/effects/mod.rs` ~274 | read | gaps |
| man-21 | Composition > Add to Render Queue takes only the open comp, not the ones selected in the Project panel; none can be dragged onto the Render Queue panel | `render_queue.rs` | tried | gaps |
| man-22 | Create Proxy and Set Proxy are gray in the context menu of footage. File > Create Proxy with footage selected makes a proxy of the open comp instead | `context_menu.rs` 773, `render_queue.rs` 3166 | tried | gaps |
| man-23 | Shift+Space does the same as Space; in After Effects it has settings of its own in the Preview panel | `crates/bae-catalog/src/keys.rs` 238, 252 (`alternate`), `actions.rs` ~4312 does not read it | read | gaps |
| man-24 | The switch on the row of a drawing is called Collapse Transformations; on drawings it is Continuously Rasterize | `crates/bae-ui-motion/src/timeline/rows.rs` 50 | read | gaps |
| man-25 | A PDF that needs a password or forbids copying is reported as "their format is not supported"; the reason is known and dropped | `crates/bae-import/src/lib.rs` ~293, `crates/bae-ui-motion/src/import/verify.rs` (`report`) | read | gaps |
| man-26 | The yellow triangle says "This effect works in 8 bits per channel" also for the 72 effects that work in 16 bits, when the project has 32 | `effects/controls.rs` ~678, `effects/mod.rs` 112 | read | gaps |

## Keys

| No. | What | Where | | Who |
| --- | --- | --- | --- | --- |
| man-27 | A key matches by its letter or by its place on an American keyboard, the first one wins. On a German keyboard Ctrl+Y undoes instead of making a solid, Ctrl+Shift+Y redoes, Y takes the Zoom tool, AltGr+8 in the Timeline goes to marker 8 | `crates/bae-ui/src/keymap.rs` ~96 (`Chord::matches`), ~505 (`match_event`), `crates/bae-ui-motion/src/tools/mod.rs` ~345 | read | input |
| man-28 | Shift with Num 1 to 9 arrives as End, Down, Page Down … while NumLock is on, so it neither adds layers to the selection nor sets the paint flow | `apps/bae/src/shell/numpad.rs` (`key`, `restore_shift`) | read | input |
| man-29 | The Keyboard Shortcuts window writes "Return" and "Escape", the menus "Enter" and "Esc" | `crates/bae-ui/src/workbench/shortcuts/text.rs` 151 | read | input |
| man-30 | The table calls Return (rename the layer) missing although it works | `crates/bae-catalog/src/keys.rs` | tried | input |

## Texts and small things

| No. | What | Where | Who |
| --- | --- | --- | --- |
| man-31 | The sliders of the presets that come with the program are called "Duration 时长" and "Amount 数量" in the English interface | `plugins/market/{entrances,loops,text-motion}/presets/*.baepreset`, `market/packages` | gaps |
| man-32 | Package Project shows the number under "Consolidate and Trim" without its label "Include Handles:" | `dialogs/package_project.rs` 347, `fields.rs` 88 | gaps |
| man-33 | Where no backup folder can be made, the backup is called "… BAE 备份 <number>.aep" in English, too | `crates/bae-interop-ae/src/aep/update/backups.rs` 61 | gaps |
| man-34 | Activity Log: in a narrow column its buttons lie on the "Show:" menu. Version History: "Merge..." is cut off | `crates/bae-ui-collab/src/activity.rs` ~287, `panel.rs` ~555 | gaps |
| man-35 | "1 changes, 1 where both changed the same thing.", "Online · 1 others" | `crates/bae-ui-collab/src/merge.rs` 187, `apps/bae/src/collab.rs` (`folder_line`) | gaps |
| man-36 | The state in the toolbar says "Project Folder" for a single `.bae`; for an After Effects project "This project is a single file: one person edits it at a time.", though a `.bae` is a single file, too | `apps/bae/src/collab.rs` (`Badge::ui`) | gaps |
| man-37 | Render Settings: "Use comp's frame rate10.00", "Use this frame rate:30". The summary of the format options always says 24 bit | `dialogs/render_output.rs` 403, 410, `sub_dialog` | gaps, after media |
| man-38 | One format has two names: "H.265 (HEVC)" and "HEVC", "WAV" and "Waveform Audio (WAV)" | `render_queue.rs` (`format_label`) | gaps |
| man-39 | "This layer's footage is no OpenEXR file", "in After Effects neither"; British spelling in `project.rs` 2831, 2835, `crates/bae-interop-ai/src/unlike.rs` 50 and nine `plugins/market/*/bae-plugin.toml`; "▸" and ">" in menu paths | `effects/exr.rs` | gaps |
| man-40 | Preferences > Project: "Your Name for Collaborators:" shows its own label as the hint | | gaps |
| man-41 | Two tips name `bridges/ae/bae-export.jsx` and "Control+8 on macOS" | `assets/tips/tips.toml` | gaps |
| man-42 | A log line with a run of blanks | `crates/bae-host/src/files.rs` (`read_shared`) | gaps |
| man-43 | Help > System Compatibility Report always says "No conflicts to report.", without a graphics card, too | `actions.rs` ~2167 | gaps |
| man-44 | `docs/plugins/scripting.md` 226 (Chinese) says that `let` and arrow functions work and `#include` is ignored; both are the other way round | | gaps |

## Known before, or already in the hands of a package

`aex`: "Search Again" does nothing without a runner (packs put into the folder by hand appear only after a restart), the
Mac's folders and the antivirus in Preferences > Plug-in & Script Folders, the notice "1 plug-in could not be loaded" at
every start, the message about a misplaced `.aex`. `footage`: After Effects' settings on a Windows disk, the folder
`Plug-ins`, `Folder.appData` and its neighbours, numbered pictures. `media`: "Device Class" with ASIO and MME. `input`:
"Reveal in Explorer", "Mercury GPU Acceleration (DirectX)", drawings from the clipboard. `fonts`: the triangle for "in"
that shows as "?". `desktop`: the plug-ins that come with the program.

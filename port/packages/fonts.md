# Package `fonts`: fonts and text

Entries: `gpu-3`, `gpu-4`, `gpu-12` (= `ui-22`), `gpu-17` in `docs/linux/audit/gpu.md`; `ui-11`, `ui-12` in `ui.md`; the font tests that fail on this machine in `tests.md`
section 8 (`vertical_columns_keep_punctuation…`, `instances_are_as_wide…`).

What the owner must get: a project made on Windows or a Mac with Arial, Times New Roman, Courier New, Helvetica, Calibri, Segoe UI, Verdana, Georgia,
Impact, Comic Sans … shows text of the same width and kind on CachyOS instead of Noto Sans for all of them; emoji in colour in
layers and in the interface; fonts installed while BAE runs appear without a restart, as in After Effects; every sign of the interface can be read.

Decisions:
- What After Effects does stays right: a font that is missing is reported as missing and its name is kept in the project and in what is saved. Only the drawing
  uses the stand-in. A stand-in with the same widths (Liberation, Carlito, Caladea, Gelasio, Croscore) goes before one that only looks similar.
- Use what the user has: first fontconfig's own aliases if they give a metric-compatible font, then our table, then the kind of font
  (serif, sans, mono), then Noto Sans. Bold and italic must stay bold and italic.
- The interface must look right on a CachyOS with only its standard fonts. If a font for signs or the interface has to be shipped, it has to be under a free
  licence (OFL or the like), small, with its licence beside it, and the reason in the report.
- The user can also copy fonts into a folder (`BAE_FONTS`, `~/.local/share/fonts`): check that this works, also for Windows fonts brought along.

Files you own: `crates/bae-text`, the font parts of `crates/bae-ui` and `bae-gpu`, `bae-interop-ae`'s font names where `gpu-17` needs it.

## Decided after the first check (19:20 UTC): for whoever repairs its findings

- **Fonts that change while the Render Queue renders** (`gpu-12`, `font_changes/linux.rs`): already repaired on the branch `work/repairs2` (commits `afbebbb` and
  `4da3654`: `follow()` waits while `bae_ui_motion::render_queue::keeps_fonts` says so). It is merged after your package. Leave `font_changes`, `fonts_in` and
  `render_queue.rs` as they are.
- **The font new text is stored with:** the one that is really there and that the Type tool stores (Liberation Sans), however the text is made: the menu, the shortcut, the
  Paragraph panel, a double click on the Type tool, scripts that name none. Then the Character panel shows a font without brackets, with its styles. An `.aep` that goes to
  another computer keeps that name; that is said nowhere yet, so add one sentence to `docs/user/en/text.md` if it fits there.
- The interface's font and the stand-ins need outlines (both findings), the stale answer about emoji after new fonts, faded emoji: repair them.
- The three `unwrap()` in `vendor/vello/src/scene.rs`: repair them too (skip the glyph), a note in its `BAE-PATCH.md`; a damaged font must not end the program.
- `gsfonts`, `ttf-caladea`: add them to the table in `docs/user/en/linux.md` and to `optdepends` in `packaging/arch/ready/PKGBUILD` and `packaging/arch/source/PKGBUILD`, if they
  are not there.

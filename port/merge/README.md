# Merging the nine packages: known conflicts

`git merge --no-ff -F port/merge/<name>.txt work/<name>`; `try.sh` tells beforehand which ones conflict and changes nothing.

- **gpu**: `crates/bae-media/src/lib.rs`: `mod linux_heif;` and `mod linux_memory;`, each with its own `#[cfg(target_os = "linux")]`. In `render_queue.rs` their message `CARD_LOST` and my `gpu_after_loss` go together.
- **footage** (after desktop): `crates/bae-platform/src/lib.rs` (`message` and `mounts`, each with its cfg), `apps/bae/src/shell/mod.rs` (`mod given;` and footage's cfg line of `import_options`).
- **gpu/desktop**: `apps/bae/src/shell/mod.rs`, `resumed`: the block with `no_start_linux::opens_driver()` stays before `create_view`.
- **window**: `assets/linux/io.github.felixdad.bae.desktop`: desktop's `Keywords` lines.
- **session**: `crates/bae-shell/Cargo.toml`: window's winit line (x11 and wayland features), `x11rb.workspace = true` once.
- **leaving**: `apps/bae/src/shell/file_dialog.rs`: `OpenDialog::shown_by(child.id());` and then `let (began, mut came) = (Instant::now(), false);`; the `.desktop` file, `Cargo.toml` and `lib.rs` (`mounts`, `pub mod own_program;`) as above;
  `watch_libraries` in `ends_linux.rs` keeps `no_start_linux::library_crashes()` and `only_one_linux::makes_room()`.
- `docs/linux/STATUS.md`: the version of `work/repairs2` wins.

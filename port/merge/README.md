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

## Rehearsed at 20:45 UTC

All nine merged one after the other on `af7365a` as they were then (local branch `rehearsal`, checkout `/home/user/wt/trial2`): the only conflicts are the ones above, git's `rerere` has the answers to all of them (`resolve.py`
takes conflicts by `ours`, `theirs`, `both` or a text). Then `aaa87fb`, `7de9ca6` and all of `work/repairs2` go on top without a conflict:

    git cherry-pick aaa87fb 7de9ca6 $(git rev-list --reverse --topo-order --no-merges 7de9ca6..work/repairs2)

and last `0001-A-movie-has-its-final-name-once-it-is-complete.patch` (made with `movie_names.py`, with two lines for the manual): `git am`.

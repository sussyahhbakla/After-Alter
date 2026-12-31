# Package `leaving` (`session`, step 2): log-out, kill, start errors

After `window`, `desktop` and `session` are merged. `/home/user/port/audit/PLAN.md` 4.2 has the entries, edge cases and tests: `shell-3` (signals and a kept copy first; being asked at log-out only if it works on Plasma 6), the rest of `shell-9`, `shell-12`, `shell-15`. Then look whether `shell-20`, `shell-21`, `shell-22` are done by `footage`, `fonts`,
`media`, and finish what is not. `/home/user/port/audit/plasma6.md` goes before the notes.

What the owner must get: when the computer is shut down, logged out or the program is ended from outside, the work is not lost: a copy is there and offered at the next start; when the program cannot start, a window says why and what to do; a project opened by double click brings the program to the front; after an update everything
still works until the program is started anew.

Files you own: `apps/bae/src/{emergency.rs,session.rs}`, `apps/bae/src/shell/leaving.rs`, `crates/bae-platform/src/{process.rs,single_instance.rs,session_end.rs,crash.rs}`, `crates/bae-plugin/src/native/runner.rs`, the first lines of `apps/bae/src/main.rs`.

Try the release program too: it aborts on a panic (`Cargo.toml`, `panic = "abort"`), test programs unwind.

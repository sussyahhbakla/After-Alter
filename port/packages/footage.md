# Package `footage`: footage paths, import, scripts

Entries: `1`, `2`, `5`, `6`, `8`, `9`, `10`, `11`, `12`, `13`, `14`, `15`, `16`, `17` in `docs/linux/audit/ae-content.md`; `ui-16`, `ui-21` in `ui.md`.
(Not `3` and `4`, extension panels, and not `7`, drops: others.)

What the owner must get: a project folder copied from Windows or a Mac opens with all its footage, whatever the letter case, the accents (NFC/NFD), the drive letters
and the home folders say; File > Import behaves like After Effects with numbered pictures (the import window has the "sequence" choice); scripts made for Windows and
Mac find their folders and files; the usual places are offered.

Decisions:
- Keep in the project what the file said. Looking elsewhere must never change what is saved until the user relinks (as macOS/Windows do it; follow the reports).
- Searching must not block: network disks and big folders go through the existing background way; put limits on the number of folders looked at.
- A path that exists exactly as written always wins over a similar one.
- `$.os`, `system.osName`, `Folder.fs`/`File.fs`: decide by what most scripts check for. They branch on "Windows" or "Mac"; the report says which answer works better.
  Whichever is chosen, `system.callSystem` must do something sensible with the commonest commands of that choice, or say plainly that it cannot.

Files you own: `crates/bae-interop-ae` (paths, relinking), `crates/bae-host` (opening, copies), `crates/bae-script`, `crates/bae-platform/src/dirs.rs` and file name helpers, the import parts of
`crates/bae-ui-motion` (File > Import, Media Browser), `assets/linux/install.sh` only for entry 15.

## Decisions of the coordinator for the repair (31 December, 21:40 UTC)

All four major findings of the reading check are right and are repaired. The minor ones too, as far as said here. In this order:

1. **A script that copies a file onto itself in other letter case empties it** (`script_services.rs:1104`): as proposed. Nothing on the disk may change; the script is told `false` with an error, as After Effects does on a file system without
   letter case. Test with the content read afterwards. Look at the other calls that go through `on_disk` with two paths (move, `rename`, a movie or a frame written over its own source) for the same trap.
2. **A sequence taken from another project's folder** (`elsewhere.rs:263`): a folder the user chose for *another* project is a hint, never a proof.
   - Such a find is never `sure`, so it approves no file of another length.
   - Where no length is known, a remembered folder is one place among the others: the file on a mounted disk, or in a second place, makes it ambiguous, and the project's other files decide.
   - If another file of this project from the same recorded folder has a known length and does *not* fit in the remembered folder, that folder is not this project's: it is left out for the whole project.
   - If it is the only one and nothing speaks against it, it is used (that is what the list is for), but **said**: `bae render` lists it under `warnings` ("taken from …, the folder chosen for another project"), and the window says it once per opened
     project, with the folder. A wrong picture in an export without a word is the worst that can happen here; one line too many is not.
3. **Vietnamese and Hebrew text** (`code_page_linux.rs:119`): as proposed, with whole texts and single characters in the test.
4. **The window waits for a share when a script asks for footage** (`script_services.rs:873`): on the interface thread only what is known already. If nothing is known yet, answer by what the project says and let the scan go on in the background.
   Never `.in_time()` there. Look for other script calls on that thread which touch a disk of somebody else's.
5. **New Composition From Footage with a numbered picture does not open the composition** (`import.rs:361`): as proposed. The owner will use this every day.
6. **The same disk or share by two paths** (`elsewhere.rs:281`): one file is counted once (device and inode; for shares server, share and way).
7. **Shares below /srv, /var, /opt, /root, /tmp** (`mounts.rs:654`): as proposed.
8. **A server that is off and whose name is unknown** (`mounts.rs:582`): as proposed, with the address that `/proc/self/mountinfo` has.
9. **Save As to another disk loses the way** (`embed.rs:266`): as proposed.
10. **The list of remembered folders** (`main.rs:108`): no new page in the Preferences now (that comes with the package `gaps`). Write into the manual, `docs/user/en/linux.md`, section "Projects from Windows or a Mac", behind the sentence "BetterEffects remembers
    the folder …", one sentence on how to make it forget them: close BetterEffects and delete `~/.local/state/bae/footage-folders.json`. (`docs/user/en/linux.md` was changed by the coordinator in the sections Install and Import files: touch only that place.)

What the other check brings on top: blockers and majors are repaired, minors where the repair is small; the rest goes to the report with a sentence why. When everything is committed, end your work with a clean tree: the coordinator merges the branch at once, the last
look goes on meanwhile.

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

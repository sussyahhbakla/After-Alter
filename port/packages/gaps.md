# Package `gaps`: everyday things that are wrong or missing, found while the manual was written

Entries: `man-1`, `man-2`, `man-4` to `man-8`, `man-19` to `man-26`, `man-31` to `man-44` in `docs/linux/audit/manual-faults.md`. "Tried" was seen in a run, "read" has to be tried first: reproduce each before you repair it, and leave out what is no fault.

What the owner must get: nothing they made is lost without a word; what After Effects lets them do in the same place works here; no Chinese and no broken sentence in the English interface.

In this order:
1. Lost or wrong work: `man-1` (versions and branches of an After Effects project; keep them beside the file, as BAE keeps other things there, or say before closing that they will be gone), `man-2`, `man-6`, `man-4`, `man-7`, `man-8`, `man-5`.
2. Missing: `man-19` (which mask an effect works in; it is in the file and drawn already), `man-20`, `man-21`, `man-22`, `man-23`, `man-24`, `man-25`, `man-26`.
3. Texts and layout: `man-31` to `man-44`. With `man-31` look through all presets, plug-ins and texts that come with the program for Chinese in the English interface, not only the named ones: a test that finds them is worth more than the repair.

The manual (`docs/user/en`) says in several places how to get around these faults (proxies step 6, "first slider", working-together about versions, effect-reference about Apply Color LUT and masks): change the page in the same commit as the fault.

Start only after `media`, `footage`, `session` and `window` are merged: they change `render_queue.rs`, `import.rs`, `render_output.rs`, `actions.rs`, `pages.rs`.
Files you own: the ones the entries name.

Seen by other packages and left to this one (31 December):
- "Resolve Fonts" is drawn over the box "Crash Repair Options" when a project with missing fonts was open at a crash. The question about the crash comes first (`leaving`).
- On native Wayland (not the default) a floating panel can hide the question at a log-out (`leaving`).
- The folders in which the user located footage are remembered for every project, and nothing in the program shows them. A small list with **Remove** in the Preferences, page Import; then the sentence about the file `footage-folders.json` in `docs/user/en/linux.md` goes (`footage`).

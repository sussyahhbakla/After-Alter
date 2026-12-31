export const meta = {
  name: 'interplay-review',
  description: 'Seven readers look for places where the nine merged parts of the port get in each other\'s way; every list is checked by somebody else',
  phases: [
    { title: 'Read', detail: 'one reader for each area where several parts meet' },
    { title: 'Doubt', detail: 'another one tries to refute each finding' },
  ],
}

// args: { tree: checkout of the merged state, commit, base: commit before the merges, bae: debug program of that state }
const p = args

const about = `The program is a port of BetterEffects ("BAE" in the code: an After Effects replacement in Rust, egui, winit 0.30, wgpu 30/Vulkan) to CachyOS Linux (Arch, KDE Plasma 6 on Wayland, BAE through XWayland by default). Nine
parts were made at the same time by nine engineers, each on a branch of their own, and are now put together for the first time: the checkout ${p.tree}, commit ${p.commit}; what all of them changed is
\`git -C ${p.tree} diff ${p.base} ${p.commit}\` (361 files; one part alone: \`git -C ${p.tree} diff cachyos...work/<name>\` with fonts, footage, media, gpu, desktop, window, session, leaving, deblur). Each part has been read and tried by itself.
Nobody has looked at them TOGETHER yet. That is your job: not the faults inside one part, but what goes wrong because two or more of them are there at the same time, and what one of them promises that another breaks.

What the parts do:
- fonts: stand-ins for missing fonts, emoji, the interface in the desktop's font, fonts installed while it runs (crates/bae-text, bae-ui/theme, apps/bae/src/shell/font_changes).
- footage: files of Windows/Mac projects found on this computer's disks and shares (bae_model::asset::{look_also, remember_in, elsewhere}, bae_platform::mounts, asked in child programs because a share may never answer), numbered pictures, folders, media browser, ae_prefs, scripts see a Mac.
- media: FFmpeg 8/9 libraries for reading, the ffmpeg program for writing, PulseAudio protocol of its own, ALSA last, HEIF (crates/bae-media: component, linux_ffmpeg.rs, playback/server.rs, linux_heif.rs).
- gpu: real memory numbers, a lost card is opened again up to eight times, then the next card or the processor (crates/bae-gpu, bae_ui::LoadedInto, apps/bae/src/shell).
- desktop: package for pacman (tools/linux/package.sh, packaging/arch), start errors in a box (apps/bae/src/shell/no_start_linux.rs, bae_platform::message, a watching shell), files given from outside (shell/given.rs), "Report a Problem", \`bae report\`, updater off.
- window: X11 through XWayland first (shell/window_system.rs, x11.rs), floating panels that stay in front, dock again, give way to questions, menus in windows of their own, dark title bar, KDE's own keys.
- session: KDE's kdialog as a modal window of BAE's (shell/file_dialog.rs, dialogs.rs), Save As that never replaces without a question (apps/bae/src/files.rs), double-click time, notice about .aex plug-ins.
- leaving: asked at log-out (XSMP: bae_platform::session_end), signals, the X server gone, crashes in libraries leave a copy and a report (shell/ends_linux.rs, emergency.rs, autosave.rs), one BAE at a time (shell/only_one_linux.rs), starts itself anew after an update (own_program.rs).
- deblur: the effect Camera-Shake Deblur.

Rules: only read. Build nothing (the machine is full: no cargo at all), change nothing in the checkout, no git command that writes. git, grep, sed and \`python3 -I\` are fine; scratch files in /home/user/tmp/interplay/<your part>. The lines of the change are the map, the code around them is the ground: open it.
The packages' task sheets are in /home/user/port/packages, the plan in /home/user/port/audit/PLAN.md, what a real Plasma does in /home/user/port/audit/plasma6.md. The owner is no programmer, uses After Effects daily, and lives with what you miss.
Report only what you can show in the code, with both places. No style remarks, nothing that only one part does wrong unless it loses work or ends the program. "I found nothing" is a good answer when it is true; say then what you followed through.`

const FINDINGS = {
  type: 'object',
  properties: {
    followed: { type: 'string', description: 'which ways through the code you followed from beginning to end, and what is all right' },
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          parts: { type: 'string', description: 'the parts that meet there' },
          places: { type: 'string', description: 'file:line of each side' },
          what: { type: 'string', description: 'what happens to the user, then why' },
          way: { type: 'string', description: 'the order of events or the input that leads there' },
          repair: { type: 'string', description: 'the smallest repair that is right, and a test for it' },
        },
        required: ['severity', 'parts', 'places', 'what', 'way', 'repair'],
      },
    },
  },
  required: ['followed', 'findings'],
}

const VERDICTS = {
  type: 'object',
  properties: {
    verdicts: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          number: { type: 'integer', description: 'number of the finding, from 0' },
          real: { type: 'string', enum: ['yes', 'no', 'cannot tell'] },
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          why: { type: 'string', description: 'the lines that decide it' },
          repair: { type: 'string', description: 'the right repair, corrected if the proposed one is wrong; empty if it is no fault' },
        },
        required: ['number', 'real', 'severity', 'why', 'repair'],
      },
    },
    more: { type: 'string', description: 'faults of the same kind that the reader missed, with places; empty if none' },
  },
  required: ['verdicts', 'more'],
}

const AREAS = [
  {
    key: 'start-and-end',
    prompt: `Your area: HOW THE PROGRAM STARTS AND ENDS (desktop, leaving, session, gpu, window). Follow each of these from the first line of main to the end of the process, and write down which code of which part runs in which order and on which thread: a normal start and Quit; a second start with and without files while the first is starting, busy, showing a
file dialog, hung, or leaving; start without a display, without Vulkan, with a driver that crashes or hangs or loses the device in the first picture (the watching shell of no_start_linux, set_farewell, crash hook, faults, DEVICE_TRIES); SIGTERM/SIGHUP/SIGINT/SIGABRT at each stage (before the event loop, while the window is made, while a dialog is open,
while the project loads, while saving, while rendering, while leaving already); XSMP log-out with a dialog open, with floating panels, with a lost card being opened again; the X server gone; a panic on a worker thread during each of these; Safe Mode and "start anew" after pacman replaced the program. Look for: a box that says the wrong thing or appears twice;
a watcher, lock file, marker (session-running, unsaved-copies.json) or child that stays; a copy that is not made, made twice, or offered although nothing was lost; an exit code that makes KDE say "crashed"; deadlocks (a lock held while the ending thread wants it); something that runs after its owner was torn down.`,
  },
  {
    key: 'windows-and-dialogs',
    prompt: `Your area: WINDOWS, DIALOGS, KEYS AND THE POINTER (window, session, leaving, desktop, fonts). Follow: a file dialog (kdialog tied to BAE's X11 window; the portal; none) while panels float, while one of BAE's own questions is open, from a floating panel, from a script; BAE's own questions, the report window, alerts about files given from outside, the log-out
question and "to the front": which window is in front, which has the keyboard, what is dropped while something is modal (clicks, keys, drops, CloseRequested, focus events), and is everything let go of again when it closes; menus in windows of their own against dialogs and the log-out; native Wayland against X11 in each of these; the interface's new font sizes against the widths
that window's menus and title bar measure; double-click time against window's own dragging of title bars; the KDE key notice against other first-start notices (how many boxes does a first start show, in which order?). Look for a state in which the program takes no input any more, a window that nobody can reach, a click that does two things, and events that are kept and carried out later.`,
  },
  {
    key: 'files',
    prompt: `Your area: PROJECTS AND FOOTAGE ON THE DISK (footage, media, session, leaving, desktop). Follow a project from Open to Save As to log-out: a .bae file, an old .bae/ folder, .baez, .aep, .aepx, .aet; on a local disk, on a share that sleeps, is away or comes back, on a read-only disk; given by Dolphin, the command line, a second start, the recent list, a script. Who resolves the
path and the footage, on which thread, with which time limit (elsewhere(far), remember_in, mounts), what is written where (autosave, emergency copy beside the project, recovery offer, footage-folders.json, unsaved-copies.json, thumbnails, conformed audio), what happens when a share hangs during an emergency copy with its 2 to 10 seconds, or when the copy lies
on a disk that is away at the next start. Does Save As of a project opened from Windows keep the recorded paths; does a copy that is offered find its footage; do the file filters of session show what footage and media can import now (HEIC, AVIF, DV, AVI, folders, upper-case endings); do Import, Replace Footage, Relink, drops from Dolphin and files from outside all ask the
same question for numbered pictures; does media open files (names that are no UTF-8, symbolic links, no extension) that footage found? Look for lost or overwritten work, footage that goes missing by saving, and waits on the window's thread.`,
  },
  {
    key: 'pictures-and-export',
    prompt: `Your area: PREVIEW, SOUND AND EXPORT (gpu, media, leaving, fonts, deblur, window). Follow: a preview with sound, and an export of each kind, from the click to the last byte, then the same while the card is lost and opened again, while the output device changes or the sound server restarts, while fonts are installed or removed, while the disk fills up, while a signal or log-out
comes (RENDER_STOPS_WITHIN, SAVES_WITHIN, the ffmpeg program as a child, its stdin and descriptor 3, SIGPIPE, exit code), while the window is minimised or covered, with several exports at once, from the command line without a window. Are frames that were drawn before a lost card or with an old font kept in a cache and shown or exported later (memory cache, disk cache keys, glyph atlas,
vector textures, LoadedInto)? Does the memory limit of gpu count what media and deblur hold; what do they do when it says no? Does everything that holds a wgpu device, queue, buffer or texture get the new one? Do the threads of media end when the program does? Look for wrong frames in an exported movie, an export that says "done" and is not, a hang, and a cache that grows.`,
  },
  {
    key: 'package-and-words',
    prompt: `Your area: THE PACKAGE, THE MANUAL AND THE WORDS AGAINST WHAT THE PROGRAM DOES NOW (all parts). (1) List every program, library, D-Bus name, font and file of the system that the merged Linux code starts, opens or asks for (Command::new, dlopen/libloading, dbus, fc-match, kdialog, zenity, notify-send, xdg-open, dbus-send, iconv, ls, sh, ffmpeg, libheif, libSM, libICE, PulseAudio,
libxkbcommon-x11, Vulkan loader ...) and compare with depends/optdepends of packaging/arch/*/PKGBUILD: missing, needless, wrong package name for Arch and CachyOS, and what the program does where one is absent. (2) The folder names, file names, environment variables, menu entries, preferences and texts that the parts introduced: do they agree with each other (plug-in folders "Plug-ins", footage's
"Folder...", BAE_DISPLAY and its preference, the report's text, log and crash folders)? (3) README.md, CLAUDE.md, docs/linux/STATUS.md, docs/BUILDING.md, docs/user/en/*.md (linux.md, trouble.md, formats.md, after-effects.md, everyday.md, plug-ins.md, settings pages first): every sentence that is no longer or not yet true for the merged program, with the corrected sentence. (4) Texts a user
sees that the parts added: are all in the Chinese tables (const ZH, i18n.rs), is the English right and plain, does the same thing have the same name everywhere? List corrections as findings (all of one file may be one finding, "repair" then holds the corrected sentences).`,
  },
  {
    key: 'other-systems',
    prompt: `Your area: WHAT THE CHANGE DOES TO macOS, WINDOWS AND THE NEXT RELEASE OF BETTEREFFECTS, AND WHAT MUST NOT BE IN IT (all parts). (1) Go through the whole change with the question: does this still compile and behave as before on macOS and Windows (cfg on both sides, functions with changed signatures and all their callers behind other cfgs, unused imports and dead code there, tests that
only ran on Linux, mac_*.rs and win_*.rs files that call what changed)? BetterEffects' newer releases are merged into this port, so shared code has to stay right. (2) Where do two parts change the same function in ways that a text merge joined without a conflict: go through every file that two or more parts changed (make the list with git) and read the joined result as a whole.
(3) New dependencies: Cargo.toml and Cargo.lock agree (features joined by the merge, versions double), licences named in the notices that go into the package (THIRD-PARTY files, xtask dist, cargo-about or whatever the project uses). (4) What must not be there: names of models or AI tools outside of commit messages, personal names, mail addresses, computer names, absolute paths of
this machine (/home/user, /root, /tmp/claude), anything of Adobe's, binaries, large files, leftovers (dbg!, todo!, commented code, tests that are ignored without a reason).`,
  },
  {
    key: 'threads-and-children',
    prompt: `Your area: THREADS, LOCKS, SIGNALS AND CHILD PROGRAMS (leaving, footage, media, session, desktop, window, gpu). Make a table of every thread, static lock, channel, signal mask or handler, pidfd, and child process that the parts added, with who waits for whom and for how long. Then look for: calls that can block on the window's thread (disk, share, D-Bus, X11 round trips, a lock that a worker
holds while it does one of these); two locks taken in different orders; signal masks and SIGPIPE/SIGCHLD settings that a child inherits (kdialog, ffmpeg, ls, sh, the watching shell, the plug-in runner, BAE started anew) or that hinder waiting for it; zombies; a child that outlives BAE or dies too early (PDEATHSIG belongs to the THREAD that started it: does that thread live as long as needed?); X11
connections used from two threads (Xlib of winit, x11rb's own connection, the watcher of the display) and an X error that ends the process; descriptors that leak or are inherited (O_CLOEXEC), also against the limit of open files that desktop raises (select() with numbers above 1024 in C libraries); a panic in a worker thread and what the crash hook does then; poisoned locks; time limits that add up
to more than KDE waits (10 s) at log-out.`,
  },
]

const results = await pipeline(
  AREAS,
  area => agent(`You review the first merge of a large change by reading. ${about}

${area.prompt}`, { label: `read: ${area.key}`, phase: 'Read', schema: FINDINGS }),
  (read, area) => {
    if (!read) return { area: area.key, read: null, doubt: null }
    if (!read.findings.length) return { area: area.key, read, doubt: null }
    return agent(`Somebody has read the first merge of a large change and reports faults where several parts meet. You try to refute each one before anybody repairs it. ${about}

The reader's area was: ${area.prompt}

The findings, numbered from 0:
<findings>
${JSON.stringify(read.findings.map((f, number) => ({ number, ...f })), null, 1)}
</findings>

For each: open both places and everything between them, and look for what makes the fault impossible (another guard, an order that cannot happen, a system that does not do that, a test that covers it). Only if you find nothing of that kind is it real. Where the running program can decide it quickly you may start ${p.bae} (debug build of this state) under Xvfb: with
\`window-slot\` from /home/user/tools/bin in front, BAE_HOME in /home/user/tmp/interplay/${area.key}/home, VK_LOADER_DRIVERS_SELECT='*lvp*', BAE_WARM_EFFECTS=0, MALLOC_ARENA_MAX=2 (${p.tree}/tools/linux/window.sh does all that with BAE=${p.bae} STATE=/home/user/tmp/interplay/${area.key}/win), one at a time, and end it by its process id. Judge weight as the owner would feel it. Correct the proposed repair where it is wrong or
larger than needed.`, { label: `doubt: ${area.key}`, phase: 'Doubt', schema: VERDICTS })
      .then(doubt => ({ area: area.key, read, doubt }), error => ({ area: area.key, read, doubt: null, error: String(error && error.message) }))
  },
)

return results.filter(Boolean)

export const meta = {
  name: 'first-version-trial',
  description: 'The first package for the owner, tried by six people in six ways, each finding looked at again by somebody else',
  phases: [
    { title: 'Try', detail: 'six ways of using the finished package' },
    { title: 'Look again', detail: 'each list of findings by a second pair of eyes' },
  ],
}

// args: { package: <path of the .pkg.tar.zst>, inside: <folder the package was unpacked to>, commit, skip?: [names] }
const p = args

const rules = `Read /home/user/port/BRIEF.md first, completely: it holds the rules of this work and of this machine (you change no source, so the parts about commits do not concern you). Then
/home/user/wt/aa/docs/linux/STATUS.md: what is known to work and known not to work; what stands there as missing is no finding.

What you try is the FINISHED PACKAGE, not a debug build: ${p.package} (commit ${p.commit}). It is unpacked, for reading and for starting without installing it, in ${p.inside} (the program is
${p.inside}/usr/lib/bae/bae). Do not build anything, and change nothing in /home/user/wt/aa or in the folders of others. Your scratch folder is /home/user/tmp/first/<your part>: make it, keep it below 500 MB, and
delete what is big when you are done.

The owner uses After Effects daily, comes from Windows, is no programmer and will install this package on a CachyOS KDE computer with a graphics card. You are the last one between a fault and them. Do things as they
would, look at the pictures of the screen yourself (every one you make), and write down what they would stumble over: what is broken, what is lost, what is unreadable, what does nothing, what is slow for no reason, what is
worded so that nobody understands it, what differs from After Effects without need.

Machine: 4 processors, 15 GB of memory and little disk for everybody, no graphics card (software drawing: slowness of the picture is no finding, a frozen window is one). A window goes through
\`window-slot\` or the Plasma bed's own place; end every program you started by its process id as soon as you have seen enough. Set BAE_HOME to a folder of your own outside of the bed. With a release build a panic ends the
program: a program that is suddenly gone is a finding, unless \`dmesg | tail\` says that memory ran out.

Report only what you saw, with the steps that show it again. Severity: blocker = the owner must not get this package (work is lost, it does not start, a daily thing is impossible); major = they will hit it in the first
days and it hurts; minor = everything else. In "tried" say what you did and what worked, briefly and honestly, and what you could not try. Leave nothing running.`

const FINDINGS = {
  type: 'object',
  properties: {
    verdict: { type: 'string', description: 'two or three sentences: can the owner get this package, and what is the worst thing' },
    tried: { type: 'string', description: 'what you did and what worked; what could not be tried here' },
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          what: { type: 'string', description: 'the fault as the owner would describe it' },
          steps: { type: 'string', description: 'exactly how to see it again: commands, files, clicks' },
          cause: { type: 'string', description: 'file:line in /home/user/wt/aa and why, if you found it; else what you ruled out' },
          proposal: { type: 'string' },
        },
        required: ['severity', 'what', 'steps', 'cause', 'proposal'],
      },
    },
  },
  required: ['verdict', 'tried', 'findings'],
}

const VERDICTS = {
  type: 'object',
  properties: {
    verdicts: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          finding: { type: 'string', description: 'the beginning of its "what"' },
          real: { type: 'string', enum: ['yes', 'no', 'cannot tell'] },
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          why: { type: 'string', description: 'what you saw yourself' },
          cause: { type: 'string', description: 'file:line and why, as sure as you are' },
          repair: { type: 'string', description: 'the smallest repair that is right, in words, and a test for it' },
        },
        required: ['finding', 'real', 'severity', 'why', 'cause', 'repair'],
      },
    },
  },
  required: ['verdicts'],
}

const PARTS = [
  {
    key: 'install',
    prompt: `Your part: INSTALLING AND REMOVING, in real Arch and CachyOS systems.
The roots are in /tmp/claude-0/s/824852907853/scratchpad/roots (arch-desktop, cachyos-v3): nobody may write into them; put an overlay on top as the scripts in /home/user/tmp/desktop/scripts do (read them first, use them).
Follow README.md of /home/user/wt/aa to the letter, as somebody who has never used a terminal: do the commands work as written in fish and in bash, is anything left out? Then: pacman -U; what it says; the files it owns
(\`pacman -Ql\`), their rights and owners; \`pacman -Qkk\`; needed and optional packages exist under these names in CachyOS and Arch; the menu entry (desktop-file-validate), icons in all sizes, file types (which of .aep .aepx .aet
.ffx .bae .baez .baeplugin .mogrt open with it, and that no other program's type is taken over); start as a normal user under X11 and under Wayland (Weston or KWin); no request to the network in the first 65 seconds nor while
idle (strace -f -e trace=network, and say to whom every connection goes); the 13 plug-ins in the market window; \`bae --help\`, \`bae report\`, \`bae gpu-info\`, \`bae render\` of a small project to a movie; installing the same
package again; putting a newer version number over it while the program runs, then going on working, saving, opening the help and quitting; removing it: nothing of it left but the user's own files. Look at the licences and notices in it, and that no path
or name of this machine is in the files (strings).`,
  },
  {
    key: 'desktop',
    prompt: `Your part: THE REAL DESKTOP, KDE Plasma 6. The test bed is /home/user/tools/plasma (README.md there says how; section 6 of /home/user/port/audit/plasma6.md has places to click and the traps). Install the package there as the README of
the bed says ("A finished package"). Then the round of section 6 of /home/user/port/audit/PLAN.md: start from the start menu (found by "after effects"? right icon in menu, task bar, Alt+Tab?); how long until there is a window and what is
seen until then; open an .aep by a double click in Dolphin; Open, Save As, Import, Relink: in front, in the right folder, ask once before replacing, right with odd names (umlauts, Chinese, 200 letters, a line break);
drag a movie, a picture, several files, a folder and an .ffx from Dolphin into the Project panel, the Timeline and the viewer; copy a picture in another program and paste it; copy text both ways; pull panels out, move them over the main
window, minimize and restore, put them back as tabs and at the edges, two at a time, a menu in a floating panel; window maximized, full screen, tiled left and right, minimized while rendering; scale 100, 125, 150 and 200 %, and changed
while it runs: sharp, right sizes, right mouse places; every menu opened once and read (are there words that make no sense on Linux: Mac, Finder, Windows, Explorer?); links (Help) open the browser; notifications; log-out, restart and shutdown with
unsaved work: asked, Cancel stops it, Save saves, Discard discards, after "Log Out Anyway" the copy is offered; log-out while a file dialog is open and while rendering; with nothing unsaved nobody asks.
Several helpers changed the same places, so look at these for sure: a question of the program is never under a floating panel; an open menu of a floating panel never lies over a file dialog, and a dialog never opens behind a panel; the save dialog asks about an existing file exactly once, whatever ending the name
gets afterwards; Ctrl+C, Ctrl+X, Ctrl+V with layers and with text while a floating panel is the active one, also when the clipboard holds a picture; quit while maximized and start again: maximized on the same screen, and ten seconds later there is no child process "sh" of the program and no file graphics-card-trying in its state
folder; a floating panel on another virtual desktop; the crash window ("Crash Repair Options") with floating panels from the last session.`,
  },
  {
    key: 'work',
    prompt: `Your part: A DAY OF WORK, as an After Effects user does it, with a window under X11 (Xvfb and openbox as tools/linux/window.sh does it; start the unpacked program itself with BAE_FFMPEG unset and its own folder as it is). Work with mouse and keys, not over MCP
(MCP only to look things up). Make from nothing: a title animation of 10 seconds (text with a preset and a range selector by character, position and scale keyframes, Easy Ease with F9, the Graph Editor, motion blur, a null as parent, an adjustment layer with
Glow and Gaussian Blur, Fractal Noise as a texture with a blending mode, a track matte), a shape-layer logo (Trim Paths, Repeater, rounded corners, gradient), a precomp with time remapping, a mask with feather and animated path, a Keylight key on a picture of
your own making, a 3D scene with camera, light and shadows, an expression (wiggle, loopOut, a slider control linked with the pick whip), markers, work area, Replace Footage, Save Frame As, Render Queue and Add to Render Queue with H.264, ProRes and PNG
sequence, an animation preset saved and applied again, undo a hundred steps back and forward again, a second composition from a template. Use the After Effects keys for it all (U, UU, E, M, T, S, R, P, A, J, K, B, N, Ctrl+D, Ctrl+Shift+D, Ctrl+Shift+C,
Ctrl+Alt+T, Alt+[, Alt+], Page Up/Down, Home, End, numpad 0, space, F2, Ctrl+K, Ctrl+Y, Ctrl+Shift+H, Ctrl+Alt+F ...). Save often in all three formats, close, open again, compare: is anything different? Export the project as .aep and open that. Look at what you made: is it what
After Effects would show?`,
  },
  {
    key: 'projects',
    prompt: `Your part: PROJECTS, MOVIES AND SOUND of others, with the finished program. (1) \`tools/linux/projects_check.py\` (read it: it can be told which program to use; if not, copy it to your scratch folder and point the copy at the package's program): all 143 pictures
as before? (2) The real .aep, .aepx, .aet and .ffx files in /tmp/claude-0/s/824852907853/scratchpad/work/samples and scratchpad/ref (third-party: read only, copy nothing into a repository): open 40 of them with a window or \`bae render\`, from small to huge, look at frames of each and say what looks wrong or is missing
(compare with a picture of the project's author where one is beside it). (3) Movies: the sample files in /home/user/tmp/media (H.264, HEVC 8 and 10 bit, ProRes, DNxHD, VP9, AV1, Animation with alpha, phone movies that are turned, variable frame rate, broken ones) imported, scrubbed, played, exported again; do the first and the last frame, the
length, the colours, the alpha and the sound fit (measure with ffprobe and ffmpeg, compare frames)? (4) Exports: every format and the common settings of the output module with the ffmpeg of Arch (9.1, in the Arch root) and with this machine's; 24, 25, 29.97, 60 fps; odd sizes; with alpha; with sound of
44.1 and 48 kHz, mono and 5.1; cancelled half way; onto a full disk; over a file that is open elsewhere; two at once from the command line. (5) Sound: preview with a PulseAudio and a PipeWire server (recipes in docs/linux/audit/media.md): starts at once, stays in step for a minute, output changed while it plays, server restarted, no server at
all.`,
  },
  {
    key: 'trouble',
    prompt: `Your part: EVERYTHING GOES WRONG, and no work may be lost. Outside of the bed under X11, and in the Arch root where the system matters. Start without: a Vulkan driver, a graphics card that is new enough, ffmpeg, kdialog and zenity and a portal, D-Bus, XWayland, fontconfig's fonts, a home folder that can be written, room on the disk, \`XDG_RUNTIME_DIR\`; with
LANG=C, de_DE.UTF-8, zh_CN.UTF-8, ja_JP.UTF-8, tr_TR.UTF-8; with a home folder whose name has spaces and umlauts; as root. Does a window or a message say what is wrong and what to do, in plain words, and is it true? And: an X server that takes the connection and never answers (a program of yours that listens at the socket and is silent), alone and beside a Wayland desktop that works; a graphics driver that crashes while it starts (\`pretend_card\`, or a Vulkan layer of your
own that ends the process): exactly one box, and what it says helps; a second start while the first one hangs (kill -STOP it) and while it shows a file dialog. While there is unsaved work: kill -TERM, -HUP, -INT, -ABRT, -SEGV, -KILL; the X server goes; the graphics driver is lost (VK_ERROR_DEVICE_LOST:
tools/linux/pretend_card, tools/linux/tests/pretend_card.c); memory runs out (a memory cgroup of its own); the disk fills up while saving; the project's folder becomes read-only or disappears; two programs with the same project; a project on a network folder that hangs; the clock jumps. After each: is the project on the disk whole, what does the next start offer, does it
open, is what it offers the newest state? Then damaged input: .aep, .aepx, .bae, .baez, .ffx, .mogrt, .baeplugin, movies, pictures, fonts and preferences that are cut off, empty, full of zeroes, or random bytes changed (a few hundred tries by script, with a time limit): it may refuse them with a sentence, it may not end, hang or eat all memory.`,
  },
  {
    key: 'manual',
    prompt: `Your part: THE MANUAL AND THE WORDS. Go through every page of docs/user/en in /home/user/wt/aa with the finished program open beside it (X11, tools/linux/window.sh shows how; the bed of /home/user/tools/plasma for linux.md): do each step a page describes, literally. Is every name of a menu, button, key and preference as the page says, does the thing happen, is anything
described that is not there, or missing that a user needs in the first week? README.md, docs/linux/STATUS.md and docs/linux/README or audit pages as far as they speak to the owner: is every claim true for this package? In the program: read every menu, every preferences page, every tooltip and message you come across: English mistakes, Chinese left over in the English program, words of other systems,
cut-off or overlapping texts at 100 % and 150 %, sentences nobody understands. Edit > Keyboard Shortcuts: press every tenth shortcut of the list and see whether it does what stands there; and the thirty most used ones of After Effects all.`,
  },
].filter(part => !(p.skip || []).includes(part.key))

const results = await pipeline(
  PARTS,
  part => agent(`You try the first version of an After Effects replacement for CachyOS Linux before its owner gets it.

${rules}

${part.prompt}`, { label: `try: ${part.key}`, phase: 'Try', schema: FINDINGS }),
  (tried, part) => {
    if (!tried) return { part: part.key, tried: null, again: null }
    const serious = tried.findings.filter(f => f.severity !== 'minor')
    if (!serious.length) return { part: part.key, tried, again: null }
    return agent(`Somebody tried the first version of an After Effects replacement for CachyOS Linux and reports faults. You look at each again with your own eyes before anybody repairs it: they can be wrong about the fault, its weight or its cause.

${rules}

The findings (part "${part.key}"):
<findings>
${JSON.stringify(serious, null, 1)}
</findings>

For each: do the steps yourself. Does it happen, does it happen every time, does it also happen in a way the owner would really meet? Try to show that it is NOT a fault of this program (this machine's software drawing, the test bed, a wrong expectation about After Effects, already written down in STATUS.md).
If it is real, find the cause in /home/user/wt/aa by reading, and say what the smallest right repair is. Repair nothing.`,
      { label: `again: ${part.key}`, phase: 'Look again', schema: VERDICTS })
      .then(again => ({ part: part.key, tried, again }), error => ({ part: part.key, tried, again: null, error: String(error && error.message) }))
  },
)

return results.filter(Boolean)

export const meta = {
  name: 'aex-plugins-in-wine',
  description: 'After Effects plug-ins (.aex) in the CachyOS version, loaded by a small Windows program inside Wine: foundation, three parts at the same time, put together, checked',
  phases: [
    { title: 'Foundation', detail: 'one engineer: the Windows runner in Wine, shared frames, folders, a first real plug-in in a project' },
    { title: 'Parts', detail: 'three engineers: installing plug-ins; their windows and controls; the same results as on Windows' },
    { title: 'Together', detail: 'the three parts on one branch' },
    { title: 'Check', detail: 'one reads the change, one uses it' },
    { title: 'Repair', detail: 'what the checks found' },
    { title: 'Last look', detail: 'only if something serious was repaired' },
  ],
}

const rules = `Read /home/user/port/BRIEF.md first, completely: it holds the rules of this work. The task sheet is /home/user/port/packages/aex.md: read it completely, too; it says what the owner agreed to (nothing beyond that), its limits, what is decided, and the parts.`
const at = name => `The checkout is /home/user/w/${name}, branch work/${name}. Start every shell command with \`cd /home/user/w/${name} && export PATH=/home/user/tools/bin:$PATH\`. Scratch files, Wine prefixes, downloads: /home/user/tmp/${name}.`
const handover = name => `Before you end: everything committed on work/${name}, the tree clean, the tests of the crates you touched run (say which failed before you, too), \`cargo fmt\` and clippy clean for them (Linux, and \`cargo clippy --target x86_64-pc-windows-gnu\`
for the crates of the Windows runner), no program of yours still running (wineservers of your prefixes too), your large downloads deleted.`
const limits = `Limits that hold for everybody here: free plug-ins only, run only inside Wine in a prefix below /home/user/tmp, never copied into the checkout; never weaken or get around a plug-in's licence check, trial or activation; no accounts, forms or personal data; no Adobe SDK files, no Microsoft SDK.`

const FINDINGS = {
  type: 'object',
  properties: {
    verdict: { type: 'string', description: 'two or three sentences: is this fit to be merged, and what is the worst thing' },
    tried: { type: 'string', description: 'what you ran or watched yourself, with results' },
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          entry: { type: 'string', description: 'the part of the task sheet it belongs to' },
          place: { type: 'string', description: 'file:line' },
          what: { type: 'string', description: 'the fault, in plain sentences' },
          how_shown: { type: 'string', description: 'how to see it: input or state, and what goes wrong; "read only" if not tried' },
          proposal: { type: 'string' },
        },
        required: ['severity', 'place', 'what', 'how_shown', 'proposal'],
      },
    },
  },
  required: ['verdict', 'tried', 'findings'],
}

const REPAIRS = {
  type: 'object',
  properties: {
    per_finding: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          finding: { type: 'string', description: 'short' },
          result: { type: 'string', enum: ['repaired', 'not a fault', 'left'] },
          how: { type: 'string' },
        },
        required: ['finding', 'result', 'how'],
      },
    },
    tests: { type: 'string', description: 'which tests ran at the end, with results' },
    works: { type: 'string', description: 'what was seen working, with numbers: plug-ins read, rendered, crashed, times' },
    does_not: { type: 'string', description: 'what does not work, or only in part, and why' },
    untested: { type: 'string', description: 'what could not be tried here and needs a real CachyOS desktop, card or device' },
    for_the_owner: { type: 'string', description: 'what the owner has to know, in plain words' },
    merge_notes: { type: 'string', description: 'files outside the plug-in crates that were changed, new dependencies, likely conflicts, what the package needs' },
  },
  required: ['per_finding', 'tests', 'works', 'does_not', 'untested', 'for_the_owner', 'merge_notes'],
}

phase('Foundation')
let foundation = await agent(
  `You are the engineer who makes After Effects plug-ins (.aex) run in the Linux version of an After Effects replacement, through Wine. You do part A of the task sheet, the foundation; three others build on it afterwards.

${rules} ${at('aex')}
${limits}

Work in this order, and commit each step as soon as it stands: (1) build the runner for x86_64-pc-windows-gnu and see what of its Windows code MinGW or Wine does not take; repair exactly that; \`describe\` and \`try\` on real plug-ins inside Wine, looking at the pictures;
(2) the shared memory between a native Linux process and the runner in Wine, with a test; (3) the host side: finding Wine, the prefix, starting, ending, watching, paths; (4) the folder search and registering effects in the app on Linux; a project with a plug-in's effect rendered by \`bae render\`,
then seen in the window (Effect Controls, viewer); (5) the tests, \`tools/linux/build_runner.sh\` and \`tools/linux/aex_check.py\`, run over the 154 real plug-ins; (6) the same with a current Wine (a build from Kron4ek's releases on GitHub), because that is what CachyOS has.
Leave to the three others what their parts name, but build the foundation so that they need not tear it up. Write into docs/linux/plugins-design.md (one or two pages, English) how it works: who starts what, messages, memory, paths, folders, environment variables, how to look for a fault.

${handover('aex')} Your last message goes to the coordinator and to the three who go on: what stands and how you saw it work (numbers of the table), what does not and why, how to build and run it, what surprised you about Wine. At most 1,000 words, facts only.`,
  { label: 'aex: foundation', phase: 'Foundation' },
)
if (!foundation) foundation = await agent(
  `You take over from an engineer who was interrupted. ${rules} ${at('aex')}
${limits}
The part is A of the task sheet, the foundation of plug-in support: the runner as a Windows program in Wine, shared memory, the host side, folder search, tests, \`tools/linux/build_runner.sh\`, \`tools/linux/aex_check.py\`, docs/linux/plugins-design.md. Look at what is there first
(\`git log cachyos..work/aex\`, \`git status\`, /home/user/tmp/aex), then finish it.
${handover('aex')} Your last message: what stands and how you saw it work, what does not and why, how to build and run it, what surprised you about Wine. At most 1,000 words, facts only.`,
  { label: 'aex: foundation, continued', phase: 'Foundation' },
)

const PARTS = [
  { name: 'aex-install', part: 'B1', about: 'getting plug-ins in: the command, the preferences page, dropping files, installers in a separate Wine folder that believe After Effects is installed, the prefix, the notice without Wine, the owner\'s guide' },
  { name: 'aex-windows', part: 'B2', about: 'what plug-ins open and draw: unseen windows, a plug-in that waits, option windows in front with keyboard, custom controls and handles, general plug-ins that stay, OpenGL, and last the question of GPU rendering' },
  { name: 'aex-real', part: 'B3', about: 'whether it does the same as on Windows: BAE\'s own runner tests in Wine, the examiner against After Effects\' answers, the real plug-ins picture by picture, what goes wrong in life, speed' },
]
phase('Parts')
const parts = await parallel(PARTS.map(p => () => agent(
  `You are one of three engineers who build on the foundation of plug-in support (After Effects .aex plug-ins through Wine) for the Linux version of an After Effects replacement. Yours is part ${p.part} of the task sheet: ${p.about}.

${rules} ${at(p.name)} Make the checkout first: \`/home/user/tools/worktree.sh ${p.name} work/aex\`, then copy /home/user/w/aex/target/x86_64-pc-windows-gnu into its target folder (cp -a), and \`mkdir -p /home/user/tmp/${p.name}/home\`.
${limits}

What the foundation's engineer reports (docs/linux/plugins-design.md on the branch says how it works):
<report>
${foundation}
</report>

The two others work at the same time on: ${PARTS.filter(o => o.name !== p.name).map(o => `${o.name} (${o.about})`).join('; ')}. Leave their parts alone; if you need something of theirs, make the smallest thing that serves and say so. If you find a fault in the foundation that hinders you, repair it on your branch in a commit of its own and name it in your report.
Do the whole part. See everything work yourself, look at the pictures, think about what a person does with it who comes from Windows and is no programmer. What cannot be done well stays out, with a reason.

${handover(p.name)} Your last message goes to the coordinator and to the one who puts the parts together: what is done and how you saw it work, with numbers; what is not and why; faults found in the foundation and their commits; files changed that the others may have changed too; what the owner has to know. At most 900 words, facts only.`,
  { label: `${p.name}`, phase: 'Parts' },
)))

phase('Together')
const reports = PARTS.map((p, i) => `<part name="${p.name}" branch="work/${p.name}">\n${parts[i] || 'The engineer was interrupted. Look at the branch and the checkout /home/user/w/' + p.name + ' (uncommitted changes too), judge what is there, and finish what is worth it.'}\n</part>`).join('\n')
const together = await agent(
  `You put three parts of plug-in support (After Effects .aex plug-ins through Wine, Linux version of an After Effects replacement) together on one branch.

${rules} ${at('aex')}
${limits}

The foundation is on work/aex. The three parts, as their engineers report them:
${reports}

First bring work/aex up to date with the branch cachyos (\`git merge cachyos\`; it has moved on since, other packages may have been merged there). Then merge the three branches one after the other (\`git merge --no-ff\`), and read what each changed. Where two repaired the same thing, keep the better one, not both. Then see the whole work together:
a fresh home folder, no prefix yet: install a plug-in with an installer, drop another one into the folder, use both in a project in the window, open a plug-in's own window, crash one, save, close, open again, export. Run all plug-in tests, those of the crates that changed, and \`tools/linux/aex_check.py\` over the real plug-ins, with Wine 9 and with a current Wine.
Bring docs/linux/plugins-design.md and docs/linux/plugins.md in line with what is true now, and the row about plug-ins in docs/linux/STATUS.md.

${handover('aex')} Remove the three other checkouts when their work is merged (\`/home/user/tools/worktree.sh --remove NAME\`; the branches stay). Your last message: what works and how you saw it, with the numbers of the table for both Wines; what does not and why; what is untested; what the owner has to know; what the package has to contain. At most 900 words, facts only.`,
  { label: 'aex: together', phase: 'Together' },
)

const range = `\`git -C /home/user/w/aex diff $(git -C /home/user/w/aex merge-base cachyos work/aex)..work/aex\``
const about = `Plug-in support (After Effects .aex plug-ins through Wine) has been finished for the Linux version of an After Effects replacement. ${rules} ${at('aex')}
${limits}
The change is ${range}. The report of those who made it follows; it is a claim, not a proof:
<report>
${together}
</report>`

phase('Check')
const checks = await parallel([
  () => agent(
    `You check a change by reading it. ${about}

Read docs/linux/plugins-design.md, then every line of the change with the code around it. Look for: wrong results and lost data (parameters, a plug-in's own data, projects saved and opened again); panics on anything that comes from outside (the release build ends on a panic): a plug-in, the runner, Wine, a file; the interface thread waiting
for Wine, a disk or a lock; processes, wineservers, descriptors, shared memory left behind; races between several runners, two programs, a search and a render; unsafe code whose rules are not kept, on both sides of the shared memory; paths translated wrongly; commands or registry values built from file names without quoting; an installer or plug-in file that could
write outside the folder it belongs to (names in a zip); what macOS and Windows would now do differently or no longer compile; tests that would pass without the feature; claims in the documents that the code does not keep; texts without a Chinese translation; changes that make the next merge of a BetterEffects release needlessly hard; anything from Adobe, third-party
binaries, personal data, names of models or tools in what is committed; anything that would weaken a plug-in's licence check. Try what you doubt with small tests of your own (do not commit them, leave the tree as you found it).
Report only what you are sure of or can show; say how sure you are. No style remarks. Do not change the branch.`,
    { label: 'aex: read', phase: 'Check', schema: FINDINGS },
  ),
  () => agent(
    `You check a change by using it, as its owner would: somebody who uses After Effects daily, comes from Windows, is no programmer and now sits at a CachyOS KDE desktop. ${about}

Begin as they would: a fresh home folder, docs/linux/plugins.md in front of you, and nothing else. Without Wine first (take it out of PATH), then with it. Install plug-ins in every way the guide names; use them in a project with a window under X11 (tools/linux/window.sh): find them in the menu and by typing, change parameters, keyframes, undo, copy, save, open again, preview, export; open
plug-ins' own windows, type into them, leave one open and close the program. Look at the pictures yourself and compare a good sample with what the plug-ins' sources compute. Then try to break it: a plug-in that crashes, one that hangs, a broken file named .aex, odd folder and file names, a killed runner, wineserver and program, a prefix that is deleted while the program runs, a full disk or full /dev/shm,
two programs at once, things done twice, quickly, or in the wrong order. Then run the plug-in tests and tools/linux/aex_check.py. Leave the tree as you found it and stop every program you started, by process id. Do not change the branch.
Report what you saw go wrong, with the steps; what you could not try here goes into "tried".`,
    { label: 'aex: use', phase: 'Check', schema: FINDINGS },
  ),
])

const found = checks.filter(Boolean).flatMap(c => c.findings)
const serious = found.filter(f => f.severity !== 'minor').length
log(`plug-ins: ${found.length} findings, ${serious} of them serious`)

phase('Repair')
const repairs = await agent(
  `You finish plug-in support. ${about}

Two others checked it independently. Their results:
<checks>
${JSON.stringify(checks.filter(Boolean), null, 1)}
</checks>

Take each finding: check it yourself first (they can be wrong), then repair the cause, with a test where one is possible, and commit. Also finish what was left partly done, if it can be done well. If there are no findings, still do the closing checks. A finding you do not repair needs a reason the owner would accept.
Then run all plug-in tests and tools/linux/aex_check.py once more, and make docs/linux/plugins.md, plugins-design.md and STATUS.md say what is true.
${handover('aex')}`,
  { label: 'aex: repair', phase: 'Repair', schema: REPAIRS },
)

let last = null
if (serious > 0 && repairs) {
  phase('Last look')
  last = await agent(
    `A last look at plug-in support before it is merged. ${about}

These findings were serious, and this is what was done about them:
<findings>
${JSON.stringify(found.filter(f => f.severity !== 'minor'), null, 1)}
</findings>
<repairs>
${JSON.stringify(repairs, null, 1)}
</repairs>

Check each repair by itself: is the fault gone, and did the repair bring a new one? Run the tests that show it. If something is still wrong and the repair is small and clear, make it yourself, with a test, and commit on work/aex; otherwise report it. Leave the tree clean and stop what you started.`,
    { label: 'aex: last look', phase: 'Last look', schema: FINDINGS },
  )
}

return { package: 'aex', foundation, parts: PARTS.map((p, i) => ({ name: p.name, report: parts[i] })), together, checks, repairs, last }

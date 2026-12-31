export const meta = {
  name: 'port-package',
  description: 'One package of the CachyOS port: build it, two independent checks, repairs, a last look',
  phases: [
    { title: 'Build', detail: 'one engineer on an own branch' },
    { title: 'Check', detail: 'one reads the change, one tries it' },
    { title: 'Repair', detail: 'what the checks found' },
    { title: 'Last look', detail: 'only if something serious was repaired' },
  ],
}

const p = args
const wt = `/home/user/w/${p.name}`
const where = `The checkout is ${wt}, branch work/${p.name} (made from the branch cachyos). Start every shell command with \`cd ${wt} && export PATH=/home/user/tools/bin:$PATH\`.`
const rules = `Read /home/user/port/BRIEF.md first, completely: it holds the rules of this work. The task sheet of the package is /home/user/port/packages/${p.name}.md.`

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
          entry: { type: 'string', description: 'the entry of the reports it belongs to, if any' },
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
    entries: { type: 'string', description: 'state of every entry of the package now: done, partly, not done and why' },
    untested: { type: 'string', description: 'what could not be tried here and needs a real CachyOS desktop, card or device' },
    for_the_owner: { type: 'string', description: 'what the owner has to know, in plain words' },
    merge_notes: { type: 'string', description: 'files outside the package that were changed, new dependencies, likely conflicts' },
  },
  required: ['per_finding', 'tests', 'entries', 'untested', 'for_the_owner', 'merge_notes'],
}

phase('Build')
const report = await agent(
  `You are the engineer for the package "${p.name}" of the CachyOS port of an After Effects replacement.

${rules} ${where}
${p.note ? '\n' + p.note + '\n' : ''}
Do the whole package. Work entry by entry in a sensible order: read the entry and the code it names, reproduce the fault where that is possible,
write the test, repair, see it work, commit. Do not stop at the first version that compiles: think through the edge cases the entry lists and those
it forgot. If an entry turns out to be wrong or already solved, show why. If something cannot be done well here, leave the program in
a good state without it and say so.

Other engineers work on other packages at the same time in their own checkouts (${p.others || 'none right now'}). Leave their files alone.

Before you end: everything committed on work/${p.name}, the tree clean, the tests of the crates you touched run (say which failed before you, too), \`cargo fmt\` and clippy clean for
them, no program of yours still running. Your last message goes to the coordinator only: per entry done / partly / not done and why, what you saw work and how, what is
untested, what you changed outside your package, new dependencies, what the owner has to know. At most 900 words, facts only.`,
  { label: `${p.name}: build`, phase: 'Build' },
)

// (With p.base: a package begun on a trial merge of others that were not on cachyos yet. Only its own commits are to be checked.)
const range = p.base
  ? `made of the commits that \`git -C ${wt} log --first-parent --no-merges ${p.base}..work/${p.name}\` lists (what came in with merges is other people's work and is checked by itself)`
  : `\`git -C ${wt} diff $(git -C ${wt} merge-base cachyos work/${p.name})..work/${p.name}\``
const about = `An engineer has finished the package "${p.name}". ${rules} ${where}
The change is ${range}. The engineer's report follows; it is a claim, not a proof:
<report>
${report}
</report>`

phase('Check')
const checks = await parallel([
  () => agent(
    `You check a change by reading it. ${about}

Read the entries of the package in docs/linux/audit, then every line of the change with the code around it. Look for: wrong results and lost data; panics on anything that comes
from outside (the release build ends on a panic); the interface thread waiting for a disk, a program, D-Bus or a lock; races and things never let go of; unsafe code whose rules are not
kept; what macOS and Windows would now do differently or no longer compile; entries only half done while the report says done; edge cases listed in the entry and not
handled; tests that would pass without the repair; texts without a Chinese translation; changes that make the next merge of a BetterEffects release needlessly hard; anything from
Adobe, personal data, names of models or tools in what is committed. Try what you doubt with small tests of your own (do not commit them, leave the tree as you found it).
Report only what you are sure of or can show; say how sure you are. No style remarks. Do not change the branch.`,
    { label: `${p.name}: read`, phase: 'Check', schema: FINDINGS },
  ),
  () => agent(
    `You check a change by using it, as its owner would: somebody who uses After Effects daily, comes from Windows and now sits at a CachyOS KDE desktop. ${about}

Build the program in that checkout (debug) and work it: with a window under X11 (tools/linux/window.sh) and, where it matters, under KWin or Weston (recipes in docs/linux/audit/ui.md section 0,
windowing.md appendix A, tests.md section 6), from the command line and over MCP. Go through every entry of the package: do what a user would do, look at the pictures yourself, compare with what the entry says
macOS and Windows do. Then try to break it: missing files, odd names, no driver, no sound, no network, another language, a full disk, things done twice, quickly, or in the wrong order. Then
run the tests of the crates that changed. Leave the tree as you found it and stop every program you started, by process id. Do not change the branch.
Report what you saw go wrong, with the steps; what you could not try here goes into "tried".`,
    { label: `${p.name}: try`, phase: 'Check', schema: FINDINGS },
  ),
])

const found = checks.filter(Boolean).flatMap(c => c.findings)
const serious = found.filter(f => f.severity !== 'minor').length
log(`${p.name}: ${found.length} findings, ${serious} of them serious`)

phase('Repair')
const repairs = await agent(
  `You finish the package "${p.name}". ${about}

Two others checked it independently. Their results:
<checks>
${JSON.stringify(checks.filter(Boolean), null, 1)}
</checks>

Take each finding: check it yourself first (they can be wrong), then repair the cause, with a test where one is possible, and commit. Also finish what the engineer left partly done, if it can be done well.
If there are no findings, still do the closing checks. A finding you do not repair needs a reason the owner would accept.
Before you end: tree clean, everything committed on work/${p.name}, tests of the changed crates run, fmt and clippy clean for them, no program of yours running.`,
  { label: `${p.name}: repair`, phase: 'Repair', schema: REPAIRS },
)

let last = null
if (serious > 0 && repairs) {
  phase('Last look')
  last = await agent(
    `A last look at the package "${p.name}" before it is merged. ${about}

These findings were serious, and this is what was done about them:
<findings>
${JSON.stringify(found.filter(f => f.severity !== 'minor'), null, 1)}
</findings>
<repairs>
${JSON.stringify(repairs, null, 1)}
</repairs>

Check each repair by itself: is the fault gone, and did the repair bring a new one? Run the tests that show it. If something is still wrong and the repair is small and clear, make it yourself, with a
test, and commit on work/${p.name}; otherwise report it. Leave the tree clean and stop what you started.`,
    { label: `${p.name}: last look`, phase: 'Last look', schema: FINDINGS },
  )
}

return { package: p.name, report, checks, repairs, last }

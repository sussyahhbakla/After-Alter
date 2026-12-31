export const meta = {
  name: 'english-manual',
  description: 'Write the English manual pages for the CachyOS version, check them against the program, repair them',
  phases: [
    { title: 'Write', detail: 'four writers, one group of pages each' },
    { title: 'Check', detail: 'facts against the program; reading as an After Effects user' },
    { title: 'Repair', detail: 'one editor puts everything right' },
  ],
}

const RULES = `Read /home/user/port/BRIEF.md (rules for everybody on this machine) and /home/user/port/packages/manual.md (this job) completely first. The checkout is /home/user/w/manual (branch work/manual); others write other pages in it at the same time, so touch only your own files and commit only them by name (if git says its index is locked, wait a moment and try again). Step 1 only: no building. The computer is busy: read the code rather than starting the program, and start it only for what the code cannot answer.`

const WRITTEN = {
  type: 'object',
  properties: {
    pages: { type: 'array', items: { type: 'object', properties: { file: { type: 'string' }, about: { type: 'string' } }, required: ['file', 'about'] } },
    left_out: { type: 'array', items: { type: 'string' }, description: 'claims of the Chinese pages that could not be confirmed or do not hold on Linux, and what is missing because of that' },
    program_faults: { type: 'array', items: { type: 'string' }, description: 'faults of the program or of its English texts noticed on the way, with place' },
  },
  required: ['pages', 'left_out', 'program_faults'],
}
const FINDINGS = {
  type: 'object',
  properties: {
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          file: { type: 'string' }, line: { type: 'number' }, weight: { type: 'string', enum: ['wrong', 'unclear', 'style'] },
          what: { type: 'string' }, evidence: { type: 'string', description: 'for wrong: the place in the code or what the program showed' }, better: { type: 'string', description: 'the text it should be' },
        },
        required: ['file', 'weight', 'what', 'better'],
      },
    },
    missing: { type: 'array', items: { type: 'string' }, description: 'what a user would look for and not find' },
  },
  required: ['findings', 'missing'],
}

phase('Write')
const GROUPS = ['start', 'after-effects', 'reference', 'media']
const written = (await parallel(GROUPS.map(g => () =>
  agent(`${RULES}\n\nYou are the writer "${g}" of the table in manual.md: write those pages, commit them, and answer with the list.`, { label: `write: ${g}`, phase: 'Write', schema: WRITTEN })))).filter(Boolean)
log(`${written.flatMap(w => w.pages).length} pages written`)

phase('Check')
const [facts, reader] = await parallel([
  () => agent(`${RULES}\n\nYou check facts; you change nothing. All pages in /home/user/w/manual/docs/user/en are to be compared with the program: names of menus, panels, buttons and preferences as the English interface shows them, every shortcut against crates/bae-catalog/src/keys.rs (for Windows and Linux, not the Mac), folders, commands and options, limits and numbers, links and their anchors between the pages. Write small scripts for what can be compared by machine (all shortcuts, all links, all menu paths). Report only what is wrong, with evidence.`, { label: 'check: facts', phase: 'Check', schema: FINDINGS }),
  () => agent(`${RULES}\n\nYou read as the owner does; you change nothing. The owner is no programmer, has used After Effects on Windows, reads English, and has just installed the program on CachyOS. Read every page in /home/user/w/manual/docs/user/en from top to bottom. Report sentences that are wrong or stiff English, translated instead of written, unclear, too long, full of insider words, or contradicting another page; pages in a bad order; things a user would look for and not find. For each, the better text.`, { label: 'check: reader', phase: 'Check', schema: FINDINGS }),
])

phase('Repair')
const done = await agent(`${RULES}\n\nYou are the editor. All writers are finished; you may change every page in docs/user/en. Work in what the two checkers found (look at each: a checker can be wrong too, then leave the text and say why), make the pages sound like one author, see that every link works, and that index.md names every page. Then commit.\n\nFacts: ${JSON.stringify(facts)}\n\nReader: ${JSON.stringify(reader)}\n\nWhat the writers left out: ${JSON.stringify(written.map(w => w.left_out))}`, {
  label: 'editor', phase: 'Repair',
  schema: { type: 'object', properties: { summary: { type: 'string' }, not_followed: { type: 'array', items: { type: 'string' } }, words: { type: 'number' }, commit: { type: 'string' } }, required: ['summary', 'not_followed', 'commit'] },
})
return { pages: written.flatMap(w => w.pages), program_faults: written.flatMap(w => w.program_faults), left_out: written.flatMap(w => w.left_out), findings: (facts?.findings || []).length + (reader?.findings || []).length, missing: [...(facts?.missing || []), ...(reader?.missing || [])], done }
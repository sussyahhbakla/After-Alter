export const meta = {
  name: 'plasma-6-test-bed',
  description: 'Set up a real Arch Linux with KDE Plasma 6 in the container and try BAE on it',
  phases: [
    { title: 'Build', detail: 'unpack the image, start a Plasma session, scripts to work it' },
    { title: 'Try', detail: 'BAE on Plasma 6, natively and through XWayland' },
  ],
}

const BED = {
  type: 'object',
  properties: {
    works: { type: 'boolean', description: 'true only when plasma.sh start, run, shot, key, click, drag, windows and stop were all seen working' },
    how: { type: 'string', description: 'how the session is put together, versions of KWin, Plasma, Qt, Frameworks, what had to be worked around' },
    commands: { type: 'string', description: 'the exact commands to start it, run BAE in it natively and through XWayland, take a picture, stop it' },
    limits: { type: 'string', description: 'what is missing or different from a real CachyOS KDE installation' },
    memory_mb: { type: 'number' },
    disk_mb: { type: 'number' },
  },
  required: ['works', 'how', 'commands', 'limits'],
}
const REPORT = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'what works and what does not on Plasma 6, in at most 25 plain sentences' },
    contradicted: { type: 'array', items: { type: 'string' }, description: 'statements of the other reports that are wrong on Plasma 6, with the entry number' },
    faults: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          id: { type: 'string' }, title: { type: 'string' }, weight: { type: 'string', enum: ['blocker', 'major', 'minor', 'cosmetic'] },
          known_as: { type: 'string', description: 'entry number in another report, or "new"' }, seen: { type: 'string' }, repair: { type: 'string' },
        },
        required: ['id', 'title', 'weight', 'known_as', 'seen', 'repair'],
      },
    },
    not_tried: { type: 'string' },
  },
  required: ['summary', 'contradicted', 'faults', 'not_tried'],
}

phase('Build')
const bed = await agent(
  `Read /home/user/port/BRIEF.md and then /home/user/port/packages/plasma.md completely. Do sections 1 and 2 of plasma.md: get the KDE layers, build the root under /home/user/plasma, write /home/user/tools/plasma/plasma.sh and prove every one of its commands with the program /home/user/tmp/bae-release (look at the pictures yourself). Another engineer continues from your scripts and does section 3, so write a short README.md beside the script with what they must know. Do not do section 3. Several other engineers work on this machine at the same time: keep the load low, use the places of /home/user/tools/bin/window-slot for sessions with BAE in them.`,
  { label: 'test bed', phase: 'Build', schema: BED },
)
if (!bed || !bed.works) {
  log('The test bed does not work completely: ' + (bed ? bed.limits : 'no answer'))
  if (!bed) return { bed }
}

phase('Try')
const report = await agent(
  `Read /home/user/port/BRIEF.md and then /home/user/port/packages/plasma.md completely. A colleague has done its sections 1 and 2: ${JSON.stringify(bed)}\nRead /home/user/tools/plasma/README.md too. Do section 3: try the program on Plasma 6 point by point, natively and through XWayland, and write /home/user/port/audit/plasma6.md with its pictures. Say of each statement how you know it; never claim more than you saw. If something in the scripts is in your way, repair the script. Stop every session you started, at the end check that nothing of yours is still running.`,
  { label: 'BAE on Plasma 6', phase: 'Try', schema: REPORT },
)
return { bed, report }
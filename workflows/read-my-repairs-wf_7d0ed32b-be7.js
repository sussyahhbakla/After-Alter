export const meta = {
  name: 'read-my-repairs',
  description: 'Two independent readers go through the repairs that were made after the review of the merged program',
  phases: [{ title: 'Read', detail: 'one reader for start, windows and the graphics card, one for projects, lists, package and words' }],
}

const FINDINGS = {
  type: 'object',
  properties: {
    followed: { type: 'string', description: 'What you read and followed, and what you did not get to' },
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          commit: { type: 'string' },
          place: { type: 'string', description: 'file:line in the checkout' },
          what: { type: 'string', description: 'What goes wrong, for whom' },
          way: { type: 'string', description: 'The exact way there: inputs, order of events, the lines that lead to it' },
          repair: { type: 'string' },
          sure: { type: 'string', enum: ['certain', 'likely', 'possible'] },
        },
        required: ['severity', 'commit', 'place', 'what', 'way', 'repair', 'sure'],
      },
    },
  },
  required: ['followed', 'findings'],
}

const COMMON = `You read repairs in a Rust program: BetterEffects ("BAE"), an After Effects replacement, ported to Linux (CachyOS, KDE Plasma, windows through XWayland). The checkout is /home/user/w/repairs2, branch work/repairs2, commit 771151b; it began at 7de9ca6 (the trial merge of nine parts of the port). \`git -C /home/user/w/repairs2 log --stat 7de9ca6..771151b\` lists the commits. Their author has not compiled the newest ones yet and nobody has read them. The findings they answer are printed by \`python3 /home/user/tmp/interplay_show.py "read: pictures-and-export" "read: start-and-end" "read: windows-and-dialogs" "read: files" "read: package-and-words"\` (and "doubt: ..." where one is finished).

Only read. Change nothing in the checkout, build nothing and start no program (the machine is full: processors, memory and disk are needed by others). Use git show, git diff, grep, sed; keep \`cd\` out of it (use git -C and absolute paths).

Look for what is really wrong, not for taste: does each commit do what its message says, in every order of events; can it lock up, end the program, lose work or tell a lie; does it break macOS or Windows, which share the code (the Linux parts are behind cfg); does it miss a second place with the same fault; would it not compile (types, borrows, visibility, unused things that clippy with -D warnings refuses); does its test test the thing, and is it steady on a slow machine. Follow the callers and the callees into the code around, not only the changed lines. Try to refute each finding of yours before you report it, and report it with the exact way there. An empty list is a good answer when nothing is wrong.`

phase('Read')
const read = await parallel([
  () => agent(`${COMMON}

Your part: the commits 0eb1e9a (start), bb78812 (windows), dfb50af (the lost graphics card and the Render Queue), 11db0b2 (fonts during an export). In 7de9ca6 look at the code they build on: apps/bae/src/startup.rs, apps/bae/src/graphics_card.rs, apps/bae/src/shell/{mod,only_one_linux,no_start_linux,ends_linux,leaving,file_dialog}.rs, crates/bae-platform/src/single_instance.rs, crates/bae-gpu/src/{context,viewport,level}.rs, crates/bae-ui-motion/src/{render_queue,layer_panel}.rs, crates/bae-ui-motion/src/viewer, crates/bae-ui-motion/src/timeline/waveform.rs, crates/bae-render/src/export.rs.`, { label: 'start, windows, card', phase: 'Read', schema: FINDINGS }),
  () => agent(`${COMMON}

Your part: the commits 12c203a (F1 opens the manual that comes with the program: xtask/src/manual.rs, crates/bae-platform/src/links.rs, the menus), 6dfb59c (the program says which package it is of), a70c933 (words and lists), a1886c0 (other systems), 7b3de3a ("Don't Save" counts only as long as the project goes), 00032c4 (start page and recent projects without waiting for disks), 771151b (documents). For the documents: is every sentence true for the merged program (docs/linux/STATUS.md, docs/linux/first-look.md, README.md, CLAUDE.md), going by the code, by docs/linux/audit and by the manual in docs/user/en; would a person who is no programmer understand the first-look list and find each command under the name it gives. For 7b3de3a follow every way in which a project is replaced, closed or kept (apps/bae/src/{document,files,view_state,emergency,session}.rs, apps/bae/src/shell/{mod,leaving,ends_linux}.rs): is there one in which work is lost without a copy, or a copy is offered of what the user gave up.`, { label: 'projects, lists, words', phase: 'Read', schema: FINDINGS }),
])
return read

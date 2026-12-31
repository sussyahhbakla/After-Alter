# Package `expressions`: what After Effects projects write in their expressions works here, too

Entries: `man-9` to `man-18` in `docs/linux/audit/manual-faults.md` (found while the manual was written; "tried" was seen in a run, "read" has to be tried first).

What the owner must get: an expression from an After Effects project, a preset or a tutorial does here what it does in After Effects, with every word of After Effects 26; a mistake in an expression is explained in
the words the user wrote; the Graph Editor shows what an expression makes of a value; the pick whip links everything After Effects links.

In this order:

1. **Which words are missing.** Compare every object, attribute and method of After Effects' public expression reference with a run of this engine (a small script over a project that has every kind of layer), not only the ones the
   notes name. The reference is on this machine: `/tmp/claude-0/s/824852907853/scratchpad/ref/expression-ref` (docsforadobe, only to read; beside it `exprnames.py` and `expr/`, a first attempt of somebody else). The project's own notes:
   `docs/spec/ae/expressions-compat.md` (measured in After Effects 26.2.1; Chinese), `docs/spec/ae/transform-keyframes-expressions.md`, `docs/spec/ae/text.md`. Keep the list as a test that names what is still missing.
2. **Build them** (`man-9` to `man-15` and what step 1 finds): text style words of 25 and 26, `nextKey`, `previousKey`, `layerByComment`, dropdown text and items, `replaceText`, `transform(...)` as a call, selectors and animators by the name the Timeline
   shows, marker parameters (also read them from `.aep` files if they are thrown away there), dimensions and names in error messages.
3. **`man-16`**: Show Post-Expression Graph in the row of the expression, and the curve in the Graph Editor (value and speed graph; the curve of the keyframes stays to be edited, as in After Effects). It must not make scrolling slow: an expression costs time.
4. **`man-17`**, then **`man-18`**.
5. The last section of `docs/user/en/expression-reference.md` says what is missing. Make it true again, and add the new words to its lists (plain words, the page's style).

Know before you start:
- There are two ways an expression runs: `fast.rs` compiles most of them, QuickJS (`prelude.js`) does the rest, and both have to give the same (`tests/shared_eval.rs`, `expr_compat.rs`). A new word may go through QuickJS only; `fast.rs` then has to hand it over, not to fail.
- There is no After Effects here. What the reference leaves open: do the likely thing, write it into the known differences of `expressions-compat.md`, and say so in the report. Never change a value that the notes call measured.
- Expressions come from strangers' projects: no way to files, network or endless loops (`limit.rs`), no panic.
- What is saved into an `.aep` stays as the user wrote it.

Files you own: `crates/bae-anim/src/expr/**`, `crates/bae-anim/tests/**`, `crates/bae-ui-motion/src/{expr.rs,graph.rs}` and what belongs to them, `crates/bae-ui/src/settings/expression_preview.rs`, `crates/bae-motion/src/text_animators.rs`.
If the reading of markers has to change: the few lines in `crates/bae-interop-ae`. Others work on fonts, footage, media, windows and plug-ins at the same time.

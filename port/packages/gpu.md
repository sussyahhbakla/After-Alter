# Package `gpu`: graphics memory and lost cards

Entries: `gpu-1` (blocker), `gpu-5`, `gpu-6` (= `media-3`), `gpu-14`, `gpu-19` in `docs/linux/audit/gpu.md` (and `media.md`).

What the owner must get: BAE never claims "out of memory" and never ends itself on an ordinary NVIDIA, AMD or Intel card (with or
without Resizable BAR), knows how much memory the card has and how much is in use, keeps within it, and shows real numbers
where macOS and Windows show them.

Order: gpu-1 first, it can end the program. Then 5 and 6 together, then 14 and 19.

Decisions:
- The wgpu crates in `vendor/` are already patched copies: go on patching them there. Mark each change with a comment, as the
  patches already there do, and list it where the existing ones are listed (find that place; if there is none, `vendor/README` or the
  head of the changed file).
- Read memory size and use through Vulkan (`VK_EXT_memory_budget`, heaps) first; per-driver files in `/sys` only where Vulkan
  does not say it. Software drivers (lavapipe) and integrated cards share the computer's memory: treat them so.
- There is no card here. Use the pretending layer `pretend/card.c` from `docs/linux/audit/tests.md` (section 11) and the one in gpu.md, if any, to
  show the driver other heaps: a small host-visible device heap of 256 MB (no Resizable BAR), a full Resizable BAR, an integrated card, a card with 2 GB.
  Put the tool you need for that into `tools/linux/` with a short text on how to use it, so that later changes can be checked the same way.

Files you own: `vendor/wgpu-hal`, `vendor/wgpu-core`, `vendor/gpu-allocator` (if there), `crates/bae-gpu/src` where it is about memory, devices and
losing them, `crates/bae-render` where it is about memory budgets. The package `frames` (another engineer, later) owns
surfaces, frame pacing, pipeline caches and warm-up in the same crates: leave those alone.

## Decisions of the coordinator for the repair (31 December, 21:26 UTC)

- **The blocker of the reading check** (pictures of the lost device end a program built as it is delivered, `renderer.rs:208`): it is real, and it is **repaired already in the joined program**, the branch `rehearsal`
  (checkout `/home/user/w/repairs`, to be read only), commit `9da9d4c1`: `create_instance` keeps one instance in every build on Linux, foreign pictures are left out in `ui/renderer.rs`, `viewport.rs`, `layer_panel.rs`, and the Render
  Queue goes on with the new device. Tried at 21:24 with the check's own steps (pretended card, `BAE_GPU_VALIDATION=0`, a project with its comp in the viewer and playing): three losses one after the other, BAE goes on.
  **Do not write a second repair.** Take that commit's part of your files over as it is: `git show 9da9d4c1 -- crates/bae-gpu/src/context.rs crates/bae-gpu/src/viewport.rs apps/bae/src/ui/renderer.rs apps/bae/src/shell/mod.rs crates/bae-ui-motion/src/layer_panel.rs crates/bae-ui-motion/src/viewer/layout.rs | git apply --3way`
  (say in your commit where it is from; the merge then has no conflict). If you see something it still leaves out, repair that on top.
- What is missing is the check that would have shown it: let `tools/linux/pretend_card/lose.sh` **open a project whose comp is in the viewer** (a small one of this repository, or one it makes with `bae`), and run it both as it is and with `BAE_GPU_VALIDATION=0`. It should stay
  below a minute and a half. (`check.py` of the joined program calls `lose.sh` already, as the step "lost card".) No release build for this: there is no room on the disk. The coordinator tries a loss in the real release build of the joined program.
- **The notice about other programs' memory:** as proposed: only when others have more than an eighth of the card, and the once-per-run mark is set only then.
- **The card chosen in Preferences:** as proposed: after a loss the other card is for this run only, the preference stays. Only a start that failed clears it.
- **Which card comes back:** as proposed: while BAE insists on the lost card, compare name and PCI address, and take any other card for "not there yet" until the tries are used up.
- What the second check brings on top: blockers and majors are repaired, minors where the repair is small; the rest goes to the report with a sentence why.

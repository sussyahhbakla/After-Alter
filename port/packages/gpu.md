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

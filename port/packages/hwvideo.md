# Package `hwvideo`: movies decoded and written by the graphics card

Entries: `media-2`, `media-8` in `docs/linux/audit/media.md`.

What the owner must get: 4K H.264, HEVC, VP9 and AV1 play smoothly on NVIDIA, AMD and Intel cards; exports can use the card (NVENC, VAAPI) as a choice, with x264/x265 as the default; a card or a driver that cannot do it is noticed
quietly and the processor does the work, with the same pictures.

Decisions:
- Step one of `media-2` (decode on the card, copy back at once) for NVIDIA (CUDA/NVDEC) and AMD/Intel (VAAPI), on the render node of the card BAE draws with. Step two (no copy) only if step one is finished, solid and there is a way to test it; otherwise leave it.
- Opening a device or a first frame that hangs or crashes a driver is the danger: try the hardware once in a process of its own (the program started with a hidden option, a few seconds at most), remember the answer per card and driver version in the cache folder, and only
  then use it inside the program. `BAE_HW_DECODE=0|1|cuda|vaapi` and the preference overrule it.
- Encoders are offered only after one small picture was really encoded with them, off the interface thread. If a hardware export fails, start again with the processor and say so.
- Nothing of this can be tried on a real card here. Write the code so that every step logs what it chose and why at `info`, and give a command (`bae gpu-info` or its neighbour) that prints what was found, for the owner to run.

Files you own: `crates/bae-media/src/component*`, `reader.rs`, `admission.rs`, `queue.rs`, `linux_ffmpeg.rs`, the export dialog's part about encoders. The package `media` was merged before you.

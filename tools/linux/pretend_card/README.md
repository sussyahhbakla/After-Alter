# Trying BAE with a graphics card that is not there

`card.c` is a `libvulkan.so.1` that hands everything on to the real one, but shows Mesa's drawing with the
processor (lavapipe) as a graphics card of a maker, with memory of its own, a window of 256 MB without Resizable BAR,
other programs that have some of it, and no memory left when it is full. So whatever has to do with graphics
memory can be tried on any computer.

```sh
tools/linux/pretend_card/with.sh nvidia target/debug/bae gpu-info
PRETEND_VRAM_MB=2048 tools/linux/pretend_card/with.sh amd target/debug/bae render p.bae -c Comp -o p.png
PRETEND_BAR_OTHERS_MB=240 tools/linux/pretend_card/with.sh nvidia cargo test -p bae-gpu
PRETEND_VRAM_MB=2048 tools/linux/pretend_card/with.sh nvidia tools/linux/window.sh start p.bae
```

| Card | What it is like |
| --- | --- |
| `nvidia`, `amd`, `intel` | 8 GB, of which the processor sees a window of 256 MB (no Resizable BAR) |
| `nvidia-rebar`, `amd-rebar`, `intel-rebar` | 8 GB, all of it seen |
| `integrated`, `apu` | graphics in a processor of Intel's, of AMD's: the computer's memory |
| `plain` | a card, but with the memory lavapipe has itself: for what only depends on there being a card (`PRETEND_CARD=plain`) |
| `software` | what lavapipe says itself |
| `twins` | two cards of the same name |

The variables that change them (`PRETEND_VRAM_MB`, `PRETEND_VRAM_OTHERS_MB`, `PRETEND_BAR_MB`, `PRETEND_NO_BUDGET`,
`PRETEND_FULL`, `PRETEND_LOSE`, `PRETEND_PROGRAMS`, `PRETEND_LOG` ...) are explained at the top of `card.c`. Worth trying after a change to
`vendor/wgpu-hal/src/vulkan/memory.rs`, `crates/bae-gpu/src/memory*.rs` or `crates/bae-media/src/memory*.rs`:

- `PRETEND_BAR_OTHERS_MB=240` or `256` with `nvidia` and `amd`: it starts and draws.
- `PRETEND_BAR_MB=246` and a picture of 8K with 16 bits per channel: `PRETEND_LOG=1` shows its block in heap 1, and the frame is
  the same as with `nvidia-rebar`.
- `PRETEND_VRAM_MB=2048 PRETEND_VRAM_OTHERS_MB=1500`: a comp of eight 4K pictures is drawn, and BAE says who has the
  card's memory. With `BAE_GPU_LEND=1` so are larger ones, slower; without it the error says why not.
- `PRETEND_VRAM_OTHERS_MB=@/tmp/others`, then other numbers written into that file while BAE runs: Preferences ▸ Memory & CPU
  follows them.
- `PRETEND_LOSE=/tmp/lose`, then `touch /tmp/lose` while it draws: the window comes back, also with `PRETEND_LOST_FOR=3`,
  where the driver makes no new device for three seconds.
- The same with a word in the file: `acquire`, `submit`, `present` or `swapchain` is then the call that says first that the
  card is gone, as each driver has its own way. (`echo submit > /tmp/new; mv /tmp/new /tmp/lose`, for an empty file is taken
  at once.) With `PRETEND_LOST_FOR=3` there is time to write `swapchain` into a second one: the new device is lost as well.
  `tools/linux/pretend_card/lose.sh` does all of that by itself with short runs on X11 and on Wayland, and says `ok` or
  `FAILED` of each.
- The same with `twins` and `PRETEND_LOST_FOR=60`: the lost card stays away, and after eight seconds BAE goes on with the
  other one and says so.

`crates/bae-gpu/tests/pretended_cards.rs` does the first ones by itself, where there is a C compiler, and loses a card at each
of those calls with a window that needs no screen (`PRETEND_NO_SCREEN`).

// sway 1.9 numbers a frame for the X server one lower than the rest of sway does. A program then learns that its frame
// was shown only when the next one is shown. KWin waits for that answer, so its picture and its input stand still as
// soon as it has one frame under way. This hands on the right number. Loaded into sway alone, by LD_PRELOAD.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>

typedef struct { unsigned int sequence; } cookie;

cookie xcb_present_pixmap(void *c, uint32_t window, uint32_t pixmap, uint32_t serial, uint32_t valid, uint32_t update,
                          int16_t x, int16_t y, uint32_t crtc, uint32_t wait_fence, uint32_t idle_fence, uint32_t options,
                          uint64_t target, uint64_t divisor, uint64_t remainder, uint32_t count, const void *notifies) {
    static __typeof__(xcb_present_pixmap) *real;
    if (!real) real = (__typeof__(real))dlsym(RTLD_NEXT, "xcb_present_pixmap");
    return real(c, window, pixmap, serial + 1, valid, update, x, y, crtc, wait_fence, idle_fence, options, target, divisor,
                remainder, count, notifies);
}

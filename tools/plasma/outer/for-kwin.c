// Two corrections to sway 1.9 for the KWin inside it, loaded into sway alone by LD_PRELOAD.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>

#define REAL(function) \
    static __typeof__(function) *real; \
    if (!real) real = (__typeof__(real))dlsym(RTLD_NEXT, #function)

// sway numbers a frame for the X server one lower than the rest of sway does. KWin then learns that its frame was shown
// only when the next one is shown, and waits for ever as soon as it has one frame under way: the picture stands still.
typedef struct { unsigned int sequence; } cookie;

cookie xcb_present_pixmap(void *c, uint32_t window, uint32_t pixmap, uint32_t serial, uint32_t valid, uint32_t update,
                          int16_t x, int16_t y, uint32_t crtc, uint32_t wait_fence, uint32_t idle_fence, uint32_t options,
                          uint64_t target, uint64_t divisor, uint64_t remainder, uint32_t count, const void *notifies) {
    REAL(xcb_present_pixmap);
    return real(c, window, pixmap, serial + 1, valid, update, x, y, crtc, wait_fence, idle_fence, options, target, divisor,
                remainder, count, notifies);
}

// KWin draws into several surfaces and changes them as it likes. When the pointer comes onto another one, sway tells the
// place along with that and sends no movement, as the place is known. KWin does not listen to it there, so a click lands
// where the pointer was before. With the place a hair off here, sway's next call sends the right one as a movement.
void wlr_seat_pointer_notify_enter(void *seat, void *surface, double x, double y) {
    REAL(wlr_seat_pointer_notify_enter);
    real(seat, surface, x + 1.0 / 256, y);
}

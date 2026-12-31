/* For tests: a libvulkan.so.1 that hands everything on to the real loader, but says of the driver that draws on
 * the processor (Mesa's lavapipe) that it is a graphics card. So the code for real cards runs on a machine
 * without one: Vello's compute shaders for shapes and text, for example.
 *   cc -shared -fPIC -o DIR/libvulkan.so.1 pretend_card.c -ldl
 *   LD_LIBRARY_PATH=DIR BAE_GPU_ADAPTER= program        (REAL_VULKAN=<path> if the loader is elsewhere) */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef void (*Fn)(void);
typedef Fn (*Gipa)(void *, const char *);
typedef void (*Props)(void *, void *);
static Props next1, next2;
static Gipa real(void) {
  static Gipa g;
  if (!g) {
    const char *places[] = {getenv("REAL_VULKAN"), "/usr/lib/x86_64-linux-gnu/libvulkan.so.1", "/usr/lib/libvulkan.so.1", "/usr/lib64/libvulkan.so.1"};
    void *h = NULL;
    for (unsigned i = 0; !h && i < sizeof places / sizeof *places; i++)
      if (places[i]) h = dlopen(places[i], RTLD_NOW | RTLD_LOCAL);
    if (h) g = (Gipa)dlsym(h, "vkGetInstanceProcAddr");
    if (!g) abort();
  }
  return g;
}
/* VkPhysicalDeviceProperties: apiVersion, driverVersion, vendorID, deviceID, deviceType */
static void card(uint32_t *p) { if (p[4] == 4 /* CPU */) p[4] = 2 /* discrete */; }
static void one(void *d, void *p) { next1(d, p); card(p); }
static void two(void *d, void *p) { next2(d, p); card((uint32_t *)((char *)p + 16)); }
Fn vkGetInstanceProcAddr(void *instance, const char *name) {
  Fn f = real()(instance, name);
  if (!f) return f;
  if (!strcmp(name, "vkGetPhysicalDeviceProperties")) { next1 = (Props)f; return (Fn)one; }
  if (!strcmp(name, "vkGetPhysicalDeviceProperties2") || !strcmp(name, "vkGetPhysicalDeviceProperties2KHR")) {
    next2 = (Props)f; return (Fn)two;
  }
  return f;
}

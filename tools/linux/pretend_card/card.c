/* A libvulkan.so.1 for trying the program on a computer without a graphics card. It hands
 * everything on to the real loader, but shows the driver that draws with the processor (Mesa's
 * lavapipe) as a card with memory of its own, laid out as the makers' drivers lay it out.
 * README.md beside it says how to use it; with.sh builds it and runs a program with it.
 *
 *   PRETEND_CARD            nvidia, amd, intel: a card without Resizable BAR (the processor sees
 *                           only a window of its memory); nvidia-rebar, amd-rebar, intel-rebar: one
 *                           with it; integrated (Intel's processors), apu (AMD's): graphics that use
 *                           the computer's memory; plain: a card with the memory the driver has
 *                           itself; software: all as the driver says it
 *   PRETEND_VRAM_MB         the card's memory (8192), PRETEND_BAR_MB: the window (256)
 *   PRETEND_VRAM_OTHERS_MB, PRETEND_BAR_OTHERS_MB, PRETEND_HOST_OTHERS_MB
 *                           what other programs have of the card, of the window and of what the
 *                           card may use of the computer's memory (0). @file: the number that is in
 *                           the file at the moment
 *   PRETEND_NO_BUDGET=1     a driver that does not say how much is in use
 *   PRETEND_FULL=device|host|no  what a full card does: refuse with "out of device memory" (as
 *                           NVIDIA's driver), with "out of host memory", or move others' memory away
 *                           (as Linux does for AMD and Intel). Default: as the maker's driver
 *   PRETEND_LOSE=file       once the file is there every device is lost; the file goes away, and
 *                           devices made after that work, PRETEND_LOST_FOR seconds later (0): until
 *                           then the driver is busy with the card and makes none (of twins, the
 *                           other one works)
 *                           In the file: which call says first that it is gone (each driver has its own
 *                           way), acquire, submit (while a picture of a window is drawn), present or
 *                           swapchain (a new one). Empty: whichever is next
 *   PRETEND_NO_SCREEN=1     what is drawn for a window goes nowhere, and the window is not looked at:
 *                           for tests without one
 *   PRETEND_LOG=1           each block of memory asked for, on the error output, and each device made
 *                           and destroyed: a lost one that stays keeps its memory
 *   PRETEND_PROGRAMS        with NVIDIA's cards: which programs have how much of it, as process:MiB,
 *                           "812:900 4711:3000". It is libnvidia-ml.so.1 as well, which says that
 *
 * A window has one swapchain at a time, as Vulkan demands: lavapipe would give it more.
 *
 * Build: cc -O1 -shared -fPIC -o libvulkan.so.1 card.c -ldl -lpthread */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <vulkan/vulkan.h>

#define MB (1ull << 20)
#define MANY 65536

/* ---- the cards ---- */

enum { CARD, WINDOW, COMPUTER };
#define LOCAL VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT
#define SEEN (VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)
#define CACHED VK_MEMORY_PROPERTY_HOST_CACHED_BIT
#define FREE_MAP 0 /* no flags */

struct card {
  const char *name, *shown;
  uint32_t vendor;
  VkPhysicalDeviceType is;
  int heaps, heap[3]; /* what each heap is; none: the memory is as the driver has it */
  int types;
  struct { VkMemoryPropertyFlags flags; int heap; } type[8];
  uint32_t buffers, images; /* the types they may be in */
  int window_within;        /* the window's heap is a part of the card's memory, not counted twice */
  int refuses;              /* a full heap is full */
};
#define DISCRETE VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU
#define INTEGRATED VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU

/* As the drivers report them: NVIDIA's own (vulkan.gpuinfo.org), Mesa's radv_physical_device.c and
 * anv_physical_device.c. (Types 1, 4 and 6 of AMD's are for 32-bit addresses, never for these.) */
static const struct card cards[] = {
    {"nvidia", "Pretended NVIDIA", 0x10de, DISCRETE, 3, {CARD, COMPUTER, WINDOW}, 5,
     {{FREE_MAP, 1}, {LOCAL, 0}, {SEEN, 1}, {SEEN | CACHED, 1}, {LOCAL | SEEN, 2}}, 0x1f, 0x03, 0, 1},
    {"nvidia-rebar", "Pretended NVIDIA", 0x10de, DISCRETE, 2, {CARD, COMPUTER}, 5,
     {{FREE_MAP, 1}, {LOCAL, 0}, {SEEN, 1}, {SEEN | CACHED, 1}, {LOCAL | SEEN, 0}}, 0x1f, 0x03, 0, 1},
    {"amd", "Pretended AMD", 0x1002, DISCRETE, 3, {CARD, COMPUTER, WINDOW}, 7,
     {{LOCAL, 0}, {LOCAL, 0}, {SEEN, 1}, {LOCAL | SEEN, 2}, {LOCAL | SEEN, 2}, {SEEN | CACHED, 1}, {SEEN | CACHED, 1}},
     0x2d, 0x2d, 1, 0},
    {"amd-rebar", "Pretended AMD", 0x1002, DISCRETE, 2, {COMPUTER, CARD}, 7,
     {{LOCAL, 1}, {LOCAL, 1}, {SEEN, 0}, {LOCAL | SEEN, 1}, {LOCAL | SEEN, 1}, {SEEN | CACHED, 0}, {SEEN | CACHED, 0}},
     0x2d, 0x2d, 0, 0},
    {"intel", "Pretended Intel Arc", 0x8086, DISCRETE, 3, {CARD, COMPUTER, WINDOW}, 3,
     {{LOCAL, 0}, {SEEN | CACHED, 1}, {LOCAL | SEEN, 2}}, 0x07, 0x07, 1, 0},
    {"intel-rebar", "Pretended Intel Arc", 0x8086, DISCRETE, 2, {CARD, COMPUTER}, 3,
     {{LOCAL, 0}, {SEEN | CACHED, 1}, {LOCAL | SEEN, 0}}, 0x07, 0x07, 0, 0},
    {"integrated", "Pretended Intel graphics", 0x8086, INTEGRATED, 1, {CARD}, 2,
     {{LOCAL, 0}, {LOCAL | SEEN | CACHED, 0}}, 0x03, 0x03, 0, 0},
    {"apu", "Pretended Radeon graphics", 0x1002, INTEGRATED, 2, {COMPUTER, CARD}, 7,
     {{LOCAL, 1}, {LOCAL, 1}, {SEEN, 0}, {LOCAL | SEEN, 1}, {LOCAL | SEEN, 1}, {SEEN | CACHED, 0}, {SEEN | CACHED, 0}},
     0x2d, 0x2d, 0, 0},
    {"plain", NULL, 0, DISCRETE, 0},
};

/* NULL: as the driver says. */
static const struct card *chosen_card(void) {
  static const struct card *chosen;
  static int asked;
  if (!asked) {
    const char *name = getenv("PRETEND_CARD");
    if (!name || !*name) name = "nvidia";
    for (size_t i = 0; i < sizeof cards / sizeof *cards; i++)
      if (!strcmp(cards[i].name, name)) chosen = &cards[i];
    if (!chosen && strcmp(name, "software")) {
      fprintf(stderr, "pretend: there is no card \"%s\"\n", name);
      exit(2);
    }
    asked = 1;
  }
  return chosen;
}

/* The card whose memory is pretended, too. */
static const struct card *card(void) {
  const struct card *c = chosen_card();
  return c && c->heaps ? c : NULL;
}

/* The number a variable has, or the file it names. */
static uint64_t number(const char *name, uint64_t otherwise) {
  const char *value = getenv(name);
  if (!value || !*value) return otherwise;
  if (*value != '@') return strtoull(value, NULL, 10);
  char text[32] = {0};
  FILE *file = fopen(value + 1, "r");
  if (!file) return otherwise;
  size_t read = fread(text, 1, sizeof text - 1, file);
  fclose(file);
  return read ? strtoull(text, NULL, 10) : otherwise;
}
static int is_set(const char *name) { const char *v = getenv(name); return v && *v && strcmp(v, "0"); }

/* Of the computer's memory, in bytes. */
static uint64_t computer(const char *key) {
  char line[128];
  uint64_t kib = 0;
  FILE *file = fopen("/proc/meminfo", "r");
  while (file && fgets(line, sizeof line, file))
    if (!strncmp(line, key, strlen(key))) kib = strtoull(line + strlen(key), NULL, 10);
  if (file) fclose(file);
  return kib << 10;
}

static uint64_t size_of(int heap) {
  const struct card *c = card();
  uint64_t all = number("PRETEND_VRAM_MB", 8192) * MB, window = number("PRETEND_BAR_MB", 256) * MB;
  int shared = c->is == INTEGRATED;
  uint64_t computers = computer("MemTotal:") / 4 * 3;
  switch (c->heap[heap]) {
    case WINDOW: return window;
    case COMPUTER: return shared ? computers / 3 : computers;
    default:
      if (shared) return c->heaps == 1 ? computers : computers / 3 * 2;
      return c->window_within ? all - window : all;
  }
}

static uint64_t others(int heap) {
  static const char *const names[] = {"PRETEND_VRAM_OTHERS_MB", "PRETEND_BAR_OTHERS_MB", "PRETEND_HOST_OTHERS_MB"};
  return number(names[card()->heap[heap]], 0) * MB;
}

/* ---- what is behind it ---- */

static PFN_vkGetInstanceProcAddr real(void) {
  static PFN_vkGetInstanceProcAddr get;
  if (!get) {
    const char *at = getenv("REAL_VULKAN");
    const char *tried[] = {at, "/usr/lib/x86_64-linux-gnu/libvulkan.so.1", "/usr/lib/libvulkan.so.1", "/usr/lib64/libvulkan.so.1"};
    for (size_t i = 0; i < 4 && !get; i++) {
      void *library = tried[i] ? dlopen(tried[i], RTLD_NOW | RTLD_LOCAL) : NULL;
      if (library) get = (PFN_vkGetInstanceProcAddr)dlsym(library, "vkGetInstanceProcAddr");
    }
    if (!get) {
      fprintf(stderr, "pretend: no Vulkan loader; say where it is with REAL_VULKAN\n");
      exit(2);
    }
  }
  return get;
}

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static struct { VkDeviceMemory memory; uint64_t size; int heap; } held[MANY];
static uint64_t used[3];

static PFN_vkEnumeratePhysicalDevices next_devices;
static PFN_vkEnumerateDeviceExtensionProperties next_extensions;
static PFN_vkGetPhysicalDeviceProperties next_properties;
static PFN_vkGetPhysicalDeviceProperties2 next_properties2;
static PFN_vkGetPhysicalDeviceMemoryProperties next_memory;
static PFN_vkGetPhysicalDeviceMemoryProperties2 next_memory2;
static PFN_vkCreateDevice next_create;
static PFN_vkDestroyDevice next_destroy;
static PFN_vkGetDeviceProcAddr next_proc;
static PFN_vkGetDeviceQueue next_queue;
static PFN_vkGetDeviceQueue2 next_queue2;
static PFN_vkAllocateMemory next_allocate;
static PFN_vkFreeMemory next_free;
static PFN_vkGetBufferMemoryRequirements next_buffer;
static PFN_vkGetBufferMemoryRequirements2 next_buffer2;
static PFN_vkGetImageMemoryRequirements next_image;
static PFN_vkGetImageMemoryRequirements2 next_image2;
static PFN_vkDeviceWaitIdle next_device_idle;
static PFN_vkQueueWaitIdle next_queue_idle;
static PFN_vkQueueSubmit next_submit;
static PFN_vkQueueSubmit2 next_submit2;
static PFN_vkWaitForFences next_wait_fences;
static PFN_vkGetFenceStatus next_fence_status;
static PFN_vkWaitSemaphores next_wait_semaphores;
static PFN_vkGetSemaphoreCounterValue next_counter;
static PFN_vkAcquireNextImageKHR next_acquire;
static PFN_vkAcquireNextImage2KHR next_acquire2;
static PFN_vkQueuePresentKHR next_present;
static PFN_vkCreateInstance next_instance;
static PFN_vkVoidFunction next_xcb, next_xlib, next_wayland;
static PFN_vkDestroySurfaceKHR next_no_surface;
static PFN_vkCreateSwapchainKHR next_swapchain;
static PFN_vkDestroySwapchainKHR next_no_swapchain;
static PFN_vkGetQueryPoolResults next_results;

/* ---- the card itself ---- */

static VkPhysicalDevice known[8];
static int number_of(VkPhysicalDevice device) {
  for (int i = 0; i < 8; i++)
    if (known[i] == device) return i;
  return 0;
}
static VkResult VKAPI_CALL devices(VkInstance instance, uint32_t *count, VkPhysicalDevice *out) {
  VkResult result = next_devices(instance, count, out);
  for (uint32_t i = 0; out && i < *count && i < 8; i++) known[i] = out[i];
  return result;
}

static void show(VkPhysicalDeviceProperties *p) {
  const struct card *c = chosen_card();
  if (!c || p->deviceType != VK_PHYSICAL_DEVICE_TYPE_CPU) return;
  p->deviceType = c->is;
  if (!c->shown) return;
  p->vendorID = c->vendor;
  snprintf(p->deviceName, sizeof p->deviceName, "%s (llvmpipe)", c->shown);
}
static void VKAPI_CALL properties(VkPhysicalDevice device, VkPhysicalDeviceProperties *p) {
  next_properties(device, p);
  show(p);
}
static void VKAPI_CALL properties2(VkPhysicalDevice device, VkPhysicalDeviceProperties2 *p) {
  next_properties2(device, p);
  show(&p->properties);
  for (VkBaseOutStructure *s = p->pNext; s; s = s->pNext)
    if (card() && s->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PCI_BUS_INFO_PROPERTIES_EXT) {
      VkPhysicalDevicePCIBusInfoPropertiesEXT *bus = (void *)s;
      bus->pciDomain = bus->pciDevice = bus->pciFunction = 0;
      bus->pciBus = number_of(device) ? 0x40 + number_of(device) : 1;
    }
}

/* Two extensions are the pretended card's own: where it is, and how full it is. */
static VkResult VKAPI_CALL extensions(VkPhysicalDevice device, const char *layer, uint32_t *count, VkExtensionProperties *out) {
  if (layer || !card()) return next_extensions(device, layer, count, out);
  uint32_t all = 0;
  VkResult result = next_extensions(device, NULL, &all, NULL);
  if (result != VK_SUCCESS) return result;
  VkExtensionProperties *list = calloc(all + 2, sizeof *list);
  if (!list) return VK_ERROR_OUT_OF_HOST_MEMORY;
  result = next_extensions(device, NULL, &all, list);
  uint32_t kept = 0;
  for (uint32_t i = 0; i < all; i++)
    if (strcmp(list[i].extensionName, VK_EXT_MEMORY_BUDGET_EXTENSION_NAME) && strcmp(list[i].extensionName, VK_EXT_PCI_BUS_INFO_EXTENSION_NAME))
      list[kept++] = list[i];
  strcpy(list[kept].extensionName, VK_EXT_PCI_BUS_INFO_EXTENSION_NAME);
  list[kept++].specVersion = VK_EXT_PCI_BUS_INFO_SPEC_VERSION;
  if (!is_set("PRETEND_NO_BUDGET")) {
    strcpy(list[kept].extensionName, VK_EXT_MEMORY_BUDGET_EXTENSION_NAME);
    list[kept++].specVersion = VK_EXT_MEMORY_BUDGET_SPEC_VERSION;
  }
  if (result == VK_SUCCESS && out) {
    if (*count < kept) {
      kept = *count;
      result = VK_INCOMPLETE;
    }
    memcpy(out, list, kept * sizeof *list);
  }
  *count = kept;
  free(list);
  return result;
}

static void VKAPI_CALL memory(VkPhysicalDevice device, VkPhysicalDeviceMemoryProperties *m) {
  const struct card *c = card();
  if (!c) {
    next_memory(device, m);
    return;
  }
  memset(m, 0, sizeof *m);
  m->memoryHeapCount = c->heaps;
  m->memoryTypeCount = c->types;
  for (int h = 0; h < c->heaps; h++) {
    m->memoryHeaps[h].size = size_of(h);
    m->memoryHeaps[h].flags = c->heap[h] == COMPUTER ? 0 : VK_MEMORY_HEAP_DEVICE_LOCAL_BIT;
  }
  for (int t = 0; t < c->types; t++) {
    m->memoryTypes[t].propertyFlags = c->type[t].flags;
    m->memoryTypes[t].heapIndex = c->type[t].heap;
  }
}
static void VKAPI_CALL memory2(VkPhysicalDevice device, VkPhysicalDeviceMemoryProperties2 *m) {
  const struct card *c = card();
  if (!c) {
    next_memory2(device, m);
    return;
  }
  memory(device, &m->memoryProperties);
  for (VkBaseOutStructure *s = m->pNext; s; s = s->pNext)
    if (s->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT) {
      VkPhysicalDeviceMemoryBudgetPropertiesEXT *b = (void *)s;
      memset(b->heapBudget, 0, sizeof b->heapBudget);
      memset(b->heapUsage, 0, sizeof b->heapUsage);
      uint64_t left = computer("MemAvailable:") / 10 * 9;
      pthread_mutex_lock(&lock);
      for (int h = 0; h < c->heaps; h++) {
        /* What this program has, and what is free. (0 for a heap that others have all of, as
         * Mesa's driver for AMD says, though Vulkan forbids it.) */
        uint64_t all = used[h] + others(h), size = size_of(h);
        uint64_t unused = size > all ? size - all : 0;
        if ((c->heap[h] == COMPUTER || c->is == INTEGRATED) && unused > left) unused = left;
        b->heapUsage[h] = used[h];
        b->heapBudget[h] = unused + used[h];
      }
      pthread_mutex_unlock(&lock);
    }
}

static void VKAPI_CALL buffer(VkDevice d, VkBuffer b, VkMemoryRequirements *r) {
  next_buffer(d, b, r);
  if (card()) r->memoryTypeBits = card()->buffers;
}
static void VKAPI_CALL buffer2(VkDevice d, const VkBufferMemoryRequirementsInfo2 *i, VkMemoryRequirements2 *r) {
  next_buffer2(d, i, r);
  if (card()) r->memoryRequirements.memoryTypeBits = card()->buffers;
}
static void VKAPI_CALL image(VkDevice d, VkImage b, VkMemoryRequirements *r) {
  next_image(d, b, r);
  if (card()) r->memoryTypeBits = card()->images;
}
static void VKAPI_CALL image2(VkDevice d, const VkImageMemoryRequirementsInfo2 *i, VkMemoryRequirements2 *r) {
  next_image2(d, i, r);
  if (card()) r->memoryRequirements.memoryTypeBits = card()->images;
}

/* ---- its memory ---- */

static VkResult refusal(void) {
  const char *how = getenv("PRETEND_FULL");
  if (!how || !*how) return card()->refuses ? VK_ERROR_OUT_OF_DEVICE_MEMORY : VK_SUCCESS;
  if (!strcmp(how, "host")) return VK_ERROR_OUT_OF_HOST_MEMORY;
  return strcmp(how, "device") ? VK_SUCCESS : VK_ERROR_OUT_OF_DEVICE_MEMORY;
}

static VkResult VKAPI_CALL allocate(VkDevice d, const VkMemoryAllocateInfo *info, const VkAllocationCallbacks *c, VkDeviceMemory *out) {
  if (!card()) return next_allocate(d, info, c, out);
  VkMemoryAllocateInfo behind = *info;
  int heap = card()->type[info->memoryTypeIndex].heap;
  uint64_t bytes = info->allocationSize;
  behind.memoryTypeIndex = 0; /* lavapipe has one */
  pthread_mutex_lock(&lock);
  VkResult result = used[heap] + others(heap) + bytes > size_of(heap) ? refusal() : VK_SUCCESS;
  if (is_set("PRETEND_LOG"))
    fprintf(stderr, "pretend: %llu KiB of heap %d, type %u (this program has %llu MiB there)%s\n", (unsigned long long)bytes >> 10,
            heap, info->memoryTypeIndex, (unsigned long long)used[heap] >> 20, result == VK_SUCCESS ? "" : ": refused");
  if (result == VK_SUCCESS) result = next_allocate(d, &behind, c, out);
  for (int i = 0; result == VK_SUCCESS && i < MANY; i++)
    if (!held[i].memory) {
      held[i].memory = *out;
      held[i].size = bytes;
      held[i].heap = heap;
      used[heap] += bytes;
      break;
    }
  pthread_mutex_unlock(&lock);
  return result;
}
static void VKAPI_CALL give_back(VkDevice d, VkDeviceMemory m, const VkAllocationCallbacks *c) {
  pthread_mutex_lock(&lock);
  for (int i = 0; m && i < MANY; i++)
    if (held[i].memory == m) {
      used[held[i].heap] -= held[i].size;
      held[i].memory = VK_NULL_HANDLE;
      break;
    }
  pthread_mutex_unlock(&lock);
  next_free(d, m, c);
}

/* ---- losing it ---- */

static time_t lost_at;
static int away[8]; /* the cards that were lost then */
static struct { VkDevice device; int card, lost; } made[64];
static struct { VkQueue queue; VkDevice device; } queues[64];

/* (With the lock.) */
static void say_devices(const char *what) {
  if (!is_set("PRETEND_LOG")) return;
  uint64_t bytes = 0;
  int there = 0;
  for (int i = 0; i < 64; i++) there += made[i].device != VK_NULL_HANDLE;
  for (int h = 0; h < 3; h++) bytes += used[h];
  fprintf(stderr, "pretend: a device %s, %d now, with %llu MiB\n", what, there, (unsigned long long)bytes >> 20);
}

static VkResult VKAPI_CALL create(VkPhysicalDevice p, const VkDeviceCreateInfo *info, const VkAllocationCallbacks *c, VkDevice *out) {
  if (away[number_of(p)] && time(NULL) - lost_at < (time_t)number("PRETEND_LOST_FOR", 0)) return VK_ERROR_INITIALIZATION_FAILED;
  VkDeviceCreateInfo behind = *info;
  const char **names = calloc(info->enabledExtensionCount + 1, sizeof *names);
  if (!names) return VK_ERROR_OUT_OF_HOST_MEMORY;
  uint32_t count = 0;
  /* The pretended ones the driver does not know. */
  for (uint32_t i = 0; i < info->enabledExtensionCount; i++)
    if (!card() || (strcmp(info->ppEnabledExtensionNames[i], VK_EXT_PCI_BUS_INFO_EXTENSION_NAME) &&
                    strcmp(info->ppEnabledExtensionNames[i], VK_EXT_MEMORY_BUDGET_EXTENSION_NAME)))
      names[count++] = info->ppEnabledExtensionNames[i];
  behind.enabledExtensionCount = count;
  behind.ppEnabledExtensionNames = names;
  VkResult result = next_create(p, &behind, c, out);
  free(names);
  pthread_mutex_lock(&lock);
  for (int i = 0; result == VK_SUCCESS && i < 64; i++)
    if (!made[i].device) {
      made[i].device = *out;
      made[i].card = number_of(p);
      made[i].lost = 0;
      break;
    }
  if (result == VK_SUCCESS) say_devices("made");
  pthread_mutex_unlock(&lock);
  return result;
}
static void VKAPI_CALL destroy(VkDevice d, const VkAllocationCallbacks *c) {
  pthread_mutex_lock(&lock);
  for (int i = 0; i < 64; i++) {
    if (made[i].device == d) made[i].device = VK_NULL_HANDLE;
    if (queues[i].device == d) queues[i].device = VK_NULL_HANDLE, queues[i].queue = VK_NULL_HANDLE;
  }
  if (d) say_devices("destroyed");
  pthread_mutex_unlock(&lock);
  next_destroy(d, c);
}
static void remember(VkDevice d, VkQueue q) {
  pthread_mutex_lock(&lock);
  int at = -1;
  for (int i = 63; i >= 0; i--)
    if (!queues[i].queue || queues[i].queue == q) at = i;
  if (at >= 0) queues[at].queue = q, queues[at].device = d;
  pthread_mutex_unlock(&lock);
}
static void VKAPI_CALL queue(VkDevice d, uint32_t family, uint32_t index, VkQueue *out) {
  next_queue(d, family, index, out);
  remember(d, *out);
}
static void VKAPI_CALL queue2(VkDevice d, const VkDeviceQueueInfo2 *info, VkQueue *out) {
  next_queue2(d, info, out);
  remember(d, *out);
}

static VkDevice drawing; /* has a picture of a window that was fetched and not shown yet */
static void draws(VkDevice d, int now) {
  pthread_mutex_lock(&lock);
  if (now) drawing = d;
  else if (drawing == d) drawing = VK_NULL_HANDLE;
  pthread_mutex_unlock(&lock);
}

/* (With the lock.) Whether the file is there, and this call the one that says so. */
static int says_it(const char *name, VkDevice d, const char *call) {
  char first[16] = {0};
  FILE *file = fopen(name, "r");
  if (!file) return 0;
  if (fgets(first, sizeof first, file)) first[strcspn(first, "\n")] = 0;
  fclose(file);
  if (!*first) return 1;
  return !strcmp(first, call) && (strcmp(call, "submit") || drawing == d);
}

static int lost(VkDevice d, const char *call) {
  const char *file = getenv("PRETEND_LOSE");
  if (!file || !*file) return 0;
  VkDevice gone[64];
  int count = 0, answer = 0;
  pthread_mutex_lock(&lock);
  int now = says_it(file, d, call) && !unlink(file); /* who takes it away loses them all */
  if (now) memset(away, 0, sizeof away);
  for (int i = 0; i < 64; i++) {
    if (now && made[i].device && !made[i].lost) gone[count++] = made[i].device, away[made[i].card] = 1;
    if (made[i].device == d) answer = made[i].lost || now;
  }
  pthread_mutex_unlock(&lock);
  if (now) {
    fprintf(stderr, "pretend: %d device(s) lost, says %s\n", count, call);
    lost_at = time(NULL);
    /* A lost card works on nothing any more. This one is the processor: let it finish. */
    for (int i = 0; i < count; i++) next_device_idle(gone[i]);
    pthread_mutex_lock(&lock);
    for (int i = 0; i < 64; i++)
      for (int n = 0; n < count; n++)
        if (made[i].device == gone[n]) made[i].lost = 1;
    pthread_mutex_unlock(&lock);
  }
  return answer;
}
static VkDevice device_of(VkQueue q) {
  VkDevice d = VK_NULL_HANDLE;
  pthread_mutex_lock(&lock);
  for (int i = 0; i < 64; i++)
    if (queues[i].queue == q) d = queues[i].device;
  pthread_mutex_unlock(&lock);
  return d;
}

#define GONE(device, name, call) return lost(device, name) ? VK_ERROR_DEVICE_LOST : call
static VkResult VKAPI_CALL device_idle(VkDevice d) { GONE(d, "idle", next_device_idle(d)); }
static VkResult VKAPI_CALL queue_idle(VkQueue q) { GONE(device_of(q), "idle", next_queue_idle(q)); }
static VkResult VKAPI_CALL submit(VkQueue q, uint32_t n, const VkSubmitInfo *s, VkFence f) { GONE(device_of(q), "submit", next_submit(q, n, s, f)); }
static VkResult VKAPI_CALL submit2(VkQueue q, uint32_t n, const VkSubmitInfo2 *s, VkFence f) { GONE(device_of(q), "submit", next_submit2(q, n, s, f)); }
static VkResult VKAPI_CALL wait_fences(VkDevice d, uint32_t n, const VkFence *f, VkBool32 all, uint64_t t) { GONE(d, "wait", next_wait_fences(d, n, f, all, t)); }
static VkResult VKAPI_CALL fence_status(VkDevice d, VkFence f) { GONE(d, "wait", next_fence_status(d, f)); }
static VkResult VKAPI_CALL wait_semaphores(VkDevice d, const VkSemaphoreWaitInfo *i, uint64_t t) { GONE(d, "wait", next_wait_semaphores(d, i, t)); }
static VkResult VKAPI_CALL counter(VkDevice d, VkSemaphore s, uint64_t *v) { GONE(d, "wait", next_counter(d, s, v)); }
static VkResult VKAPI_CALL results(VkDevice d, VkQueryPool p, uint32_t a, uint32_t n, size_t s, void *o, VkDeviceSize b, VkQueryResultFlags f) { GONE(d, "wait", next_results(d, p, a, n, s, o, b, f)); }
static VkResult fetched(VkDevice d, VkResult result) {
  if (result == VK_SUCCESS || result == VK_SUBOPTIMAL_KHR) draws(d, 1);
  return result;
}
static VkResult VKAPI_CALL acquire(VkDevice d, VkSwapchainKHR s, uint64_t t, VkSemaphore m, VkFence f, uint32_t *i) { GONE(d, "acquire", fetched(d, next_acquire(d, s, t, m, f, i))); }
static VkResult VKAPI_CALL acquire2(VkDevice d, const VkAcquireNextImageInfoKHR *a, uint32_t *i) { GONE(d, "acquire", fetched(d, next_acquire2(d, a, i))); }
static VkResult VKAPI_CALL present(VkQueue q, const VkPresentInfoKHR *p) {
  VkDevice d = device_of(q);
  draws(d, 0);
  GONE(d, "present", next_present(q, p));
}

/* ---- windows ---- */

static struct { VkSurfaceKHR surface; uint64_t window; } surfaces[64];
static struct { VkSwapchainKHR swapchain; uint64_t window; } swapchains[64];

static VkResult VKAPI_CALL new_instance(const VkInstanceCreateInfo *info, const VkAllocationCallbacks *c, VkInstance *out) {
  if (!is_set("PRETEND_NO_SCREEN")) return next_instance(info, c, out);
  VkInstanceCreateInfo more = *info;
  const char **names = calloc(info->enabledExtensionCount + 1, sizeof *names);
  if (!names) return VK_ERROR_OUT_OF_HOST_MEMORY;
  for (uint32_t i = 0; i < info->enabledExtensionCount; i++) names[i] = info->ppEnabledExtensionNames[i];
  names[more.enabledExtensionCount++] = VK_EXT_HEADLESS_SURFACE_EXTENSION_NAME;
  more.ppEnabledExtensionNames = names;
  VkResult result = next_instance(&more, c, out);
  free(names);
  return result;
}

/* What each system's info of a surface has at the same place. (Without the headers of all of them.) */
struct of_a_window { VkStructureType type; const void *next; VkFlags flags; void *server; union { uint32_t number; uint64_t id; }; };
typedef VkResult(VKAPI_CALL *new_surface)(VkInstance, const struct of_a_window *, const VkAllocationCallbacks *, VkSurfaceKHR *);
static VkResult surface(PFN_vkVoidFunction next, uint64_t window, VkInstance instance, const struct of_a_window *info, const VkAllocationCallbacks *c, VkSurfaceKHR *out) {
  VkResult result;
  if (is_set("PRETEND_NO_SCREEN")) {
    PFN_vkCreateHeadlessSurfaceEXT none = (PFN_vkCreateHeadlessSurfaceEXT)real()(instance, "vkCreateHeadlessSurfaceEXT");
    VkHeadlessSurfaceCreateInfoEXT nowhere = {.sType = VK_STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO_EXT};
    result = none ? none(instance, &nowhere, c, out) : VK_ERROR_INITIALIZATION_FAILED;
  } else {
    result = ((new_surface)next)(instance, info, c, out);
  }
  pthread_mutex_lock(&lock);
  for (int i = 0; result == VK_SUCCESS && i < 64; i++)
    if (!surfaces[i].surface) {
      surfaces[i].surface = *out;
      surfaces[i].window = window;
      break;
    }
  pthread_mutex_unlock(&lock);
  return result;
}
static VkResult VKAPI_CALL xcb(VkInstance n, const struct of_a_window *i, const VkAllocationCallbacks *c, VkSurfaceKHR *out) { return surface(next_xcb, i->number, n, i, c, out); }
static VkResult VKAPI_CALL xlib(VkInstance n, const struct of_a_window *i, const VkAllocationCallbacks *c, VkSurfaceKHR *out) { return surface(next_xlib, i->id, n, i, c, out); }
static VkResult VKAPI_CALL wayland(VkInstance n, const struct of_a_window *i, const VkAllocationCallbacks *c, VkSurfaceKHR *out) { return surface(next_wayland, i->id, n, i, c, out); }
static void VKAPI_CALL no_surface(VkInstance instance, VkSurfaceKHR s, const VkAllocationCallbacks *c) {
  pthread_mutex_lock(&lock);
  for (int i = 0; i < 64; i++)
    if (surfaces[i].surface == s) surfaces[i].surface = VK_NULL_HANDLE;
  pthread_mutex_unlock(&lock);
  next_no_surface(instance, s, c);
}

static VkResult VKAPI_CALL swapchain(VkDevice d, const VkSwapchainCreateInfoKHR *info, const VkAllocationCallbacks *c, VkSwapchainKHR *out) {
  if (lost(d, "swapchain")) return VK_ERROR_DEVICE_LOST;
  uint64_t window = 0;
  int taken = 0;
  pthread_mutex_lock(&lock);
  for (int i = 0; i < 64; i++)
    if (surfaces[i].surface == info->surface) window = surfaces[i].window;
  for (int i = 0; window && i < 64; i++) {
    if (!swapchains[i].swapchain || swapchains[i].window != window) continue;
    if (swapchains[i].swapchain == info->oldSwapchain) swapchains[i].window = 0; /* it retires */
    else taken = 1;
  }
  pthread_mutex_unlock(&lock);
  if (taken) {
    fprintf(stderr, "pretend: the window has another swapchain\n");
    return VK_ERROR_NATIVE_WINDOW_IN_USE_KHR;
  }
  VkResult result = next_swapchain(d, info, c, out);
  pthread_mutex_lock(&lock);
  for (int i = 0; result == VK_SUCCESS && i < 64; i++)
    if (!swapchains[i].swapchain) {
      swapchains[i].swapchain = *out;
      swapchains[i].window = window;
      break;
    }
  pthread_mutex_unlock(&lock);
  return result;
}
static void VKAPI_CALL no_swapchain(VkDevice d, VkSwapchainKHR s, const VkAllocationCallbacks *c) {
  pthread_mutex_lock(&lock);
  for (int i = 0; i < 64; i++)
    if (swapchains[i].swapchain == s) swapchains[i].swapchain = VK_NULL_HANDLE;
  pthread_mutex_unlock(&lock);
  next_no_swapchain(d, s, c);
}

/* ---- the way in ---- */

static PFN_vkVoidFunction swap(const char *name, PFN_vkVoidFunction found);
static PFN_vkVoidFunction VKAPI_CALL device_proc(VkDevice d, const char *name) { return swap(name, next_proc(d, name)); }
static PFN_vkVoidFunction swap(const char *name, PFN_vkVoidFunction found) {
  if (!found) return found;
#define FOR(called, next, ours) \
  if (!strcmp(name, called)) { next = (void *)found; return (PFN_vkVoidFunction)ours; }
  FOR("vkCreateInstance", next_instance, new_instance)
  FOR("vkCreateXcbSurfaceKHR", next_xcb, xcb)
  FOR("vkCreateXlibSurfaceKHR", next_xlib, xlib)
  FOR("vkCreateWaylandSurfaceKHR", next_wayland, wayland)
  FOR("vkDestroySurfaceKHR", next_no_surface, no_surface)
  FOR("vkCreateSwapchainKHR", next_swapchain, swapchain)
  FOR("vkDestroySwapchainKHR", next_no_swapchain, no_swapchain)
  FOR("vkEnumeratePhysicalDevices", next_devices, devices)
  FOR("vkEnumerateDeviceExtensionProperties", next_extensions, extensions)
  FOR("vkGetPhysicalDeviceProperties", next_properties, properties)
  FOR("vkGetPhysicalDeviceProperties2", next_properties2, properties2)
  FOR("vkGetPhysicalDeviceProperties2KHR", next_properties2, properties2)
  FOR("vkGetPhysicalDeviceMemoryProperties", next_memory, memory)
  FOR("vkGetPhysicalDeviceMemoryProperties2", next_memory2, memory2)
  FOR("vkGetPhysicalDeviceMemoryProperties2KHR", next_memory2, memory2)
  FOR("vkCreateDevice", next_create, create)
  FOR("vkDestroyDevice", next_destroy, destroy)
  FOR("vkGetDeviceProcAddr", next_proc, device_proc)
  FOR("vkGetDeviceQueue", next_queue, queue)
  FOR("vkGetDeviceQueue2", next_queue2, queue2)
  FOR("vkAllocateMemory", next_allocate, allocate)
  FOR("vkFreeMemory", next_free, give_back)
  FOR("vkGetBufferMemoryRequirements", next_buffer, buffer)
  FOR("vkGetBufferMemoryRequirements2", next_buffer2, buffer2)
  FOR("vkGetBufferMemoryRequirements2KHR", next_buffer2, buffer2)
  FOR("vkGetImageMemoryRequirements", next_image, image)
  FOR("vkGetImageMemoryRequirements2", next_image2, image2)
  FOR("vkGetImageMemoryRequirements2KHR", next_image2, image2)
  FOR("vkDeviceWaitIdle", next_device_idle, device_idle)
  FOR("vkQueueWaitIdle", next_queue_idle, queue_idle)
  FOR("vkQueueSubmit", next_submit, submit)
  FOR("vkQueueSubmit2", next_submit2, submit2)
  FOR("vkQueueSubmit2KHR", next_submit2, submit2)
  FOR("vkWaitForFences", next_wait_fences, wait_fences)
  FOR("vkGetFenceStatus", next_fence_status, fence_status)
  FOR("vkWaitSemaphores", next_wait_semaphores, wait_semaphores)
  FOR("vkWaitSemaphoresKHR", next_wait_semaphores, wait_semaphores)
  FOR("vkGetSemaphoreCounterValue", next_counter, counter)
  FOR("vkGetSemaphoreCounterValueKHR", next_counter, counter)
  FOR("vkAcquireNextImageKHR", next_acquire, acquire)
  FOR("vkAcquireNextImage2KHR", next_acquire2, acquire2)
  FOR("vkQueuePresentKHR", next_present, present)
  FOR("vkGetQueryPoolResults", next_results, results)
  return found;
}

__attribute__((visibility("default"))) PFN_vkVoidFunction VKAPI_CALL vkGetInstanceProcAddr(VkInstance instance, const char *name) {
  if (!strcmp(name, "vkGetInstanceProcAddr")) return (PFN_vkVoidFunction)vkGetInstanceProcAddr;
  return swap(name, real()(instance, name));
}

/* ---- NVIDIA's library, for who has how much of a card ---- */

#define SHOWN __attribute__((visibility("default")))
struct program { unsigned pid; unsigned long long bytes; unsigned instances[2]; };

SHOWN int nvmlInit_v2(void) { return 0; }

SHOWN int nvmlDeviceGetHandleByPciBusId_v2(const char *address, void **device) {
  if (!card() || card()->vendor != 0x10de || strcmp(address, "0000:01:00.0")) return 6; /* not found */
  *device = (void *)card();
  return 0;
}

SHOWN int nvmlDeviceGetGraphicsRunningProcesses_v3(void *device, unsigned *count, struct program *out) {
  const char *text = getenv("PRETEND_PROGRAMS");
  unsigned n = 0, pid, mib;
  int read;
  (void)device;
  for (; text && n < *count && sscanf(text, " %u:%u%n", &pid, &mib, &read) == 2; text += read)
    out[n++] = (struct program){pid, mib * MB, {0, 0}};
  *count = n;
  return 0;
}

SHOWN int nvmlDeviceGetComputeRunningProcesses_v3(void *device, unsigned *count, struct program *out) {
  (void)device, (void)out;
  *count = 0;
  return 0;
}

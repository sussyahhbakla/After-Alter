//! BAE: which of a computer's memories a buffer or texture is made in, and whether there is
//! room for it there.
//!
//! A graphics card shows the processor all of its memory (Resizable BAR), or only a window
//! of some 256 MiB, which is a heap of its own. Upstream puts whatever the processor writes
//! into that window, and looks only there whether it fits: with other programs in it, or for
//! a picture that is larger, it was "out of memory" with gigabytes free on the card and in
//! the computer. Here each resource has a list of places, the best first, and is made in the
//! first that has room and that the driver gives.
//!
//! The rest is what `dx12/suballocation.rs` does on Windows, under the same names: small
//! blocks on a card that is nearly full, and the computer's memory for what a small card has
//! no room for.

use alloc::{string::String, sync::Arc};
use core::{
    cell::Cell,
    fmt::Write as _,
    ops::Deref,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};
use std::time::Instant;

use arrayvec::ArrayVec;
use ash::{ext, vk};
use gpu_allocator::{
    vulkan::{AllocationCreateDesc, AllocationScheme, AllocatorCreateDesc},
    AllocationError, MemoryLocation,
};
use parking_lot::Mutex;

use crate::AllocationSizes;

/// A buffer of at most so many bytes is made even where there seems to be no room: the driver
/// has the last word on it. One that is written as it is made (`create_buffer_init`) has no
/// way to fail, wgpu ends the program then; and next to the textures they are nothing.
const SMALL_BUFFER: u64 = 16 << 20;

const SMALL_BLOCK: u64 = 32 << 20;

/// So much of a card this process may have however little others leave of it, but no more
/// than a quarter, where the kernel moves memory of theirs away for whoever draws: with Mesa's
/// drivers for AMD and Intel. (NVIDIA's refuses.) Windows does the same for the program in
/// front.
const LEAST_ON_CARD: u64 = 1 << 30;

/// So long a look at the heaps counts while there is plenty of room: asking takes as long as
/// a few draws.
const MOMENT: Duration = Duration::from_millis(10);

/// [`small_memory_blocks`].
static SMALL_BLOCKS: AtomicBool = AtomicBool::new(false);

/// From now on graphics memory is asked for in blocks of 32 MiB, and larger textures get one
/// of their own size, instead of 128 to 256 MiB at a time. Of a large block all stays with
/// the process while one texture is in it: twice what is used, at worst. Small ones go back
/// at once, but asking anew takes time: they are for a card that is full.
pub fn small_memory_blocks(on: bool) {
    SMALL_BLOCKS.store(on, Ordering::Relaxed);
}

/// [`in_computers_memory`].
static IN_COMPUTERS_MEMORY: AtomicU64 = AtomicU64::new(0);

std::thread_local! {
    /// [`only_on_the_card`].
    static ONLY_ON_THE_CARD: Cell<bool> = const { Cell::new(false) };
    /// [`made_in_computers_memory`].
    static MADE_AWAY: Cell<bool> = const { Cell::new(false) };
}

/// Bytes of the textures and buffers that are in the computer's memory because the card had
/// no room for them.
pub fn in_computers_memory() -> u64 {
    IN_COMPUTERS_MEMORY.load(Ordering::Relaxed)
}

/// [`lend`].
static LENT: AtomicU64 = AtomicU64::new(0);

/// At most so many bytes go to the computer's memory where the card has no room for them.
/// Without this, or with 0, making them fails, as upstream.
pub fn lend(bytes: u64) {
    LENT.store(bytes, Ordering::Relaxed);
}

/// Whether what this thread makes from now on fails where the card has no room for it (its
/// maker has other ways), instead of going to the computer's memory. Returns what it was.
pub fn only_on_the_card(only: bool) -> bool {
    ONLY_ON_THE_CARD.replace(only)
}

/// Whether any of what this thread made since the last call went to the computer's memory.
pub fn made_in_computers_memory() -> bool {
    MADE_AWAY.take()
}

/// [`budget_at_most`].
static BUDGET_AT_MOST: AtomicU64 = AtomicU64::new(u64::MAX);

/// The process may have no more than `bytes` of the card when a resource is made: to try a
/// small graphics card on a large one, or without any.
pub fn budget_at_most(bytes: u64) {
    BUDGET_AT_MOST.store(bytes, Ordering::Relaxed);
}

/// Bytes of this process's textures and buffers in each heap, for drivers that do not tell.
static OURS: [AtomicU64; vk::MAX_MEMORY_HEAPS] =
    [const { AtomicU64::new(0) }; vk::MAX_MEMORY_HEAPS];

/// Those the GPU alone uses, but for [`IN_COMPUTERS_MEMORY`]: what would be on a card if there
/// were one.
static ON_THE_CARD: AtomicU64 = AtomicU64::new(0);

type Flags = vk::MemoryPropertyFlags;

const NONE: Flags = Flags::empty();
const LOCAL: Flags = Flags::DEVICE_LOCAL;
/// What the processor reads and writes without further ado.
const SEEN: Flags = both(Flags::HOST_VISIBLE, Flags::HOST_COHERENT);
const CACHED: Flags = both(SEEN, Flags::HOST_CACHED);
/// That on the card: all of it, or the window.
const SEEN_LOCAL: Flags = both(SEEN, LOCAL);
/// What gpu-allocator does not use.
const ODD: Flags = both(Flags::LAZILY_ALLOCATED, Flags::PROTECTED);

const fn both(a: Flags, b: Flags) -> Flags {
    Flags::from_raw(a.as_raw() | b.as_raw())
}

/// What a resource is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    /// The GPU alone uses it.
    Gpu,
    /// The processor writes it, the GPU copies it to where it is used.
    Upload,
    /// The processor writes it, the GPU uses it where it is.
    Shared,
    /// The GPU writes it, the processor reads it.
    ReadBack,
}

impl Purpose {
    pub(super) fn of(usage: wgt::BufferUses) -> Self {
        use wgt::BufferUses as Uses;
        let copied = Uses::MAP_WRITE | Uses::COPY_SRC | Uses::COPY_DST;
        let read = usage.contains(Uses::MAP_READ);
        match usage.contains(Uses::MAP_WRITE) {
            false if read => Self::ReadBack,
            false => Self::Gpu,
            true if copied.contains(usage) => Self::Upload,
            true => Self::Shared,
        }
    }

    /// The memory for it, the best first: with these flags, without those.
    ///
    /// What is only copied from does not go into a card's window: writing there is no faster,
    /// and it is every program's. (Windows has upload buffers in the computer's memory, too.)
    fn wishes(self) -> &'static [(Flags, Flags)] {
        match self {
            Self::Gpu => &[(LOCAL, NONE)],
            Self::Upload => &[(SEEN, LOCAL), (SEEN, NONE)],
            Self::Shared => &[(SEEN_LOCAL, NONE), (SEEN, NONE)],
            Self::ReadBack => &[(CACHED, NONE), (SEEN, LOCAL), (SEEN, NONE)],
        }
    }
}

/// One of the memories, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Heap {
    size: u64,
    /// Of the card's own memory (or of all there is, where it has none).
    local: bool,
    /// What this process has there.
    pub(super) used: u64,
    /// What this process may have there, with that.
    pub(super) budget: u64,
    /// What it gets whatever the budget is ([`LEAST_ON_CARD`]).
    least: u64,
}

impl Heap {
    /// Whether `bytes` more stay within `percent` of the budget.
    fn has_room(&self, bytes: u64, percent: u64) -> bool {
        self.used.saturating_add(bytes) < self.budget.max(self.least) / 100 * percent
    }
}

/// The memories of a computer, as its driver has them at the moment.
#[derive(Clone, Debug, Default)]
pub(super) struct Heaps {
    pub(super) heaps: ArrayVec<Heap, { vk::MAX_MEMORY_HEAPS }>,
    /// The kinds of memory there are, by number (Vulkan's memory types), and the heap of each.
    kinds: ArrayVec<(Flags, usize), { vk::MAX_MEMORY_TYPES }>,
    /// The GPU has no memory of its own: all of them are the computer's.
    unified: bool,
}

impl Heaps {
    /// What the driver of a GPU `is` said, `ours` being what this process has in each heap.
    fn new(
        base: &vk::PhysicalDeviceMemoryProperties,
        said: Option<&vk::PhysicalDeviceMemoryBudgetPropertiesEXT>,
        is: vk::PhysicalDeviceType,
        ours: impl Fn(usize) -> u64,
    ) -> Self {
        let software = is == vk::PhysicalDeviceType::CPU;
        let heaps = base.memory_heaps_as_slice();
        // (0 for every heap: it does not know. 0 for one of them is what Mesa's driver for AMD
        // says of a heap that others have all of.)
        let said = said.filter(|said| said.heap_budget[..heaps.len()].iter().any(|of| *of > 0));
        let heaps = heaps.iter().enumerate().map(|(i, heap)| {
            let (used, budget) = match said {
                // What others have is not known: as if they had nothing.
                None => (ours(i), heap.size),
                // Mesa's drawing with the processor: its older versions say how much of the
                // computer's memory all programs use, its newer ones how much is free.
                Some(said) if software => {
                    let free = match said.heap_budget[i] >= heap.size {
                        true => heap.size.saturating_sub(said.heap_usage[i]),
                        false => said.heap_budget[i],
                    };
                    (ours(i), heap.size.min(ours(i) + free))
                }
                Some(said) => (said.heap_usage[i], said.heap_budget[i]),
            };
            Heap {
                size: heap.size,
                local: heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL),
                used,
                budget,
                least: 0,
            }
        });
        let kinds = base.memory_types_as_slice().iter();
        Self {
            heaps: heaps.collect(),
            kinds: kinds
                .map(|kind| (kind.property_flags, kind.heap_index as usize))
                .collect(),
            unified: software || is == vk::PhysicalDeviceType::INTEGRATED_GPU,
        }
    }

    /// [`LEAST_ON_CARD`] of a card of `vendor` (Vulkan's number for who made it).
    fn make_room(&mut self, vendor: u32) {
        if !self.unified && matches!(vendor, AMD | INTEL) {
            for heap in self.heaps.iter_mut().filter(|heap| heap.local) {
                heap.least = LEAST_ON_CARD.min(heap.size / 4);
            }
        }
    }

    /// [`budget_at_most`]: the card's memory has `bytes`, whatever it is. `on_the_card`: what
    /// this process would have on it, where there is no card.
    fn pretend(&mut self, bytes: u64, on_the_card: u64) {
        if self.unified {
            for heap in self.heaps.iter_mut().filter(|heap| heap.local) {
                heap.used = on_the_card;
            }
        }
        let used: u64 = self.of_the_card().map(|heap| heap.used).sum();
        for heap in self.heaps.iter_mut().filter(|heap| heap.local) {
            heap.budget = heap.budget.min(bytes.saturating_sub(used - heap.used));
            heap.least = heap.least.min(heap.budget);
        }
    }

    fn of_the_card(&self) -> impl Iterator<Item = &Heap> {
        self.heaps.iter().filter(|heap| heap.local)
    }

    fn heap(&self, kind: usize) -> &Heap {
        &self.heaps[self.kinds[kind].1]
    }

    /// The kinds of memory `wishes` ask for, of those `allowed` (one bit each), once each.
    fn kinds(
        &self,
        allowed: u32,
        wishes: &[(Flags, Flags)],
    ) -> ArrayVec<usize, { vk::MAX_MEMORY_TYPES }> {
        let mut found = ArrayVec::new();
        for &(with, without) in wishes {
            for (kind, &(flags, _)) in self.kinds.iter().enumerate() {
                if allowed & (1 << kind) != 0
                    && flags.contains(with)
                    && !flags.intersects(both(without, ODD))
                    && !found.contains(&kind)
                {
                    found.push(kind);
                }
            }
        }
        found
    }

    /// Where to try to make what is `asked` for, in this order; nowhere: there is no room.
    fn places(&self, asked: &Asked, rules: &Rules) -> ArrayVec<Place, PLACES> {
        let mut kinds = self.kinds(asked.kinds, asked.purpose.wishes());
        let mut elsewhere = match asked.purpose {
            Purpose::Gpu => self.kinds(asked.kinds, &[(NONE, LOCAL)]),
            _ => ArrayVec::new(),
        };
        // (AMD's processors have two heaps, both of them the computer's memory.)
        if self.unified {
            kinds.extend(elsewhere.drain(..));
        }
        // To try a small card where there is none, the same memory stands for the computer's.
        let stands_in = elsewhere.is_empty() && rules.pretends && asked.purpose == Purpose::Gpu;
        if stands_in {
            elsewhere = kinds.clone();
        }

        let fits = |kind: usize, bytes| {
            // (Nor is what the processor reads and writes on a card that is only pretended.)
            let on_none = self.unified && rules.pretends && asked.purpose != Purpose::Gpu;
            let percent = rules.percent.filter(|_| !on_none);
            percent.is_none_or(|percent| self.heap(kind).has_room(bytes, percent))
        };
        let mut places = ArrayVec::new();
        let mut add = |kind, away| {
            let place = Place { kind, away };
            if !places.contains(&place) {
                places.push(place);
            }
        };
        // First where a whole new block fits; then where it does itself, for there may be a
        // block with a gap.
        for block in [true, false] {
            for &kind in &kinds {
                let block = match self.kinds[kind].0.contains(SEEN) {
                    _ if !block => 0,
                    true => rules.host_block,
                    false => rules.device_block,
                };
                if fits(kind, asked.bytes.max(block)) {
                    add(kind, false);
                }
            }
        }
        if asked.small {
            kinds.iter().for_each(|&kind| add(kind, false));
        }
        // (A fifth of the computer's memory a program may use stays for what the processor
        // writes there.)
        let lent = |kind: usize| {
            let room = stands_in || self.heap(kind).has_room(asked.bytes, 80);
            asked.bytes <= rules.lent && room
        };
        let elsewhere = elsewhere.into_iter();
        let elsewhere = elsewhere.filter(|&kind| asked.small || lent(kind));
        elsewhere.for_each(|kind| add(kind, true));
        places
    }

    /// All in one line, for the log.
    fn text(&self) -> String {
        let mut text = String::new();
        for (i, heap) in self.heaps.iter().enumerate() {
            let _ = write!(
                text,
                "{}{} MiB{}, {} used of {}",
                if i > 0 { "; " } else { "" },
                heap.size >> 20,
                match (heap.local, self.unified) {
                    (true, false) => " on the card",
                    _ => " of the computer's",
                },
                heap.used >> 20,
                heap.budget >> 20,
            );
        }
        text
    }
}

/// Each kind of memory, and each of them as the computer's ([`Place::away`]).
const PLACES: usize = 2 * vk::MAX_MEMORY_TYPES;

/// What a resource needs.
#[derive(Clone, Copy, Debug)]
struct Asked {
    purpose: Purpose,
    bytes: u64,
    /// The kinds of memory it can be in, one bit each.
    kinds: u32,
    /// [`SMALL_BUFFER`].
    small: bool,
}

#[derive(Clone, Copy, Debug)]
struct Rules {
    /// Of a heap's budget, in percent. `None`: whatever the driver gives.
    percent: Option<u64>,
    /// What gpu-allocator asks the driver for at least, of memory the processor sees and of
    /// other.
    host_block: u64,
    device_block: u64,
    /// What this thread may have of the computer's memory for what the card has no room for.
    lent: u64,
    /// [`budget_at_most`].
    pretends: bool,
}

/// A kind of memory to make something in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    kind: usize,
    /// It is the computer's, because the card has no room.
    away: bool,
}

/// What a graphics card has of memory, in bytes; what there is of the computer's for a GPU
/// that has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardMemory {
    pub total: u64,
    /// What this process has of it.
    pub used: u64,
    /// What this process may have of it, with that; all of it where the driver does not tell.
    pub budget: u64,
    /// What it gets even where others leave less: the kernel makes room for it. 0 where it does
    /// not.
    pub least: u64,
}

const AMD: u32 = 0x1002;
const INTEL: u32 = 0x8086;

impl Heaps {
    /// `vendor`: Vulkan's number for who made the card.
    fn card(&self, vendor: u32) -> CardMemory {
        let memory = |heap: &Heap| CardMemory {
            total: heap.size,
            used: heap.used,
            budget: heap.budget,
            least: heap.least,
        };
        // Theirs say how much is in the window and how much beside it. NVIDIA's (and Mesa's
        // for NVIDIA's cards) say how much the card has, and the window once more.
        if self.unified || matches!(vendor, AMD | INTEL) {
            let heaps = self.heaps.iter().filter(|heap| heap.local || self.unified);
            heaps
                .map(memory)
                .fold(CardMemory::default(), |all, one| CardMemory {
                    total: all.total + one.total,
                    used: all.used + one.used,
                    budget: all.budget + one.budget,
                    least: all.least + one.least,
                })
        } else {
            let largest = self.of_the_card().max_by_key(|heap| heap.size);
            largest.map(memory).unwrap_or_default()
        }
    }
}

/// Whom to ask.
struct Driver {
    instance: Arc<super::InstanceShared>,
    device: vk::PhysicalDevice,
    is: vk::PhysicalDeviceType,
    vendor: u32,
    /// It has `VK_EXT_memory_budget`.
    tells: bool,
}

impl Driver {
    fn look(&self) -> Heaps {
        let mut heaps = self.heaps();
        heaps.make_room(self.vendor);
        heaps
    }

    fn heaps(&self) -> Heaps {
        let mut said = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let ours = |heap: usize| OURS[heap].load(Ordering::Relaxed);
        if let Some(functions) = &self.instance.get_physical_device_properties {
            let tells = self.tells;
            let mut base = vk::PhysicalDeviceMemoryProperties2::default();
            if tells {
                base = base.push_next(&mut said);
            }
            unsafe { functions.get_physical_device_memory_properties2(self.device, &mut base) };
            let base = base.memory_properties;
            return Heaps::new(&base, tells.then_some(&said), self.is, ours);
        }
        let base = unsafe {
            let raw = &self.instance.raw;
            raw.get_physical_device_memory_properties(self.device)
        };
        Heaps::new(&base, None, self.is, ours)
    }
}

impl super::Adapter {
    fn driver(&self) -> Driver {
        Driver {
            instance: Arc::clone(&self.instance),
            device: self.raw,
            is: self.phd_capabilities.properties().device_type,
            vendor: self.phd_capabilities.properties().vendor_id,
            tells: self
                .phd_capabilities
                .supports_extension(ext::memory_budget::NAME),
        }
    }

    /// What the card has of memory, and how much of it is in use, now.
    pub fn card_memory(&self) -> CardMemory {
        let driver = self.driver();
        driver.look().card(driver.vendor)
    }

    /// The memories there are, for the log.
    pub fn memory_in_words(&self) -> String {
        self.driver().look().text()
    }
}

/// Memory of a resource.
#[derive(Debug)]
pub struct Allocation {
    inner: gpu_allocator::vulkan::Allocation,
    /// Of [`Allocator::small`].
    small: bool,
    purpose: Purpose,
    heap: usize,
    /// [`IN_COMPUTERS_MEMORY`].
    away: bool,
}

impl Deref for Allocation {
    type Target = gpu_allocator::vulkan::Allocation;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl Allocation {
    /// The counts it is in.
    fn counts(&self) -> impl Iterator<Item = &'static AtomicU64> {
        let whose = match self.away {
            true => Some(&IN_COMPUTERS_MEMORY),
            false => (self.purpose == Purpose::Gpu).then_some(&ON_THE_CARD),
        };
        whose.into_iter().chain([&OURS[self.heap]])
    }
}

/// Where a device's textures and buffers get their memory.
pub(super) struct Allocator {
    inner: Mutex<gpu_allocator::vulkan::Allocator>,
    /// The same with small blocks ([`small_memory_blocks`]).
    small: Mutex<gpu_allocator::vulkan::Allocator>,
    driver: Driver,
    /// The last look, and what was made since.
    seen: Mutex<Option<(Instant, Heaps)>>,
    /// The least [`Self::inner`] asks the driver for, of memory the processor sees and of other.
    blocks: (u64, u64),
}

impl Allocator {
    pub(super) fn new(
        adapter: &super::Adapter,
        device: &ash::Device,
        memory_hints: &wgt::MemoryHints,
        buffer_device_address: bool,
    ) -> Result<Self, crate::DeviceError> {
        let allocator = |sizes: AllocationSizes| {
            gpu_allocator::vulkan::Allocator::new(&AllocatorCreateDesc {
                instance: adapter.instance.raw.clone(),
                device: device.clone(),
                physical_device: adapter.raw,
                debug_settings: Default::default(),
                buffer_device_address,
                allocation_sizes: sizes.into(),
            })
        };
        let sizes = AllocationSizes::from_memory_hints(memory_hints);
        let blocks = (sizes.min_host_memblock_size, sizes.min_device_memblock_size);
        Ok(Self {
            inner: Mutex::new(allocator(sizes)?),
            small: Mutex::new(allocator(Self::small_sizes())?),
            driver: adapter.driver(),
            seen: Mutex::new(None),
            blocks,
        })
    }

    fn small_sizes() -> AllocationSizes {
        AllocationSizes::from_memory_hints(&wgt::MemoryHints::Manual {
            suballocated_device_memory_block_size: SMALL_BLOCK..SMALL_BLOCK,
        })
    }

    fn of(&self, small: bool) -> &Mutex<gpu_allocator::vulkan::Allocator> {
        match small {
            true => &self.small,
            false => &self.inner,
        }
    }

    /// What there is now.
    pub(super) fn look(&self) -> Heaps {
        let mut heaps = self.driver.look();
        let at_most = BUDGET_AT_MOST.load(Ordering::Relaxed);
        if at_most != u64::MAX {
            heaps.pretend(at_most, ON_THE_CARD.load(Ordering::Relaxed));
        }
        heaps
    }

    /// Memory for a resource, from the best place that has room for it. `buffer`: otherwise
    /// it is a texture.
    pub(super) fn allocate(
        &self,
        name: &str,
        requirements: vk::MemoryRequirements,
        purpose: Purpose,
        buffer: bool,
    ) -> Result<Allocation, crate::DeviceError> {
        let small_blocks = SMALL_BLOCKS.load(Ordering::Relaxed);
        let (host_block, device_block) = match small_blocks {
            true => {
                let sizes = Self::small_sizes();
                (sizes.min_host_memblock_size, sizes.min_device_memblock_size)
            }
            false => self.blocks,
        };
        let lent = LENT
            .load(Ordering::Relaxed)
            .saturating_sub(in_computers_memory());
        let thresholds = &self.driver.instance.memory_budget_thresholds;
        let rules = Rules {
            percent: thresholds.for_resource_creation.map(u64::from),
            host_block,
            device_block,
            lent: if ONLY_ON_THE_CARD.get() { 0 } else { lent },
            pretends: BUDGET_AT_MOST.load(Ordering::Relaxed) != u64::MAX,
        };
        let asked = Asked {
            purpose,
            bytes: requirements.size,
            kinds: requirements.memory_type_bits,
            small: buffer && requirements.size <= SMALL_BUFFER,
        };

        let (places, heaps) = self.places(&asked, &rules);
        for place in &places {
            // Where a large block is not to be had there may be room for a small one.
            for small in [false, true] {
                if small_blocks && !small {
                    continue;
                }
                let made = self.of(small).lock().allocate(&AllocationCreateDesc {
                    name,
                    requirements: vk::MemoryRequirements {
                        memory_type_bits: 1 << place.kind,
                        ..requirements
                    },
                    // (There is only one kind to choose from.)
                    location: MemoryLocation::Unknown,
                    linear: buffer,
                    allocation_scheme: AllocationScheme::GpuAllocatorManaged,
                });
                match made {
                    Ok(inner) => return Ok(self.count(inner, small, purpose, *place, &heaps)),
                    Err(error) => only_refused(error, name, place)?,
                }
            }
        }
        // (Whoever wants it only on the card has other ways, and goes them many times a frame.)
        let level = match ONLY_ON_THE_CARD.get() {
            true => log::Level::Debug,
            false => log::Level::Warn,
        };
        log::log!(
            level,
            "Allocation would result in an OOM condition\n\
            Request: {asked:?} for {name}\n\
            Memory: {}",
            heaps.text(),
        );
        Err(crate::DeviceError::OutOfMemory)
    }

    /// [`Heaps::places`], with a look that is not old, and that look.
    fn places(&self, asked: &Asked, rules: &Rules) -> (ArrayVec<Place, PLACES>, Heaps) {
        let mut seen = self.seen.lock();
        let recent = seen
            .take()
            .filter(|(at, _)| at.elapsed() < MOMENT)
            .filter(|(_, heaps)| {
                // (Half of what the process may have is free.)
                let half = Rules {
                    percent: Some(50),
                    ..*rules
                };
                let first = |rules| heaps.places(asked, rules).first().copied();
                first(&half).is_some_and(|place| !place.away) && first(&half) == first(rules)
            });
        let (at, mut heaps) = recent.unwrap_or_else(|| (Instant::now(), self.look()));
        let places = heaps.places(asked, rules);
        let before = heaps.clone();
        if let Some(place) = places.first() {
            let heap = heaps.kinds[place.kind].1;
            heaps.heaps[heap].used += asked.bytes;
        }
        *seen = Some((at, heaps));
        (places, before)
    }

    fn count(
        &self,
        inner: gpu_allocator::vulkan::Allocation,
        small: bool,
        purpose: Purpose,
        place: Place,
        heaps: &Heaps,
    ) -> Allocation {
        let made = Allocation {
            inner,
            small,
            purpose,
            heap: heaps.kinds[place.kind].1,
            away: place.away,
        };
        if made.away {
            MADE_AWAY.set(true);
        }
        for count in made.counts() {
            count.fetch_add(made.size(), Ordering::Relaxed);
        }
        made
    }

    pub(super) fn free(&self, allocation: Allocation) -> gpu_allocator::Result<()> {
        for count in allocation.counts() {
            count.fetch_sub(allocation.size(), Ordering::Relaxed);
        }
        self.of(allocation.small).lock().free(allocation.inner)
    }

    pub(super) fn generate_report(&self) -> gpu_allocator::AllocatorReport {
        let mut all = self.inner.lock().generate_report();
        let small = self.small.lock().generate_report();
        let before = all.allocations.len();
        all.allocations.extend(small.allocations);
        all.blocks.extend(small.blocks.into_iter().map(|mut block| {
            block.allocations.start += before;
            block.allocations.end += before;
            block
        }));
        all.total_allocated_bytes += small.total_allocated_bytes;
        all.total_capacity_bytes += small.total_capacity_bytes;
        all
    }
}

/// `Ok` where the driver only had no memory: there may be some elsewhere. gpu-allocator takes
/// just one of its ways to say so for that, and wgpu all others for a lost device.
fn only_refused(
    error: AllocationError,
    name: &str,
    place: &Place,
) -> Result<(), crate::DeviceError> {
    let refused = match &error {
        AllocationError::OutOfMemory | AllocationError::FailedToMap(_) => true,
        AllocationError::Internal(why) => why.contains("vkAllocateMemory"),
        _ => false,
    };
    if refused {
        log::debug!("no memory of kind {} for {name}: {error}", place.kind);
        return Ok(());
    }
    Err(error.into())
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;

    const MIB: u64 = 1 << 20;
    const FREE: Flags = NONE;
    const HOST: Flags = SEEN;

    /// A driver's answer: the heaps (MiB, on the card), the kinds of memory, and what is used
    /// and may be used of each heap.
    fn heaps(
        is: vk::PhysicalDeviceType,
        heaps: &[(u64, bool)],
        kinds: &[(Flags, u32)],
        said: &[(u64, u64)],
    ) -> Heaps {
        let mut base = vk::PhysicalDeviceMemoryProperties {
            memory_heap_count: heaps.len() as u32,
            memory_type_count: kinds.len() as u32,
            ..Default::default()
        };
        for (i, &(size, local)) in heaps.iter().enumerate() {
            base.memory_heaps[i].size = size * MIB;
            if local {
                base.memory_heaps[i].flags = vk::MemoryHeapFlags::DEVICE_LOCAL;
            }
        }
        for (i, &(property_flags, heap_index)) in kinds.iter().enumerate() {
            base.memory_types[i] = vk::MemoryType {
                property_flags,
                heap_index,
            };
        }
        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        for (i, &(used, may)) in said.iter().enumerate() {
            budget.heap_usage[i] = used * MIB;
            budget.heap_budget[i] = may * MIB;
        }
        Heaps::new(&base, Some(&budget), is, |_| 0)
    }

    const CARD: vk::PhysicalDeviceType = vk::PhysicalDeviceType::DISCRETE_GPU;
    const IN_PROCESSOR: vk::PhysicalDeviceType = vk::PhysicalDeviceType::INTEGRATED_GPU;

    /// NVIDIA's driver, a card of 8 GB with a window of 256 MiB: kinds 1 (the card), 2 and 3 (the
    /// computer's), 4 (the window).
    fn nvidia(said: &[(u64, u64); 3]) -> Heaps {
        let kinds = [
            (FREE, 1),
            (LOCAL, 0),
            (HOST, 1),
            (CACHED, 1),
            (SEEN_LOCAL, 2),
        ];
        heaps(
            CARD,
            &[(8192, true), (12000, false), (256, true)],
            &kinds,
            said,
        )
    }

    /// Mesa's for AMD: the window (kind 3) is a part of the card (kind 0). Kinds 2 and 5 are the
    /// computer's.
    fn amd(said: &[(u64, u64); 3]) -> Heaps {
        let kinds = [
            (LOCAL, 0),
            (LOCAL, 0),
            (HOST, 1),
            (SEEN_LOCAL, 2),
            (SEEN_LOCAL, 2),
            (CACHED, 1),
            (CACHED, 1),
        ];
        heaps(
            CARD,
            &[(7936, true), (12000, false), (256, true)],
            &kinds,
            said,
        )
    }

    const RULES: Rules = Rules {
        percent: Some(95),
        host_block: 64 * MIB,
        device_block: 128 * MIB,
        lent: 0,
        pretends: false,
    };

    /// The kinds of memory tried for `mib` of a buffer (or a texture), and which are away.
    fn tried(
        heaps: &Heaps,
        rules: &Rules,
        purpose: Purpose,
        mib: u64,
        buffer: bool,
    ) -> Vec<(usize, bool)> {
        let bytes = mib * MIB;
        let asked = Asked {
            purpose,
            bytes,
            // (Mesa leaves the ones for short addresses out; NVIDIA has textures in 0 and 1.)
            kinds: match (heaps.kinds.len(), buffer) {
                (7, _) => 0b101101,
                (5, false) => 0b11,
                _ => u32::MAX,
            },
            small: buffer && bytes <= SMALL_BUFFER,
        };
        let places = heaps.places(&asked, rules);
        places
            .iter()
            .map(|place| (place.kind, place.away))
            .collect()
    }

    fn first(heaps: &Heaps, purpose: Purpose, mib: u64) -> Option<usize> {
        let places = tried(heaps, &RULES, purpose, mib, true);
        places.first().map(|place| place.0)
    }

    #[test]
    fn buffers_are_told_apart_by_who_uses_them() {
        use wgt::BufferUses as Uses;
        let of = Purpose::of;
        assert_eq!(of(Uses::MAP_WRITE | Uses::COPY_SRC), Purpose::Upload);
        // (What is not mapped at once is cleared with a copy.)
        let cleared = Uses::MAP_WRITE | Uses::COPY_SRC | Uses::COPY_DST;
        assert_eq!(of(cleared), Purpose::Upload);
        assert_eq!(of(Uses::MAP_WRITE | Uses::UNIFORM), Purpose::Shared);
        assert_eq!(of(Uses::MAP_READ | Uses::COPY_DST), Purpose::ReadBack);
        assert_eq!(of(Uses::UNIFORM | Uses::COPY_DST), Purpose::Gpu);
    }

    /// The blocker: other programs have the window, or a picture is larger than it.
    #[test]
    fn a_full_window_is_no_full_card() {
        let free = [(0, 8192), (0, 12000), (0, 256)];
        let taken = [(100, 7000), (100, 11000), (0, 16)];
        // Mesa's for AMD says 0 where others have all of a heap.
        let full = [(100, 7000), (100, 11000), (0, 0)];
        for said in [free, taken, full] {
            let (nvidia, amd) = (nvidia(&said), amd(&said));
            for mib in [1, 60, 254, 900] {
                assert_eq!(first(&nvidia, Purpose::Upload, mib), Some(2));
                assert_eq!(first(&amd, Purpose::Upload, mib), Some(2));
                assert_eq!(first(&nvidia, Purpose::ReadBack, mib), Some(3));
                assert_eq!(first(&amd, Purpose::ReadBack, mib), Some(5));
                assert_eq!(first(&nvidia, Purpose::Gpu, mib), Some(1));
                assert_eq!(first(&amd, Purpose::Gpu, mib), Some(0));
            }
        }
        // What the GPU reads where the processor writes it is in the window while that has room.
        assert_eq!(first(&nvidia(&free), Purpose::Shared, 1), Some(4));
        assert_eq!(first(&nvidia(&free), Purpose::Shared, 250), Some(2));
        assert_eq!(first(&nvidia(&taken), Purpose::Shared, 1), Some(2));
        assert_eq!(first(&amd(&full), Purpose::Shared, 1), Some(2));
    }

    #[test]
    fn what_does_not_fit_is_refused_but_for_small_buffers() {
        let full = nvidia(&[(7500, 8000), (0, 12000), (0, 256)]);
        let texture = |mib| tried(&full, &RULES, Purpose::Gpu, mib, false);
        assert_eq!(texture(400), []);
        // It may fit into a block there is.
        assert_eq!(texture(20), [(1, false)]);
        let fuller = nvidia(&[(7990, 8000), (0, 12000), (0, 0)]);
        assert_eq!(tried(&fuller, &RULES, Purpose::Gpu, 20, false), []);
        assert_eq!(tried(&fuller, &RULES, Purpose::Gpu, 20, true), []);
        // The driver says whether there is room for it, on the card or in the computer.
        let small = tried(&fuller, &RULES, Purpose::Gpu, 1, true);
        assert_eq!(
            small,
            [(1, false), (4, false), (0, true), (2, true), (3, true)]
        );
        // The computer has none left: the window.
        let no_ram = nvidia(&[(100, 8000), (11900, 12000), (0, 256)]);
        assert_eq!(first(&no_ram, Purpose::Upload, 40), Some(4));
        assert_eq!(tried(&no_ram, &RULES, Purpose::Upload, 400, true), []);
        // Nobody asked for a limit.
        let rules = Rules {
            percent: None,
            ..RULES
        };
        assert_eq!(
            tried(&fuller, &rules, Purpose::Gpu, 400, false),
            [(1, false)]
        );
    }

    /// Where the kernel moves others' memory away BAE takes some of the card however full it is,
    /// and not more: what goes beyond that is in the computer's.
    #[test]
    fn a_card_whose_kernel_makes_room_is_never_full() {
        let rules = Rules {
            lent: 9999 * MIB,
            ..RULES
        };
        let texture = |heaps: &Heaps| {
            let places = tried(heaps, &rules, Purpose::Gpu, 60, false);
            places.first().copied()
        };
        let full = [(160, 160), (400, 12000), (0, 0)];
        let mut card = amd(&full);
        assert_eq!(texture(&card), Some((2, true)));
        card.make_room(AMD);
        assert_eq!(texture(&card), Some((0, false)));
        let mib = |bytes: u64| bytes >> 20;
        let memory = card.card(AMD);
        assert_eq!((mib(memory.budget), mib(memory.least)), (160, 1024 + 64));
        // It has that much, beside the window and in it.
        let mut card = amd(&[(960, 960), (400, 12000), (64, 64)]);
        card.make_room(AMD);
        assert_eq!(texture(&card), Some((2, true)));
        // NVIDIA's refuses.
        let mut card = nvidia(&full);
        card.make_room(0x10de);
        assert_eq!(texture(&card), Some((0, true)));
        // A smaller card is said to have no more than it has.
        let mut card = amd(&[(0, 7936), (0, 12000), (0, 256)]);
        card.make_room(AMD);
        card.pretend(200 * MIB, 0);
        assert_eq!(mib(card.heaps[0].least), 200);
    }

    /// The last 256 MiB of a card are in its window.
    #[test]
    fn a_window_that_is_part_of_the_card_is_used_too() {
        let amd = amd(&[(7500, 7936), (0, 12000), (0, 256)]);
        let texture = |mib| tried(&amd, &RULES, Purpose::Gpu, mib, false);
        assert_eq!(texture(20), [(3, false), (0, false)]);
        assert_eq!(texture(200), [(3, false)]);
        assert_eq!(texture(300), []);
    }

    /// Of a small card what finds no room goes to the computer's memory, as far as that is lent.
    #[test]
    fn what_is_lent_is_used_when_the_card_is_full() {
        let full = nvidia(&[(1700, 1760), (3000, 12000), (0, 256)]);
        let lent = |mib| Rules {
            lent: mib * MIB,
            ..RULES
        };
        let texture = |rules: &Rules| tried(&full, rules, Purpose::Gpu, 200, false);
        assert_eq!(texture(&RULES), []);
        assert_eq!(texture(&lent(200)), [(0, true)]);
        assert_eq!(texture(&lent(199)), []);
        // A fifth of the computer's stays for what the processor writes.
        assert_eq!(
            tried(&full, &lent(9999), Purpose::Gpu, 6500, false),
            [(0, true)]
        );
        assert_eq!(tried(&full, &lent(9999), Purpose::Gpu, 6700, false), []);
        // What fits is on the card.
        let free = nvidia(&[(100, 1760), (3000, 12000), (0, 256)]);
        assert_eq!(
            tried(&free, &lent(999), Purpose::Gpu, 200, false),
            [(1, false), (0, true)]
        );
    }

    /// Graphics in the processor: nothing changes for Intel's one heap, and all of AMD's two is
    /// used.
    #[test]
    fn graphics_in_the_processor_have_the_computers_memory() {
        let kinds = [(LOCAL, 0), (both(CACHED, LOCAL), 0)];
        let intel = |used, may| heaps(IN_PROCESSOR, &[(12000, true)], &kinds, &[(used, may)]);
        let free = intel(100, 9000);
        assert_eq!(first(&free, Purpose::Upload, 900), Some(1));
        assert_eq!(first(&free, Purpose::ReadBack, 900), Some(1));
        assert_eq!(first(&free, Purpose::Gpu, 900), Some(0));
        assert_eq!(
            tried(&intel(8000, 8100), &RULES, Purpose::Gpu, 900, false),
            []
        );

        let kinds = [
            (LOCAL, 1),
            (LOCAL, 1),
            (HOST, 0),
            (SEEN_LOCAL, 1),
            (SEEN_LOCAL, 1),
            (CACHED, 0),
            (CACHED, 0),
        ];
        let sizes = [(4000, false), (8000, true)];
        let amd = heaps(IN_PROCESSOR, &sizes, &kinds, &[(0, 4000), (7900, 8000)]);
        assert_eq!(
            tried(&amd, &RULES, Purpose::Gpu, 900, false),
            [(2, false), (5, false)]
        );
        assert_eq!(amd.card(0x1002).total, 12000 * MIB);
    }

    #[test]
    fn a_driver_that_does_not_tell_refuses_by_itself() {
        let silent = nvidia(&[(0, 0); 3]);
        assert_eq!(silent.heaps[0].budget, 8192 * MIB);
        assert_eq!(first(&silent, Purpose::Upload, 900), Some(2));
        assert_eq!(
            tried(&silent, &RULES, Purpose::Gpu, 900, false),
            [(1, false)]
        );
        assert_eq!(first(&silent, Purpose::Shared, 1), Some(4));
    }

    /// Mesa's drawing with the processor, which counts the whole computer (until 25.2), or says
    /// what is free (later).
    #[test]
    fn drawing_with_the_processor_goes_by_the_free_memory() {
        let kinds = [(both(CACHED, LOCAL), 0)];
        let cpu = |used, may| {
            heaps(
                vk::PhysicalDeviceType::CPU,
                &[(16000, true)],
                &kinds,
                &[(used, may)],
            )
        };
        for said in [cpu(10000, 16000), cpu(5000, 6000)] {
            assert_eq!(said.heaps[0].budget, 6000 * MIB);
            assert_eq!(said.heaps[0].used, 0);
            assert_eq!(
                tried(&said, &RULES, Purpose::Gpu, 5600, false),
                [(0, false)]
            );
            assert_eq!(tried(&said, &RULES, Purpose::Gpu, 5800, false), []);
        }
    }

    /// Tests of a small card without one: the same memory stands for the computer's.
    #[test]
    fn a_small_card_can_be_tried_without_one() {
        let kinds = [(both(CACHED, LOCAL), 0)];
        let is = vk::PhysicalDeviceType::CPU;
        let mut heaps = heaps(is, &[(16000, true)], &kinds, &[(3000, 16000)]);
        heaps.pretend(120 * MIB, 64 * MIB);
        let rules = |lent| Rules {
            device_block: 32 * MIB,
            host_block: 16 * MIB,
            lent: lent * MIB,
            pretends: true,
            ..RULES
        };
        let texture = |lent, mib| tried(&heaps, &rules(lent), Purpose::Gpu, mib, false);
        assert_eq!(texture(500, 32), [(0, false), (0, true)]);
        assert_eq!(texture(500, 64), [(0, true)]);
        assert_eq!(texture(0, 64), []);
        // What the processor writes is not on a card.
        let upload = tried(&heaps, &rules(0), Purpose::Upload, 900, true);
        assert_eq!(upload, [(0, false)]);
    }

    #[test]
    fn a_card_has_its_memory_once() {
        let said = [(500, 7000), (200, 12000), (10, 200)];
        const NVIDIA: u32 = 0x10de;
        let card = nvidia(&said).card(NVIDIA);
        let mib = |total: u64, used: u64, budget: u64| CardMemory {
            total: total * MIB,
            used: used * MIB,
            budget: budget * MIB,
            least: 0,
        };
        assert_eq!(card, mib(8192, 500, 7000));
        assert_eq!(amd(&said).card(0x1002), mib(8192, 510, 7200));
        // With Resizable BAR it is one heap, and not always the first.
        let kinds = [(LOCAL, 1), (HOST, 0), (SEEN_LOCAL, 1), (CACHED, 0)];
        let sizes = [(12000, false), (16384, true)];
        let whole = heaps(CARD, &sizes, &kinds, &[(200, 12000), (500, 15000)]);
        assert_eq!(whole.card(0x1002), mib(16384, 500, 15000));
        assert_eq!(first(&whole, Purpose::Upload, 900), Some(1));
        assert_eq!(first(&whole, Purpose::Shared, 900), Some(2));
    }
}

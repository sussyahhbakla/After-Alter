//! What the graphics memory is taken for, for the log, and a card with less of it than
//! there is.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::level::Kind;

/// Where the system's textures and buffers get their memory.
#[cfg(windows)]
use wgpu_hal::dx12 as driver;
#[cfg(target_os = "linux")]
use wgpu_hal::vulkan as driver;

/// Environment variable: BAE takes the graphics card to have so many MiB of memory, of
/// which other programs have none (never more than there is). To see how it gets on with
/// a small one.
pub const MEMORY_ENV: &str = "BAE_GPU_MEMORY";

/// The target of the log's lines about graphics memory: `BAE_LOG=info,bae::gpu_memory=debug`.
pub const MEMORY_LOG: &str = "bae::gpu_memory";

/// The card [`MEMORY_ENV`] asks for, in bytes.
pub fn pretended_card() -> Option<u64> {
    static SET: OnceLock<Option<u64>> = OnceLock::new();
    *SET.get_or_init(|| {
        let mib: u64 = std::env::var(MEMORY_ENV).ok()?.trim().parse().ok()?;
        mib.checked_mul(1 << 20).filter(|bytes| *bytes > 0)
    })
}

/// What Windows would let a program have of [`pretended_card`]: it keeps about a seventh of
/// a small card (1.7 GB are left of an MX150's 1.96).
pub fn pretended_budget() -> Option<u64> {
    pretended_card().map(|card| card / 100 * 86)
}

/// A graphics card with less memory of its own than this is small: those sold with 2 or 3 GB.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
const SMALL_CARD: u64 = 7 << 29;

static IS_SMALL: AtomicBool = AtomicBool::new(false);

/// Whether BAE draws on a small graphics card (Windows, and Linux with [`LEND_ENV`]). All that
/// BAE does otherwise there asks this first: memory in small blocks from the first texture on,
/// all of the card counted, caches in proportion, and the computer's memory lent to it. On every
/// other card nothing of that happens.
pub fn small_card() -> bool {
    IS_SMALL.load(Ordering::Relaxed)
}

/// Environment variable (Linux): `1` lets what finds no room on the graphics card go to the
/// computer's memory, and has BAE treat a small card as it does on Windows. Without it a frame
/// the card has no room for fails, and the error says who has the card's memory: nobody has
/// seen the other way on a real card of Linux yet.
#[cfg(target_os = "linux")]
pub const LEND_ENV: &str = "BAE_GPU_LEND";

/// Whether the computer's memory helps a graphics card out here at all.
#[cfg(any(windows, target_os = "linux"))]
fn may_lend() -> bool {
    #[cfg(windows)]
    return true;
    #[cfg(target_os = "linux")]
    std::env::var(LEND_ENV).is_ok_and(|value| value.trim() == "1")
}

/// It is a card with memory of its own, on Linux with [`LEND_ENV`].
static IS_CARD: AtomicBool = AtomicBool::new(false);

/// Whether what finds no room on the graphics card may go to the computer's memory
/// ([`OnlyOnTheCard`]): on a [`small_card`], and on Linux with [`LEND_ENV`] on every other, too.
/// There a large one can be as full: Windows takes memory of programs in the back away for the
/// one in front, NVIDIA's driver refuses what does not fit beside them.
pub fn lends() -> bool {
    small_card() || IS_CARD.load(Ordering::Relaxed)
}

/// The card BAE draws on.
#[cfg(target_os = "linux")]
static CARD: parking_lot::RwLock<Option<wgpu::Adapter>> = parking_lot::RwLock::new(None);

/// What the card BAE draws on has of memory and how much of it is in use, now, as Vulkan says it;
/// of graphics without any of their own, what they may have of the computer's. `None` before
/// there is a device. Takes some microseconds.
#[cfg(target_os = "linux")]
pub fn card_memory() -> Option<wgpu_hal::vulkan::CardMemory> {
    let card = CARD.read().clone()?;
    // SAFETY: only asks the adapter, which `card` keeps alive, for its numbers.
    let card = unsafe { card.as_hal::<wgpu::hal::api::Vulkan>() }?;
    Some(card.card_memory()).filter(|memory| memory.total > 0)
}

/// Where that card is plugged in, as the system's files have it: `0000:01:00.0`.
#[cfg(target_os = "linux")]
pub fn card_address() -> Option<String> {
    let card = CARD.read().clone()?;
    Some(card.get_info().device_pci_bus_id).filter(|address| !address.is_empty())
}

/// Before the device is made on `adapter`: what kind of computer that is ([`crate::level`]).
pub(crate) fn begin(adapter: &wgpu::Adapter, software: bool) {
    use crate::level::{Machine, on};
    let integrated = adapter.get_info().device_type == wgpu::DeviceType::IntegratedGpu;
    let kind = kind_of(software, integrated, own_memory(adapter));
    #[cfg(any(windows, target_os = "linux"))]
    if is_small(kind) && may_lend() {
        be_small();
    }
    #[cfg(target_os = "linux")]
    {
        let card = matches!(kind, Kind::Card(_)) && may_lend();
        IS_CARD.store(card, Ordering::Relaxed);
        // (Until somebody looked at what the computer can spare: the window's own pictures.)
        lend(if card { 256 << 20 } else { 0 });
    }
    let ram = bae_platform::memory::total_bytes().unwrap_or(0);
    on(Machine { kind, ram });
}

/// What BAE draws on, with `own` bytes of what the system calls its own memory. Graphics in
/// the processor are that whatever they say: AMD's have 512 MB to 4 GB of the computer's
/// memory set aside, and use as much again and more of the rest.
fn kind_of(software: bool, integrated: bool, own: u64) -> Kind {
    match own {
        _ if software => Kind::Software,
        _ if cfg!(target_vendor = "apple") => Kind::Unified,
        _ if integrated => Kind::Integrated,
        0 if cfg!(windows) => Kind::Integrated,
        // The system does not tell: as if it were a usual card.
        0 => Kind::Card(8 << 30),
        card => Kind::Card(card),
    }
}

/// Whether that is a [`small_card`].
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn is_small(kind: Kind) -> bool {
    matches!(kind, Kind::Card(own) if own < SMALL_CARD)
}

/// The memory of its own a graphics card has, where the system tells; 0: none.
#[cfg(not(any(windows, target_os = "linux")))]
fn own_memory(_adapter: &wgpu::Adapter) -> u64 {
    0
}

/// The memory a graphics card has; 0: the driver does not say. (Graphics in the processor name
/// a part of the computer's.)
#[cfg(target_os = "linux")]
fn own_memory(adapter: &wgpu::Adapter) -> u64 {
    *CARD.write() = Some(adapter.clone());
    // SAFETY: only asks the adapter for its numbers.
    if let Some(card) = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() } {
        tracing::info!(memory = card.memory_in_words(), "graphics memory");
    }
    let card = card_memory().map_or(0, |memory| memory.total);
    card.min(pretended_card().unwrap_or(u64::MAX))
}

/// The memory of its own a graphics card has; 0: none.
#[cfg(windows)]
fn own_memory(adapter: &wgpu::Adapter) -> u64 {
    /// Less is set aside of the computer's memory for a GPU that has none of its own.
    const OWN: u64 = 512 << 20;
    // SAFETY: only asks the adapter, which `adapter` keeps alive, what it is.
    let desc = unsafe {
        let adapter = adapter.as_hal::<wgpu::hal::api::Dx12>();
        adapter.and_then(|adapter| adapter.raw_adapter().GetDesc().ok())
    };
    let card = desc.map_or(0, |desc| desc.DedicatedVideoMemory as u64);
    let card = card.min(pretended_card().unwrap_or(u64::MAX));
    if card < OWN { 0 } else { card }
}

/// (With large blocks BAE had 480 MB of the card as soon as its window was open, and used
/// 180.)
#[cfg(any(windows, target_os = "linux"))]
fn be_small() {
    IS_SMALL.store(true, Ordering::Relaxed);
    driver::small_memory_blocks(true);
}

/// Tests: from now on this process draws on a small card, of which it may have `card` bytes,
/// with `lent` of the computer's memory besides; software adapters, too.
#[cfg(any(windows, target_os = "linux"))]
pub fn pretend_small_card(card: u64, lent: u64) {
    be_small();
    driver::budget_at_most(card);
    FIXED.store(true, Ordering::Relaxed);
    driver::lend(lent);
}

/// What is lent is said by a test ([`pretend_small_card`]).
#[cfg(any(windows, target_os = "linux"))]
static FIXED: AtomicBool = AtomicBool::new(false);

/// A card that [`lends`] may have so many bytes of the computer's memory for what finds no room
/// on it. 0, as from the start: none.
#[cfg(any(windows, target_os = "linux"))]
pub fn lend(bytes: u64) {
    if !FIXED.load(Ordering::Relaxed) {
        driver::lend(bytes);
    }
}

/// While it lives, what this thread makes fails where the graphics card has no room for it
/// ([`crate::out_of_memory_errors`]): its maker gets by with less. Otherwise it goes to what
/// is lent of the computer's memory then, where the GPU reads and writes it over the bus.
#[derive(Debug)]
pub struct OnlyOnTheCard {
    before: bool,
    /// Of the thread it was made on.
    _here: std::marker::PhantomData<*const ()>,
}

impl OnlyOnTheCard {
    /// From now on.
    #[must_use]
    pub fn begin() -> Self {
        OnlyOnTheCard {
            before: only_on_the_card(true),
            _here: std::marker::PhantomData,
        }
    }
}

impl Drop for OnlyOnTheCard {
    fn drop(&mut self) {
        only_on_the_card(self.before);
    }
}

#[cfg(any(windows, target_os = "linux"))]
use driver::only_on_the_card;
#[cfg(any(windows, target_os = "linux"))]
pub use driver::{
    budget_at_most, in_computers_memory, made_in_computers_memory, small_memory_blocks,
};

#[cfg(not(any(windows, target_os = "linux")))]
fn only_on_the_card(_only: bool) -> bool {
    false
}

/// Bytes of the textures and buffers that are in the computer's memory because the graphics
/// card had no room for them.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn in_computers_memory() -> u64 {
    0
}

/// Whether any of what this thread made since the last call went to the computer's memory.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn made_in_computers_memory() -> bool {
    false
}

/// While `alive`, every two seconds what `device` has its memory for, by label, where the
/// log wants to know ([`MEMORY_LOG`]).
pub(crate) fn report(device: &wgpu::Device, alive: impl Fn() -> bool + Send + 'static) {
    if !tracing::enabled!(target: MEMORY_LOG, tracing::Level::DEBUG) {
        return;
    }
    let device = device.clone();
    let _ = std::thread::Builder::new()
        .name("bae-gpu-memory-log".into())
        .spawn(move || {
            while alive() {
                if let Some(report) = device.generate_allocator_report() {
                    tracing::debug!(target: MEMORY_LOG, "{}", by_label(&report));
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
}

/// Textures and buffers of one label (without its numbers) are one line; the largest first.
fn by_label(report: &wgpu::AllocatorReport) -> String {
    use std::fmt::Write as _;
    let mut labels: BTreeMap<String, (u64, usize, u64)> = BTreeMap::new();
    for one in &report.allocations {
        let label = one.name.chars().filter(|c| !c.is_ascii_digit()).collect();
        let (bytes, count, largest) = labels.entry(label).or_default();
        *bytes += one.size;
        *count += 1;
        *largest = (*largest).max(one.size);
    }
    let mut labels: Vec<_> = labels.into_iter().collect();
    labels.sort_by_key(|(_, (bytes, ..))| std::cmp::Reverse(*bytes));
    let mut text = format!(
        "{} MiB in {} textures and buffers, {} MiB asked for in {} blocks",
        report.total_allocated_bytes >> 20,
        report.allocations.len(),
        report.total_reserved_bytes >> 20,
        report.blocks.len(),
    );
    for (label, (bytes, count, largest)) in &labels {
        let mib = |bytes: u64| bytes as f64 / f64::from(1 << 20);
        let _ = write!(
            text,
            "\n  {:8.1} MiB {count:5} × up to {:6.1}  {label}",
            mib(*bytes),
            mib(*largest)
        );
    }
    text
}

#[cfg(all(test, not(target_vendor = "apple")))]
mod tests {
    use super::*;
    use crate::level::{Level, Limits, Machine};

    /// A Ryzen's graphics with 2 GB of the computer's 16 set aside, which says a little less.
    #[test]
    fn graphics_in_the_processor_are_no_small_card() {
        let gib = 1_u64 << 30;
        for own in [0, 512 << 20, 2 * gib, 4 * gib] {
            let kind = kind_of(false, true, own);
            assert_eq!(kind, Kind::Integrated);
            assert!(!is_small(kind));
        }
        let machine = |ram| Machine {
            kind: kind_of(false, true, 2 * gib),
            ram,
        };
        for ram in [16 * gib, 15 * gib + gib / 2] {
            assert_eq!(Level::of(machine(ram)), Level::Medium);
            assert!(Limits::of(Level::Medium, machine(ram)).most >= 4 * gib);
        }
        // A card of its own with as much is one.
        assert!(is_small(kind_of(false, false, 2 * gib)));
        assert!(!is_small(kind_of(false, false, 4 * gib)));
    }
}

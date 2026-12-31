//! BAE's GPU memory limit (Preferences ▸ Memory & CPU ▸ Maximum GPU Memory
//! Usage, a share of the memory the system gives the process on its GPU).
//!
//! A watcher thread ([`watch`]) compares the process's GPU memory use
//! ([`gpu_memory`]) with the limit twice a second. Over it, the caches of
//! decoded and rendered frames shrink: [`cache_scale`] halves (at most every
//! 2 s, down to 1/16) and [`epoch`] changes, which tells every cache to apply
//! its budget times the scale. The scale grows back only after the use stayed
//! well under the limit for 10 s, so caches are not emptied and refilled over
//! and over. While the scale is below 1 ([`under_pressure`]), media libraries
//! close idle movie decoders and open no extra ones.
//!
//! Where the GPU's memory is the system's (a Mac, graphics in the processor on Linux),
//! the system may have nothing left
//! before BAE is over its limit. Then BAE gives way in steps, and takes them back as soon
//! as there is some again: what is only kept for later goes ([`tight`]), exports have
//! fewer frames under way ([`still_tight`]), and only then the caches shrink.
//!
//! A graphics card's own memory is every program's. Windows' budget for BAE does not say
//! what the others leave of it, so the limit goes by that, too ([`room_on_card`]). On Linux
//! the budget is what they leave.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use bae_platform::memory::{self as system, Pressure};

/// GPU memory as the platform reports it for this process, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuMemory {
    /// In use by this process (textures, buffers, decoder surfaces).
    pub used: u64,
    /// What the system lets it use before it starts moving memory out of
    /// the GPU (and everything slows down).
    pub budget: u64,
    /// The graphics card's own memory (Windows: dedicated video memory;
    /// macOS, memory shared with the CPU: the budget; Linux: Vulkan's heaps).
    pub total: u64,
    /// Where the GPU shares the system's memory (macOS; on Linux graphics in the
    /// processor, and drawing without a card): what else this
    /// process has of it. `None`: a graphics card's own memory.
    pub beside: Option<u64>,
}

impl GpuMemory {
    /// [`max_percent`] of the budget, and where that is the system's memory no
    /// more than Preferences leave BAE of it ([`set_ram_for_bae`]) with
    /// everything else BAE has there.
    pub fn limit(&self) -> u64 {
        self.share_now(max_percent())
    }

    /// [`Self::limit`] whatever the performance level says: what the card and others leave.
    fn limit_of_card(&self) -> u64 {
        let room = ROOM_ON_CARD.load(Ordering::Relaxed);
        self.limit_with(max_percent(), room, bae_gpu::small_card())
    }

    /// [`Self::limit`] with another [`max_percent`].
    pub fn share_now(&self, percent: u32) -> u64 {
        let room = ROOM_ON_CARD.load(Ordering::Relaxed);
        let limit = self.limit_with(percent, room, bae_gpu::small_card());
        limit.min(most_of_the_level())
    }

    /// [`Self::share_now`] with `room` on a graphics card ([`room_on_card`]); 0: not known.
    /// `small`: [`bae_gpu::small_card`].
    fn limit_with(&self, percent: u32, room: u64, small: bool) -> u64 {
        let limit = self.share(percent, small);
        // (What else BAE has is of the same memory on a Mac, and beside it otherwise.)
        let limit = match MOST.load(Ordering::Relaxed) {
            0 => limit,
            most => most
                .saturating_sub(self.beside.unwrap_or_default())
                .clamp(LEAST_ASKED_FOR.min(limit), limit),
        };
        match self.beside {
            None if room == 0 => limit,
            None => limit.min(room),
            Some(other) => ram_for_bae()
                .saturating_sub(other)
                .clamp(LEAST_SHARED.min(limit), limit),
        }
    }
}

impl GpuMemory {
    /// `percent` of what the system lets BAE have; of a small card, of all of it: Windows
    /// keeps a seventh of those itself, and less than BAE could have was left of the rest.
    /// (A little stays below what the system gives, for what is made between two looks.)
    fn share(&self, percent: u32, small: bool) -> u64 {
        let percent = u64::from(percent);
        match small {
            true => (self.total / 100 * percent).min(self.budget / 100 * 92),
            false => self.budget / 100 * percent,
        }
    }
}

/// No more than this whatever the card has ([`bae_gpu::level::Limits::most`]). (A test's
/// device may be of any level.)
fn most_of_the_level() -> u64 {
    match cfg!(test) {
        true => u64::MAX,
        false => bae_gpu::level::now().most,
    }
}

/// A graphics card's own memory, as Windows' counters have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct OnTheCard {
    pub total: u64,
    /// What all programs together leave of it.
    pub free: u64,
    /// What BAE asked for there and Windows has moved into the computer's memory.
    pub away: u64,
}

/// [`room_on_card`] at the watcher's last look; 0: not known.
static ROOM_ON_CARD: AtomicU64 = AtomicU64::new(0);

/// What BAE may take of a graphics card of which it asked for `used` bytes, for all of
/// that to stay on the card: a fifth of the card stays free. Windows starts to move memory
/// out long before a card is full: on one of 24 GB of which other programs had 12, it left
/// BAE 8.4 and moved up to 3 more away, with 3.5 still free. What is away the GPU reads
/// over the bus, a hundred times slower, and the whole computer waits for it: an export of
/// 14 s stood still for minutes. With 4.5 GB free it all came back by itself.
#[cfg_attr(not(windows), allow(dead_code))]
fn room_on_card(used: u64, card: OnTheCard) -> u64 {
    room_beside(used, card, card.total / 5)
}

/// [`room_on_card`] of a small one ([`bae_gpu::small_card`]). Nothing is moved for programs
/// that are not there: in a laptop whose screen is on the processor's own graphics nobody
/// else has any of it. Half of what others have stays free, for them to grow.
#[cfg_attr(not(windows), allow(dead_code))]
fn room_on_small_card(used: u64, card: OnTheCard) -> u64 {
    let others = card
        .total
        .saturating_sub(card.free + used.saturating_sub(card.away));
    room_beside(used, card, (others / 2 + (64 << 20)).min(card.total / 5))
}

/// What BAE has on `card` and what is free there, but for `kept`.
#[cfg_attr(not(windows), allow(dead_code))]
fn room_beside(used: u64, card: OnTheCard, kept: u64) -> u64 {
    let here = used.saturating_sub(card.away);
    (here + card.free).saturating_sub(kept).max(LEAST_ON_CARD)
}

/// What BAE takes of a graphics card however little others leave: a frame has to be drawn.
#[cfg_attr(not(windows), allow(dead_code))]
const LEAST_ON_CARD: u64 = 1 << 30;

/// What plug-ins' processes want free of the graphics card, and when they last said so.
static WANTED: parking_lot::Mutex<Option<(Instant, u64)>> = parking_lot::Mutex::new(None);

/// How long BAE keeps less for them after that.
#[cfg_attr(not(windows), allow(dead_code))]
const WANTED_FOR: Duration = Duration::from_secs(30);

/// A plug-in could draw several frames at once with `bytes` of the graphics card free for
/// another process of its. BAE makes that room by keeping fewer pictures it only might need
/// again, where that is enough: one more process brings more than they do.
pub fn leave_on_card(bytes: u64) {
    *WANTED.lock() = Some((Instant::now(), bytes));
}

#[cfg_attr(not(windows), allow(dead_code))]
fn wanted_on_card() -> u64 {
    let wanted = *WANTED.lock();
    let wanted = wanted.filter(|(at, _)| at.elapsed() < WANTED_FOR);
    wanted.map_or(0, |(_, bytes)| bytes)
}

/// Of the `room` BAE has on a card of `total` bytes, of which a fifth stays free
/// ([`room_on_card`]), what it has with `wanted` free. All of it where others leave so
/// little that BAE could not make that room.
#[cfg_attr(not(windows), allow(dead_code))]
fn room_with_plug_ins(wanted: u64, room: u64, total: u64) -> u64 {
    let less = room.saturating_sub(wanted.saturating_sub(total / 5));
    if less < LEAST_ON_CARD { room } else { less }
}

/// In how many of the watcher's looks in a row Windows had memory of BAE's moved away.
static AWAY: AtomicU32 = AtomicU32::new(0);

/// Windows moved memory of BAE's out of the graphics card, and leaves it there: it does so
/// also when there is room on the card again. All that is drawn with it is drawn a hundred
/// times slower. What BAE asks for anew is on the card, so nothing is kept from one frame
/// to the next, and only one is under way.
pub fn moved_away() -> bool {
    AWAY.load(Ordering::Relaxed) >= 2
}

/// What a card that is full ([`bae_gpu::lends`]) may have of the computer's memory, of which
/// it holds `held` bytes and `free` are free: what decoders leave free, too, stays so, and
/// half of all. Beyond that a
/// frame fails, before the computer has none left for anything.
#[cfg_attr(not(windows), allow(dead_code))]
fn to_lend(held: u64, free: Option<u64>, installed: Option<u64>) -> u64 {
    let (Some(free), Some(all)) = (free, installed) else {
        return 0;
    };
    (held + free)
        .saturating_sub(decoder_reserve(Some(all)))
        .min(all / 2)
}

/// So much of what BAE draws with is in the computer's memory, for want of room on the card,
/// that only one frame is under way: each has its own there, and three of 8K had 8 GB.
pub fn borrows_much() -> bool {
    bae_gpu::in_computers_memory() > 256 << 20
}

/// Whether graphics memory is asked for in small blocks ([`bae_gpu::small_memory_blocks`]):
/// where BAE may have a fifth of the card or less, until it may have two fifths again, or
/// less than [`MADE_FOR`], until it is a quarter more. In
/// large ones an export of 4K60 held 2.9 GB for the 1.5 it used, one with plug-ins 2.7 for
/// 1.1 on a card of 12 GB others had half of, and a block Windows had
/// moved out of the card stayed in use there. `now`: they are small already.
#[cfg_attr(not(windows), allow(dead_code))]
fn small_blocks(now: bool, room: u64, total: u64) -> bool {
    match now {
        true => room <= (total / 5 * 2).max(MADE_FOR / 4 * 5),
        false => room <= (total / 5).max(MADE_FOR),
    }
}

/// Of `asked` frames under way at once, how many BAE has room for on a graphics card, with
/// `now` of them and `drawn` since it started. A frame of a project with plug-ins has half a
/// GB to work in, and what goes over the limit is only given back seconds later: where
/// others leave BAE less than [`MADE_FOR`] it begins with one, and the next one comes when
/// that one is seen to leave half as much again.
pub fn frames_with_room(asked: usize, now: usize, drawn: u64) -> usize {
    if asked < 2 || ROOM_ON_CARD.load(Ordering::Relaxed) == 0 {
        return asked;
    }
    let card = lately().filter(|memory| memory.beside.is_none() && memory.budget > 0);
    card.map_or(asked, |card| {
        frames_within(asked, now, drawn, card.used, card.limit_of_card())
    })
}

fn frames_within(asked: usize, now: usize, drawn: u64, used: u64, limit: u64) -> usize {
    let fits = match now > 1 {
        true => used <= limit,
        false => drawn > 1 && used + used / 2 <= limit,
    };
    if limit >= MADE_FOR || fits { asked } else { 1 }
}

/// Looks what other programs leave of the graphics card: once it is known which one BAE
/// draws on, before it takes any of it, and from then on again and again ([`watch`]). Takes
/// some milliseconds.
pub(crate) fn look_at_the_card() {
    #[cfg(any(windows, target_os = "linux"))]
    {
        let used = gpu_memory().map_or(0, |memory| memory.used);
        #[cfg(windows)]
        let mut card = crate::media_foundation::on_the_card();
        #[cfg(target_os = "linux")]
        let mut card = crate::linux_memory::on_the_card();
        if let (Some(card), Some(total)) = (&mut card, bae_gpu::pretended_card()) {
            card.free = card.free.min(total.saturating_sub(used));
            card.total = card.total.min(total);
        }
        let room = card.map_or(0, |card| {
            let away = card.away >= 256 << 20;
            let looks = if away {
                AWAY.load(Ordering::Relaxed) + 1
            } else {
                0
            };
            AWAY.store(looks, Ordering::Relaxed);
            if away {
                tracing::debug!(
                    used_mib = used >> 20,
                    away_mib = card.away >> 20,
                    free_mib = card.free >> 20,
                    "Windows moved GPU memory of BAE into the computer's"
                );
            }
            let room = match bae_gpu::small_card() {
                true => room_on_small_card(used, card),
                false => room_on_card(used, card),
            };
            room_with_plug_ins(wanted_on_card(), room, card.total)
        });
        if card.is_none() {
            AWAY.store(0, Ordering::Relaxed);
        }
        ROOM_ON_CARD.store(room, Ordering::Relaxed);
        if bae_gpu::lends() {
            let held = bae_gpu::in_computers_memory();
            bae_gpu::lend(to_lend(
                held,
                system::available_bytes(),
                system::total_bytes(),
            ));
        }
        if bae_gpu::small_card() {
            if let Some(memory) = gpu_memory() {
                fit_caches(memory.limit());
            }
            // (Its blocks are small from the start.)
            return;
        }
        // (Others have the most of a larger one: its caches are in proportion, too.)
        if room > 0
            && let Some(memory) = gpu_memory()
        {
            fit_caches(memory.limit_of_card());
        }
        static SMALL: AtomicBool = AtomicBool::new(false);
        let was = SMALL.load(Ordering::Relaxed);
        let small = card.is_some_and(|card| small_blocks(was, room, card.total));
        if small != was {
            SMALL.store(small, Ordering::Relaxed);
            bae_gpu::small_memory_blocks(small);
            tracing::debug!(small, room_mib = room >> 20, "blocks of GPU memory");
        }
    }
}

/// Other programs have so much of the graphics card that BAE takes less than it would.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crowded {
    /// The card's own memory, and what other programs have of it, in bytes.
    pub total: u64,
    pub others: u64,
    /// The program that has most of that, by name.
    pub most: Option<(String, u64)>,
}

impl Crowded {
    /// Who has how much, in words.
    pub fn who(&self) -> String {
        let gb = |bytes: u64| format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64);
        let most = self.most.as_ref();
        let most = most.map_or_else(String::new, |(name, bytes)| {
            format!(", {name} the most ({})", gb(*bytes))
        });
        format!(
            "other programs have {} of the graphics card's {} of memory{most}",
            gb(self.others),
            gb(self.total)
        )
    }
}

impl std::fmt::Display for Crowded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}; BAE takes less for now and is slower", self.who())
    }
}

/// Who has how much of a graphics card's own memory, in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shares {
    /// BAE itself: its pictures, what it keeps for later and the movie decoders.
    pub bae: u64,
    /// The processes plug-ins draw in.
    pub plugins: u64,
    /// All other programs, and the one with the most, by name.
    pub others: u64,
    pub most: Option<(String, u64)>,
    pub free: u64,
}

/// [`Shares`] now; `plugins` are the processes of BAE's plug-ins. `None` where the GPU
/// uses the system's memory, or the system does not tell. Goes through all processes: tens
/// of milliseconds.
pub fn shares(plugins: &[u32]) -> Option<Shares> {
    // (What graphics in the processor have set aside is the least of what they use.)
    let machine = bae_gpu::level::machine();
    if machine.is_some_and(|machine| machine.kind == bae_gpu::level::Kind::Integrated) {
        return None;
    }
    let memory = gpu_memory().filter(|memory| memory.beside.is_none())?;
    let (users, used) = (users_of_the_card(), used_of_the_card()?);
    let name = bae_platform::process::program_name;
    Some(shares_of(
        memory,
        &users,
        used,
        (std::process::id(), plugins),
        name,
    ))
}

/// [`system::graphics_card_users`], on Linux those of the card BAE draws on.
fn users_of_the_card() -> Vec<(u32, u64)> {
    #[cfg(target_os = "linux")]
    return system::graphics_card_users_at(bae_gpu::card_address().as_deref());
    #[cfg(not(target_os = "linux"))]
    system::graphics_card_users()
}

/// What all programs together have of the card.
fn used_of_the_card() -> Option<u64> {
    #[cfg(target_os = "linux")]
    return crate::linux_memory::on_the_card().map(|card| card.total.saturating_sub(card.free));
    #[cfg(not(target_os = "linux"))]
    system::graphics_card_used()
}

/// What they leave of it.
fn free_on_the_card() -> Option<u64> {
    #[cfg(windows)]
    return crate::media_foundation::free_on_the_card();
    #[cfg(target_os = "linux")]
    return crate::linux_memory::free_on_the_card();
    #[cfg(not(any(windows, target_os = "linux")))]
    None
}

fn shares_of(
    memory: GpuMemory,
    users: &[(u32, u64)],
    used: u64,
    (bae, plugins): (u32, &[u32]),
    name: impl Fn(u32) -> Option<String>,
) -> Shares {
    // (A counter of a program can be nonsense: more than there is.)
    let users = || users.iter().filter(|user| user.1 <= memory.total);
    let own = users().find(|user| user.0 == bae);
    let own = own.map_or(memory.used, |user| user.1);
    let of_plugins = users().filter(|user| plugins.contains(&user.0));
    let of_plugins: u64 = of_plugins.map(|user| user.1).sum();
    let mut others = users().filter(|user| user.0 != bae && !plugins.contains(&user.0));
    Shares {
        bae: own,
        plugins: of_plugins,
        others: used.saturating_sub(own + of_plugins),
        most: others.find_map(|&(pid, bytes)| Some((name(pid)?, bytes))),
        free: memory.total.saturating_sub(used),
    }
}

static CROWDED: parking_lot::Mutex<Option<Crowded>> = parking_lot::Mutex::new(None);

/// Whether the user should hear that other programs have the graphics card: once per run,
/// when BAE first had to give memory back for them.
pub fn take_crowded() -> Option<Crowded> {
    CROWDED.lock().take()
}

/// BAE is over its limit: is that because of others?
fn note_if_crowded(memory: GpuMemory) {
    static SAID: AtomicBool = AtomicBool::new(false);
    // (Linux: what others have is taken off the budget already, and graphics without a card
    // are nobody's.)
    #[cfg(target_os = "linux")]
    let memory = match memory.beside {
        None => memory,
        Some(_) => return,
    };
    #[cfg(target_os = "linux")]
    let alone = GpuMemory {
        budget: memory.total,
        ..memory
    };
    #[cfg(not(target_os = "linux"))]
    let alone = memory;
    let own_limit = alone.share(max_percent(), bae_gpu::small_card());
    let own_limit = own_limit.min(most_of_the_level());
    // (Whoever set a limit of their own knows why.)
    if MOST.load(Ordering::Relaxed) > 0 {
        return;
    }
    if memory.used <= memory.limit() || memory.limit() >= own_limit {
        return;
    }
    if SAID.swap(true, Ordering::Relaxed) {
        return;
    }
    let crowded = crowded(memory);
    tracing::warn!(
        used_mib = memory.used >> 20,
        limit_mib = memory.limit() >> 20,
        others_mib = crowded.others >> 20,
        "other programs have the graphics card's memory: BAE takes less"
    );
    *CROWDED.lock() = Some(crowded);
}

/// Which other programs have the graphics card's memory now; `None` where that is less
/// than an eighth of it, or the system does not tell.
pub fn crowded_now() -> Option<Crowded> {
    let memory = gpu_memory().filter(|memory| memory.beside.is_none())?;
    Some(crowded(memory)).filter(|now| now.others > now.total / 8)
}

fn crowded(memory: GpuMemory) -> Crowded {
    let name = |pid| bae_platform::process::program_name(pid);
    let ours = std::process::id();
    // (A counter of a program can be nonsense: more than there is.)
    let users: Vec<(u32, u64)> = (users_of_the_card().into_iter())
        .filter(|&(pid, bytes)| pid != ours && bytes <= memory.total)
        .collect();
    Crowded {
        total: memory.total,
        others: (used_of_the_card().unwrap_or_default())
            .saturating_sub(memory.used)
            .max(users.first().map_or(0, |user| user.1)),
        most: (users.iter()).find_map(|&(pid, bytes)| Some((name(pid)?, bytes))),
    }
}

/// What a GPU that shares the system's memory may take in any case: a frame has
/// to be drawn.
const LEAST_SHARED: u64 = 1 << 30;

/// [`set_most`]; 0: not said.
static MOST: AtomicU64 = AtomicU64::new(0);

/// The least a limit somebody asks for leaves the GPU: a frame has to be drawn.
const LEAST_ASKED_FOR: u64 = 256 << 20;

/// `bae render --memory`: all BAE has shall stay under so many bytes; where a graphics card
/// has its own memory, that of the card. It is kept to as the other limits are: what is only
/// there to be used again goes first, then fewer frames are under way. A frame that needs
/// more is drawn all the same.
pub fn set_most(bytes: u64) {
    MOST.store(bytes, Ordering::Relaxed);
}

/// [`set_ram_for_bae`]; 0: not said.
static RAM_FOR_BAE: AtomicU64 = AtomicU64::new(0);

/// Preferences ▸ Memory & CPU ▸ RAM Available for BAE, in bytes.
pub fn set_ram_for_bae(bytes: u64) {
    RAM_FOR_BAE.store(bytes, Ordering::Relaxed);
}

fn ram_for_bae() -> u64 {
    match RAM_FOR_BAE.load(Ordering::Relaxed) {
        // As Preferences have it as long as nobody changes it.
        0 => system::total_bytes().map_or(u64::MAX, |all| all / 16 * 13),
        bytes => bytes,
    }
}

/// This process's GPU memory use and budget on the GPU it renders and
/// decodes on, where the platform tells: Windows, DXGI's video memory budget
/// (covers the renderer's D3D12 and the decoders' D3D11 allocations); macOS,
/// the kernel's count of the process's graphics memory and the decoded frames
/// in use, against the device's recommended working set (once a
/// [`crate::MediaGpu`] exists); Linux, Vulkan's memory budget of the card BAE draws on.
/// `None` elsewhere.
pub fn gpu_memory() -> Option<GpuMemory> {
    #[cfg(windows)]
    let memory = crate::media_foundation::video_memory();
    #[cfg(target_vendor = "apple")]
    let memory = crate::apple::metal_memory();
    #[cfg(target_os = "linux")]
    let memory = crate::linux_memory::video_memory();
    #[cfg(not(any(windows, target_vendor = "apple", target_os = "linux")))]
    let memory: Option<GpuMemory> = None;
    let (card, budget) = (bae_gpu::pretended_card(), bae_gpu::pretended_budget());
    memory.map(|memory| GpuMemory {
        budget: memory.budget.min(budget.unwrap_or(u64::MAX)),
        total: memory.total.min(card.unwrap_or(u64::MAX)),
        ..memory
    })
}

/// The memory of the machine's largest graphics card, whichever one renders (on Linux of the
/// one that does); none where the platform does not tell.
pub fn graphics_card_total() -> Option<u64> {
    #[cfg(windows)]
    return crate::media_foundation::largest_card();
    #[cfg(target_os = "linux")]
    return crate::linux_memory::on_the_card().map(|card| card.total);
    #[cfg(not(any(windows, target_os = "linux")))]
    None
}

/// Rendered frames of every renderer and viewer (the Composition and Layer
/// viewers, each view of a multi-view layout, playback's frames): their
/// caches count against this one budget, so it does not grow with the number
/// of viewers.
#[derive(Debug)]
pub struct SharedBudget {
    system_ram: bool,
    bytes: AtomicU64,
    budget: AtomicU64,
}

impl SharedBudget {
    /// An empty budget of `budget` bytes ([`rendered`] is the app's).
    pub const fn new(budget: u64) -> Self {
        SharedBudget {
            system_ram: false,
            bytes: AtomicU64::new(0),
            budget: AtomicU64::new(budget),
        }
    }

    /// Bytes held by all caches sharing it.
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    /// The budget (before [`cache_scale`]).
    pub fn budget(&self) -> u64 {
        self.budget.load(Ordering::Relaxed)
    }

    /// Sets the budget (Preferences ▸ Memory & CPU ▸ GPU Preview Cache).
    pub fn set_budget(&self, budget: u64) {
        self.budget.store(budget, Ordering::Relaxed);
        if self.system_ram {
            crate::pictures::give_way();
        }
    }

    /// Effective budget for a cache in this memory domain. In the system's memory, what
    /// the decoded pictures leave ([`crate::pictures`]).
    pub fn limit(&self, budget: u64) -> u64 {
        if self.system_ram {
            budget.saturating_sub(crate::pictures::kept())
        } else {
            scaled(budget)
        }
    }

    /// Whether `more` bytes fit in the budget times [`cache_scale`].
    pub fn fits(&self, more: u64) -> bool {
        self.bytes().saturating_add(more) <= self.limit(self.budget())
    }

    /// Claims bytes in one operation so concurrent cache inserts cannot
    /// both spend the last available space.
    pub fn try_add(&self, bytes: u64) -> bool {
        let limit = self.limit(self.budget());
        let added = self
            .bytes
            .try_update(Ordering::AcqRel, Ordering::Relaxed, |used| {
                used.checked_add(bytes).filter(|total| *total <= limit)
            })
            .is_ok();
        if added && self.system_ram {
            crate::pictures::give_way();
        }
        added
    }

    /// Bytes a cache gave back.
    pub fn remove(&self, bytes: u64) {
        let _ = self
            .bytes
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |b| {
                Some(b.saturating_sub(bytes))
            });
    }
}

/// Default budget of [`rendered`]: 512 MiB, and more where there is room ([`fit_rendered`]).
pub const DEFAULT_RENDERED_BUDGET: u64 = 512 << 20;

/// What there is room for in [`rendered`].
static RENDERED_ROOM: AtomicU64 = AtomicU64::new(0);

/// Sets the budget of [`rendered`]: what the performance level keeps in any case (Preferences ▸
/// Memory & CPU ▸ GPU Preview Cache), and as much more as the graphics card has room for. The
/// frames of a project with a dozen scenes in one another read more pictures than fit in 512
/// MiB: each frame then drops what the next one needs, and all of it is drawn again. 0:
/// nothing is kept.
pub fn fit_rendered() {
    let least = bae_gpu::level::now().drawn_least;
    let room = RENDERED_ROOM.load(Ordering::Relaxed);
    RENDERED.set_budget(rendered_budget(least, room));
}

fn rendered_budget(least: u64, room: u64) -> u64 {
    if least == 0 { 0 } else { least.max(room) }
}

/// Looks how much room there is for [`rendered`]: takes some milliseconds.
fn look_for_rendered() {
    let held = RENDERED.bytes();
    let room = lately().filter(|m| m.budget > 0).map_or(0, |card| {
        let free = match card.beside {
            None => free_on_the_card(),
            // (The system's memory, of which the preview in RAM wants some, too.)
            Some(_) => system::available_bytes().map(|free| {
                let reserve = system::reserve(system::total_bytes(), 0);
                free.saturating_sub(2 * reserve)
            }),
        };
        share_for_old_frames(card, free, 0, held, bae_gpu::level::now().drawn_part)
    });
    let before = RENDERED_ROOM.load(Ordering::Relaxed);
    if room.abs_diff(before) >= before / 16 {
        RENDERED_ROOM.store(room, Ordering::Relaxed);
    }
    fit_rendered();
}

static RENDERED: SharedBudget = SharedBudget::new(DEFAULT_RENDERED_BUDGET);

/// The budget every cache of rendered frames shares.
pub fn rendered() -> &'static SharedBudget {
    &RENDERED
}

/// Process-wide system RAM retained for display-ready preview frames.
pub fn preview_ram() -> &'static SharedBudget {
    static RAM: SharedBudget = SharedBudget {
        system_ram: true,
        bytes: AtomicU64::new(0),
        budget: AtomicU64::new(0),
    };
    &RAM
}

/// Range of [`set_max_percent`].
pub const MAX_PERCENT_RANGE: std::ops::RangeInclusive<u32> = 20..=95;

/// [`set_max_percent`]; 0: as the performance level says.
static MAX_PERCENT: AtomicU32 = AtomicU32::new(0);
/// [`cache_scale`] in 1/1000.
static SCALE: AtomicU32 = AtomicU32::new(FULL);
static EPOCH: AtomicU64 = AtomicU64::new(0);
static OUT_OF_MEMORY: AtomicU64 = AtomicU64::new(0);
static NOTICE: AtomicBool = AtomicBool::new(false);
static NOTICED: AtomicBool = AtomicBool::new(false);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// How many looks in a row memory was tight.
static TIGHT: AtomicU32 = AtomicU32::new(0);

const FULL: u32 = 1000;
const MIN_SCALE: u32 = FULL / 16;
/// How often the watcher looks.
const TICK: Duration = Duration::from_millis(500);
/// Shortest time between two cuts of the scale (the caches need a moment to
/// give the memory back).
const CUT_EVERY: Duration = Duration::from_secs(2);
/// How long the use must stay under [`RECOVER_PERCENT`] of the limit before
/// the scale grows again.
const RECOVER_AFTER: Duration = Duration::from_secs(10);
const RECOVER_PERCENT: u64 = 85;
/// [`TIGHT`] from which on it is [`still_tight`]: a second after the first look.
const STILL_TIGHT: u32 = 3;
/// And from which on the caches shrink because the system has nothing left, two seconds
/// after it: a frame of an export takes seconds with none of its textures there.
const TIGHT_FOR_LONG: u32 = 5;

/// Sets the limit: `percent` of the system's GPU memory budget for BAE
/// (clamped to [`MAX_PERCENT_RANGE`]), whatever the performance level says. Takes effect at
/// the watcher's next look.
pub fn set_max_percent(percent: u32) {
    let percent = percent.clamp(*MAX_PERCENT_RANGE.start(), *MAX_PERCENT_RANGE.end());
    MAX_PERCENT.store(percent, Ordering::Relaxed);
}

/// The limit in percent of the system's GPU memory budget.
pub fn max_percent() -> u32 {
    match MAX_PERCENT.load(Ordering::Relaxed) {
        // (A film does not depend on it.)
        _ if bae_gpu::level::exports() => bae_gpu::level::now().percent,
        0 => bae_gpu::level::now().percent,
        percent => percent,
    }
}

/// The share of their budgets frame caches may use now (1 normally, less
/// while GPU memory is over the limit).
pub fn cache_scale() -> f64 {
    f64::from(SCALE.load(Ordering::Relaxed)) / f64::from(FULL)
}

/// `budget` times [`cache_scale`], on a small card in proportion ([`fit_for`]).
pub fn scaled(budget: u64) -> u64 {
    let fit = f64::from(FIT.load(Ordering::Relaxed)) / f64::from(FULL);
    (budget as f64 * cache_scale() * fit) as u64
}

/// The share of their budgets caches have for good, in 1/1000: those are made for a GPU of
/// which BAE may have [`MADE_FOR`].
static FIT: AtomicU32 = AtomicU32::new(FULL);
#[cfg_attr(not(windows), allow(dead_code))]
const MADE_FOR: u64 = 4 << 30;

#[cfg_attr(not(windows), allow(dead_code))]
fn fit_for(limit: u64) -> u32 {
    let full = u64::from(FULL);
    (limit.min(MADE_FOR) * full / MADE_FOR).max(full / 8) as u32
}

/// Follows what BAE may have of the graphics memory, in steps.
#[cfg_attr(not(windows), allow(dead_code))]
fn fit_caches(limit: u64) {
    let (fit, now) = (fit_for(limit), FIT.load(Ordering::Relaxed));
    if fit.abs_diff(now) > FULL / 16 || (fit == FULL && now != FULL) {
        FIT.store(fit, Ordering::Relaxed);
        EPOCH.fetch_add(1, Ordering::Release);
    }
}

/// Changes whenever [`cache_scale`] changes: a cache that saw another value
/// applies its budget times the scale.
pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}

/// GPU memory is over the limit (or ran out recently): caches are smaller
/// and media libraries open no extra decoders.
pub fn under_pressure() -> bool {
    SCALE.load(Ordering::Relaxed) < FULL
}

/// BAE is over its limit, or the system has nothing left to give: what is only kept in
/// case somebody wants it later goes.
pub fn tight() -> bool {
    TIGHT.load(Ordering::Relaxed) > 0
}

/// It is [`tight`] although that is gone: less is done at a time.
pub fn still_tight() -> bool {
    TIGHT.load(Ordering::Relaxed) >= STILL_TIGHT
}

/// Whether the system has next to nothing left to give. (A Mac's yellow memory pressure
/// does not mean that: with a few programs open it is yellow all day, while it compresses
/// what they do not use.)
fn system_is_out() -> bool {
    let least = system::reserve(system::total_bytes(), 0) / 2;
    system::pressure(None, 0) == Pressure::Critical
        || system::reclaimable_bytes().is_some_and(|left| left < least)
}

/// The system's memory, shared with the GPU on Apple's machines, is short.
pub fn system_pressure() -> Pressure {
    let reserve = system::reserve(system::total_bytes(), 0);
    system::pressure(system::available_bytes(), reserve)
}

/// [`gpu_memory`] at most a tenth of a second ago: asking takes as long as drawing a few
/// layers.
fn lately() -> Option<GpuMemory> {
    static LAST: parking_lot::Mutex<Option<(Instant, Option<GpuMemory>)>> =
        parking_lot::Mutex::new(None);
    let mut last = LAST.lock();
    if let Some((at, memory)) = *last
        && at.elapsed() < Duration::from_millis(100)
    {
        return memory;
    }
    let memory = gpu_memory();
    *last = Some((Instant::now(), memory));
    memory
}

/// What may be on its way to the card at a time: a sixteenth of BAE's limit, enough for a
/// few 4K frames.
pub fn room_for_uploads() -> u64 {
    let limit = lately().map_or(0, |card| card.limit());
    (limit / 16).clamp(256 << 20, 1 << 30)
}

/// What the decoded frames may take, of which there are `held` bytes, for all the
/// pictures of one frame to stay: up to half of BAE's limit, and only what the rest of
/// BAE and other programs leave. `uploading` bytes come and go. `None` where the platform
/// does not tell.
pub fn room_for_pictures(held: u64, uploading: u64) -> Option<u64> {
    let mut card = lately().filter(|m| m.budget > 0)?;
    card.used = card.used.saturating_sub(uploading) + room_for_uploads();
    let room = share_for_pictures(card, held);
    // Memory the card shares with the system: that has to have it, too.
    let system = (card.beside).and_then(|_| system::available_bytes());
    let reserve = system::reserve(system::total_bytes(), 0);
    Some(system.map_or(room, |free| room.min(held + free.saturating_sub(reserve))))
}

/// What decoded frames may take that nobody needs just now, but might again (the time
/// is dragged back, playback starts over), of which there are `held` bytes. A graphics
/// card with its own memory has more of it than the `least` a cache starts with. Takes
/// some milliseconds: once a second.
pub(crate) fn room_for_old_frames(least: u64, held: u64) -> u64 {
    // (On a Mac it is the system's memory.)
    #[cfg(any(windows, target_os = "linux"))]
    if let Some(card) = lately().filter(|m| m.budget > 0 && m.beside.is_none()) {
        let free = free_on_the_card();
        let part = bae_gpu::level::now().footage_part;
        return share_for_old_frames(card, free, least, held, part);
    }
    let _ = held;
    least
}

/// The `part`th part of BAE's limit and 6 GiB at most. An eighth of the limit stays free, so
/// what the rest of BAE needs is given back before the use gets there, and a sixteenth
/// of the card: `free` is what all programs leave of it, which Windows' budget does not
/// tell.
fn share_for_old_frames(
    card: GpuMemory,
    free: Option<u64>,
    least: u64,
    held: u64,
    part: u64,
) -> u64 {
    let limit = card.limit();
    let most = (limit / part.max(1)).min(6 << 30);
    let ours = (limit - limit / 8 + held).saturating_sub(card.used);
    let everybodys = free.map_or(0, |free| (free + held).saturating_sub(card.total / 16));
    let least = least.min(most.max(768 << 20));
    most.min(ours).min(everybodys).max(least)
}

/// Over the limit, less than is `held`.
fn share_for_pictures(card: GpuMemory, held: u64) -> u64 {
    let limit = card.limit();
    (limit / 2).min((limit + held).saturating_sub(card.used))
}

/// Whether there is memory for another decoder of a movie that has one: with
/// it, such decoders hold `extra` bytes; `filling` of them (or of others just
/// opened) the system still counts as free.
pub fn room_for_decoder(extra: u64, filling: u64) -> bool {
    if under_pressure() || gpu_memory().is_some_and(|m| m.used + filling > m.limit()) {
        return false;
    }
    let free = system::available_bytes();
    let reserve = decoder_reserve(system::total_bytes());
    let pressure = system::pressure(free, reserve);
    // The preview gives its frames back when memory gets short.
    let preview = preview_ram().bytes();
    let room = free.is_none_or(|free| leaves_reserve(free, preview, reserve, extra, filling));
    match pressure {
        Pressure::Critical => false,
        // A few small ones: less than the memory of a frame of a large comp.
        _ if extra <= FEW_DECODERS => true,
        Pressure::Warning => false,
        Pressure::Normal => room,
    }
}

/// Extra decoders of so many bytes open while the system is short, too: a
/// second playhead of one 4K movie, four of HD ones.
const FEW_DECODERS: u64 = 288 << 20;
/// Those of so many bytes (five of a 4K 10-bit movie) need only half of the
/// reserve: layers a little apart are common, and seeking costs them more than
/// the memory costs the system.
const SOME_DECODERS: u64 = 2 << 30;

/// What decoders leave free for the system and other programs: a quarter of
/// the memory installed, 2 to 4 GiB.
fn decoder_reserve(installed: Option<u64>) -> u64 {
    (installed.unwrap_or_default() / 4).clamp(2 << 30, 4 << 30)
}

/// Whether extra decoders of `extra` bytes, `filling` of them still counted as
/// `free`, leave the reserve: half of it for [`SOME_DECODERS`] and in any case
/// before the RAM preview gives back any of the `preview` bytes it holds.
fn leaves_reserve(free: u64, preview: u64, reserve: u64, extra: u64, filling: u64) -> bool {
    free >= reserve / 2 + filling && (extra <= SOME_DECODERS || free + preview >= reserve + filling)
}

/// A GPU allocation failed (wgpu reported out of memory): caches shrink at
/// once, and [`take_notice`] tells the UI once.
pub fn out_of_memory() {
    OUT_OF_MEMORY.fetch_add(1, Ordering::Relaxed);
    NOTICE.store(true, Ordering::Relaxed);
    cut();
}

/// Whether the UI should say that GPU memory ran out: `true` once per run,
/// after the first failed allocation.
pub fn take_notice() -> bool {
    NOTICE.swap(false, Ordering::Relaxed) && !NOTICED.swap(true, Ordering::Relaxed)
}

/// Whether the UI should say that BAE works in the computer's memory as well, because the
/// graphics card has no room left: `true` once per run.
pub fn take_borrowed() -> bool {
    static SAID: AtomicBool = AtomicBool::new(false);
    BORROWED.load(Ordering::Relaxed) && !SAID.swap(true, Ordering::Relaxed)
}

/// The watcher saw more than a picture or two in the computer's memory.
static BORROWED: AtomicBool = AtomicBool::new(false);
const A_FEW_PICTURES: u64 = 32 << 20;

/// Halves the scale (down to 1/16).
fn cut() -> bool {
    let cut = SCALE
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |s| {
            (s > MIN_SCALE).then_some((s / 2).max(MIN_SCALE))
        })
        .is_ok();
    if cut {
        EPOCH.fetch_add(1, Ordering::Release);
    }
    cut
}

/// Doubles the scale (up to 1).
fn grow() {
    if SCALE
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |s| {
            (s < FULL).then_some((s * 2).min(FULL))
        })
        .is_ok()
    {
        EPOCH.fetch_add(1, Ordering::Release);
    }
}

/// Starts the watcher (once per process; it runs until the process ends).
pub fn watch() {
    if WATCHING.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("bae-gpu-memory".into())
        .spawn(|| {
            let mut watcher = Watcher::default();
            let mut failed = bae_gpu::out_of_memory_errors();
            let mut looks = 0_u32;
            loop {
                look_at_the_card();
                if looks.is_multiple_of(2) {
                    look_for_rendered();
                }
                looks = looks.wrapping_add(1);
                std::thread::sleep(TICK);
                let now_failed = bae_gpu::out_of_memory_errors();
                if now_failed != failed {
                    failed = now_failed;
                    out_of_memory();
                    watcher.changed = Some(Instant::now());
                    tracing::warn!(
                        scale = cache_scale(),
                        "GPU memory ran out: frame caches made smaller, idle decoders closed"
                    );
                }
                if bae_gpu::in_computers_memory() > A_FEW_PICTURES {
                    BORROWED.store(true, Ordering::Relaxed);
                }
                if let Some(memory) = gpu_memory() {
                    tracing::debug!(
                        target: bae_gpu::MEMORY_LOG,
                        used_mib = memory.used >> 20,
                        limit_mib = memory.limit() >> 20,
                        budget_mib = memory.budget >> 20,
                        total_mib = memory.total >> 20,
                        room_mib = ROOM_ON_CARD.load(Ordering::Relaxed) >> 20,
                        away_mib = bae_gpu::in_computers_memory() >> 20,
                        frames_mib = rendered().bytes() >> 20,
                        scale = cache_scale(),
                        "graphics memory"
                    );
                    let shared = memory.beside.is_some();
                    watcher.look(memory, shared && system_is_out(), Instant::now());
                    note_if_crowded(memory);
                }
            }
        });
    if spawned.is_err() {
        WATCHING.store(false, Ordering::Relaxed);
    }
}

#[derive(Default)]
struct Watcher {
    /// When the scale last changed.
    changed: Option<Instant>,
    /// Since when the use has been well under the limit.
    calm: Option<Instant>,
    /// [`TIGHT`].
    tight: u32,
}

impl Watcher {
    /// `short`: the system has nothing left to give. BAE makes room where the GPU's memory
    /// is the system's, if it has half of what it may have or more: otherwise others took
    /// it, whatever BAE does.
    fn look(&mut self, memory: GpuMemory, short: bool, now: Instant) {
        let limit = memory.limit();
        let all = memory.beside.map(|beside| memory.used + beside);
        let short = short && all.is_some_and(|all| all >= ram_for_bae() / 2);
        let since = |t: Option<Instant>| t.map_or(Duration::MAX, |t| now - t);
        let over = memory.used > limit;
        self.tight = match over || short {
            true => self.tight.saturating_add(1),
            false => 0,
        };
        TIGHT.store(self.tight, Ordering::Relaxed);
        if self.tight == STILL_TIGHT {
            tracing::info!(
                used_mib = memory.used >> 20,
                beside_mib = memory.beside.unwrap_or_default() >> 20,
                short,
                "memory is tight: exports have fewer frames under way"
            );
        }
        if over || short {
            self.calm = None;
            let give = over || self.tight >= TIGHT_FOR_LONG;
            if give && since(self.changed) >= CUT_EVERY && cut() {
                self.changed = Some(now);
                // (That it is kept to is no news where somebody asked for it.)
                if MOST.load(Ordering::Relaxed) == 0 {
                    tracing::warn!(
                        used_mib = memory.used >> 20,
                        limit_mib = limit >> 20,
                        budget_mib = memory.budget >> 20,
                        beside_mib = memory.beside.unwrap_or_default() >> 20,
                        short,
                        scale = cache_scale(),
                        "GPU memory over BAE's limit: frame caches made smaller, idle decoders closed"
                    );
                }
            }
        } else if memory.used < limit / 100 * RECOVER_PERCENT {
            let calm = *self.calm.get_or_insert(now);
            if under_pressure()
                && now - calm >= RECOVER_AFTER
                && since(self.changed) >= RECOVER_AFTER
            {
                grow();
                self.changed = Some(now);
                self.calm = Some(now);
                tracing::info!(
                    used_mib = memory.used >> 20,
                    scale = cache_scale(),
                    "GPU memory back under BAE's limit: frame caches grow again"
                );
            }
        } else {
            self.calm = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the limits go by is the process's: tests that set it and tests that read it run
    /// one after another.
    fn limits() -> parking_lot::MutexGuard<'static, ()> {
        static ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
        ONE.lock()
    }

    #[test]
    fn decoders_leave_the_system_its_memory() {
        let gib = 1u64 << 30;
        for (installed, kept) in [(8, 2), (16, 4), (32, 4), (128, 4)] {
            assert_eq!(decoder_reserve(Some(installed * gib)), kept * gib);
        }
        let room = |free, preview, extra| leaves_reserve(free, preview, 4 * gib, extra, gib);
        assert!(room(3 * gib, 0, 2 * gib));
        assert!(!room(3 * gib - 1, 4 * gib, 2 * gib));
        // More than five or so.
        assert!(room(5 * gib, 0, 3 * gib));
        assert!(!room(5 * gib - 1, 0, 3 * gib));
        // What the preview holds counts, but not before it is given back.
        assert!(room(3 * gib, 2 * gib, 3 * gib));
        assert!(!room(3 * gib - 1, 4 * gib, 3 * gib));
    }

    /// The drawn pictures get at least what is asked for and what there is room for, but
    /// nothing at all where none are to be kept.
    #[test]
    fn drawn_pictures_get_the_room_there_is() {
        let _alone = limits();
        let mib = |n: u64| n << 20;
        assert_eq!(rendered_budget(mib(512), 0), mib(512));
        assert_eq!(rendered_budget(mib(512), mib(4600)), mib(4600));
        assert_eq!(rendered_budget(mib(8192), mib(4600)), mib(8192));
        assert_eq!(rendered_budget(0, mib(4600)), 0);
        // A card of 8 GB, 4.4 of them BAE's, of which it uses 2.5, and 2.6 are free.
        let card = GpuMemory {
            used: mib(2500),
            budget: mib(5500),
            total: mib(8192),
            beside: None,
        };
        let room = share_for_old_frames(card, Some(mib(2600)), 0, mib(450), 4);
        assert_eq!(room, card.limit() / 4);
        // Little of it is free: no more than before.
        let room = share_for_old_frames(card, Some(mib(500)), 0, mib(450), 4);
        assert_eq!(rendered_budget(mib(512), room), mib(512));
    }

    #[test]
    fn old_frames_get_a_quarter_of_the_limit_while_there_is_room() {
        let _alone = limits();
        let gib = 1u64 << 30;
        let card = |used, budget| GpuMemory {
            used,
            budget,
            total: 24 * gib,
            beside: None,
        };
        let limit = card(0, 24 * gib).limit();
        let share = |used, held, free| {
            share_for_old_frames(card(used, 24 * gib), Some(free), 2 * gib, held, 4)
        };
        assert_eq!(share(8 * gib, gib, 12 * gib), limit / 4);
        // The rest of BAE takes more: an eighth of the limit stays free, but for what
        // the cache had to begin with.
        let rest = limit - limit / 8 - 3 * gib;
        assert_eq!(share(rest + 4 * gib, 4 * gib, 6 * gib), 3 * gib);
        assert_eq!(share(limit, 4 * gib, 4 * gib), 2 * gib);
        // Another program does: 1.5 GiB of the card stays free, and nobody knows.
        assert_eq!(share(8 * gib, 4 * gib, gib / 2), 3 * gib);
        assert_eq!(share(8 * gib, 4 * gib, 0), 5 * gib / 2);
        let unknown = share_for_old_frames(card(8 * gib, 24 * gib), None, 2 * gib, 4 * gib, 4);
        assert_eq!(unknown, 2 * gib);
        // A large card, and one of which BAE may use little.
        let all = |budget, least| share_for_old_frames(card(0, budget), Some(budget), least, 0, 4);
        assert_eq!(all(48 * gib, 3 * gib), 6 * gib);
        assert_eq!(all(4 * gib, 2 * gib), card(0, 4 * gib).limit() / 4);
    }

    #[test]
    fn everybody_on_the_card_is_told_apart() {
        let gib = 1u64 << 30;
        let memory = GpuMemory {
            used: 3 * gib,
            budget: 7 * gib,
            total: 8 * gib,
            beside: None,
        };
        // Program 5 says more than the card has; what 9 is called nobody knows.
        let users = [
            (5, 90 * gib),
            (1, 3 * gib),
            (9, gib),
            (7, gib / 2),
            (2, gib / 2),
            (3, gib / 4),
        ];
        let name = |pid| (pid != 9).then(|| format!("program {pid}"));
        let shares = shares_of(memory, &users, 6 * gib, (1, &[2, 3, 4]), name);
        assert_eq!((shares.bae, shares.plugins), (3 * gib, 3 * gib / 4));
        assert_eq!((shares.others, shares.free), (9 * gib / 4, 2 * gib));
        assert_eq!(shares.most, Some(("program 7".into(), gib / 2)));
        // Windows says nothing of BAE's process: what it asked for.
        let shares = shares_of(memory, &[], 4 * gib, (1, &[]), name);
        assert_eq!((shares.bae, shares.others), (3 * gib, gib));
    }

    #[test]
    fn pictures_get_half_of_the_limit_and_give_way_over_it() {
        let _alone = limits();
        let gib = 1u64 << 30;
        let card = |used, budget| GpuMemory {
            used,
            budget,
            total: 24 * gib,
            beside: None,
        };
        let limit = |budget| card(0, budget).limit();
        // Most of the card is free: half of the limit.
        let room = share_for_pictures(card(4 * gib, 23 * gib), 2 * gib);
        assert_eq!(room, limit(23 * gib) / 2);
        // Little is left: that, and what is there already.
        let used = limit(12 * gib) - gib;
        assert_eq!(share_for_pictures(card(used, 12 * gib), 2 * gib), 3 * gib);
        // Another program took the rest: some have to go.
        let used = limit(12 * gib) + gib;
        assert_eq!(share_for_pictures(card(used, 12 * gib), 3 * gib), 2 * gib);
        assert_eq!(share_for_pictures(card(20 * gib, 12 * gib), 3 * gib), 0);
    }

    #[test]
    fn plug_ins_get_room_where_it_is_bae_that_has_it() {
        let gib = 1 << 30;
        // A card of 8 GB, of which others have 2.5: BAE has 3.9 for itself, and 3.25 with
        // 2.25 free.
        let room = room_with_plug_ins(9 * gib / 4, 39 * gib / 10, 8 * gib);
        assert!((3 * gib..7 * gib / 2).contains(&room), "{room}");
        // Nobody asks, or less than is free anyway.
        assert_eq!(room_with_plug_ins(0, 4 * gib, 8 * gib), 4 * gib);
        assert_eq!(room_with_plug_ins(gib, 4 * gib, 8 * gib), 4 * gib);
        // Others have nearly all of it: nothing BAE gives back would do.
        assert_eq!(
            room_with_plug_ins(9 * gib / 4, 3 * gib / 2, 8 * gib),
            3 * gib / 2
        );
    }

    /// The numbers of 2026-12-26, a card of 24 GB: with 12 GB of others' BAE has to stay
    /// under what Windows left it, and give back what is away already; with 3 it takes
    /// what it took before.
    #[test]
    fn a_fifth_of_the_card_stays_free() {
        let gib = 1u64 << 30;
        let card = |free, away| OnTheCard {
            total: 24 * gib,
            free,
            away,
        };
        let fifth = 24 * gib / 5;
        assert_eq!(room_on_card(0, card(12 * gib, 0)), 12 * gib - fifth);
        assert!(room_on_card(0, card(12 * gib, 0)) < 8 * gib);
        // The same card, now that BAE has 9 GB there, 1.5 of them away.
        let away = 3 * gib / 2;
        let full = room_on_card(9 * gib, card(9 * gib / 2, away));
        assert_eq!(full, 12 * gib - fifth);
        assert!(full < 9 * gib);
        assert!(room_on_card(0, card(21 * gib, 0)) > 16 * gib);
        // However full it is, a frame is drawn.
        assert_eq!(room_on_card(gib / 2, card(gib, 0)), LEAST_ON_CARD);
        assert_eq!(room_on_card(0, card(0, gib)), LEAST_ON_CARD);
    }

    /// A laptop's card of 2 GB (an MX150: 1.96 GB, of which Windows gives a program 1.69) with
    /// the screen on the processor's graphics.
    #[test]
    fn a_small_card_is_used_whole() {
        let mib = 1u64 << 20;
        let card = |free| OnTheCard {
            total: 2007 * mib,
            free: free * mib,
            away: 0,
        };
        let memory = GpuMemory {
            used: 0,
            budget: 1726 * mib,
            total: 2007 * mib,
            beside: None,
        };
        let before = memory.limit_with(80, room_on_card(0, card(2007)), false);
        assert_eq!(before / mib, 1380);
        let limit = |percent, free| {
            let room = room_on_small_card(0, card(free));
            memory.limit_with(percent, room, true) / mib
        };
        assert_eq!(limit(95, 2007), 1587);
        assert_eq!(limit(80, 2007), 1587);
        assert_eq!(limit(50, 2007), 1003);
        // The screen's own programs are on it: they keep half as much again.
        assert_eq!(limit(95, 1607), 1607 - 200 - 64);
        assert_eq!(limit(95, 807), 1024, "a frame is drawn");
        // Caches are made for more than that.
        assert_eq!(fit_for(1587 * mib), 387);
        assert_eq!(fit_for(4 << 30), FULL);
    }

    #[test]
    fn a_small_card_borrows_what_the_computer_can_spare() {
        let gib = 1u64 << 30;
        let lent = |held, free, all| to_lend(held * gib, Some(free * gib), Some(all * gib));
        assert_eq!(lent(0, 3, 8), gib);
        assert_eq!(lent(1, 2, 8), gib, "as much as before it took some");
        assert_eq!(lent(0, 2, 8), 0);
        assert_eq!(lent(0, 10, 16), 6 * gib);
        assert_eq!(lent(0, 60, 64), 32 * gib);
        assert_eq!(to_lend(0, None, Some(8 * gib)), 0);
    }

    /// Small blocks take longer to get: only where the card is nearly full, and not on and
    /// off with every program that comes and goes.
    #[test]
    fn memory_comes_in_small_blocks_only_on_a_full_card() {
        let gib = 1u64 << 30;
        let small = |now, room| small_blocks(now, room * gib, 24 * gib);
        assert!(!small(false, 15) && !small(false, 5));
        assert!(small(false, 4) && small(true, 9));
        assert!(!small(true, 10));
        // A card of 4 GB, however little is left of it.
        assert!(small_blocks(false, LEAST_ON_CARD, 4 * gib));
        // Of one with 8 or 12 GB, where others have half.
        assert!(
            small_blocks(false, 5 * gib / 2, 8 * gib) && small_blocks(false, 4 * gib, 12 * gib)
        );
        assert!(!small_blocks(false, 5 * gib, 8 * gib) && small_blocks(true, 5 * gib, 8 * gib));
        assert!(!small_blocks(true, 6 * gib, 12 * gib));
    }

    /// Where others leave BAE little, the second frame waits until the first ones showed what
    /// one takes.
    #[test]
    fn frames_begin_one_at_a_time_where_there_is_little_room() {
        let gib = 1u64 << 30;
        let frames = |now, drawn, used, limit| frames_within(3, now, drawn, used, limit);
        assert_eq!(frames(1, 0, gib / 2, 5 * gib), 3, "room for all");
        assert_eq!(frames(1, 0, gib / 2, 2 * gib), 1, "nothing is drawn yet");
        assert_eq!(frames(1, 2, gib, 2 * gib), 3);
        assert_eq!(frames(1, 2, 3 * gib / 2, 2 * gib), 1);
        // And they stay until the limit is reached.
        assert_eq!(frames(3, 9, 3 * gib / 2, 2 * gib), 3);
        assert_eq!(frames(3, 9, 5 * gib / 2, 2 * gib), 1);
    }

    /// One test touches the process-wide state.
    #[test]
    fn the_scale_halves_over_the_limit_and_grows_back_slowly() {
        let _alone = limits();
        let gib = 1u64 << 30;
        set_max_percent(80);
        assert_eq!(max_percent(), 80);
        set_max_percent(5);
        assert_eq!(max_percent(), 20);
        set_max_percent(80);
        let start = Instant::now();
        let at = |s: f64| start + Duration::from_secs_f64(s);
        let mut w = Watcher::default();
        let over = GpuMemory {
            used: 26 * gib,
            budget: 30 * gib,
            total: 32 * gib,
            beside: None,
        };
        let calm = GpuMemory {
            used: 10 * gib,
            budget: 30 * gib,
            total: 32 * gib,
            beside: None,
        };
        assert!(over.used > over.limit() && calm.used <= calm.limit());
        // `--memory`: of all BAE has where the GPU shares it, of the card otherwise.
        let shared = GpuMemory {
            beside: Some(gib),
            ..calm
        };
        set_most(4 * gib);
        assert_eq!([calm.limit(), shared.limit()], [4 * gib, 3 * gib]);
        set_most(gib);
        assert_eq!(shared.limit(), LEAST_ASKED_FOR);
        set_most(0);
        assert!(calm.limit() > 20 * gib);
        let epoch0 = epoch();
        w.look(over, false, at(0.0));
        assert_eq!(cache_scale(), 0.5);
        assert!(under_pressure());
        // Not again within 2 s.
        w.look(over, false, at(1.0));
        assert_eq!(cache_scale(), 0.5);
        w.look(over, false, at(2.5));
        assert_eq!(cache_scale(), 0.25);
        assert_eq!(epoch(), epoch0 + 2);
        assert_eq!(scaled(1000), 250);
        // Calm for less than 10 s: stays.
        w.look(calm, false, at(3.0));
        w.look(calm, false, at(12.0));
        assert_eq!(cache_scale(), 0.25);
        w.look(calm, false, at(13.5));
        assert_eq!(cache_scale(), 0.5);
        w.look(calm, false, at(24.0));
        assert_eq!(cache_scale(), 1.0);
        assert!(!under_pressure());
        // A failed allocation cuts at once and leaves a notice, shown once.
        out_of_memory();
        assert_eq!(cache_scale(), 0.5);
        assert!(take_notice());
        assert!(!take_notice());
        out_of_memory();
        assert!(!take_notice());
        grow();
        grow();
        assert_eq!(cache_scale(), 1.0);
        // A lower limit: the same use is now over it.
        let used = GpuMemory {
            used: 16 * gib,
            budget: 30 * gib,
            total: 32 * gib,
            beside: None,
        };
        assert!(used.used <= used.limit());
        set_max_percent(50);
        assert!(used.used > used.limit());
        let mut w = Watcher::default();
        w.look(used, false, at(30.0));
        assert_eq!(cache_scale(), 0.5);
        set_max_percent(80);
        grow();
        // Other programs take most of the card.
        assert_eq!(used.limit_with(80, 6 * gib, false), 6 * gib);
        assert_eq!(
            used.limit_with(80, 29 * gib, false),
            used.limit_with(80, 0, false)
        );
        // A GPU that shares the system's memory (a Mac of 16 GB, 3 of them left to
        // others): with what BAE has beside, it stays within Preferences.
        set_ram_for_bae(13 * gib);
        let shared = |beside| GpuMemory {
            used: 6 * gib,
            budget: 12 * gib,
            total: 12 * gib,
            beside: Some(beside),
        };
        let own = shared(0).limit();
        assert!(own > 9 * gib && own < 10 * gib);
        assert_eq!(shared(2 * gib).limit(), own);
        assert_eq!(shared(6 * gib).limit(), 7 * gib);
        assert_eq!(shared(20 * gib).limit(), gib);
        // The system has none left: BAE gives way if it has much itself, step by step.
        let mut w = Watcher::default();
        w.look(shared(gib), false, at(40.0));
        let little = GpuMemory {
            used: gib,
            ..shared(gib)
        };
        w.look(little, true, at(40.2));
        assert!(!tight() && !under_pressure(), "others took it");
        let mut now = 40.0;
        let mut look = |short| {
            now += 0.5;
            w.look(shared(gib), short, at(now));
            [tight(), still_tight(), under_pressure()]
        };
        assert_eq!(look(true), [true, false, false]);
        assert_eq!(look(true), [true, false, false]);
        assert_eq!(look(true), [true, true, false]);
        assert_eq!(look(false), [false; 3], "at once");
        for _ in 0..4 {
            look(true);
        }
        assert_eq!(look(true), [true, true, true]);
        assert_eq!(look(false), [false, false, true]);
        for _ in 0..22 {
            look(false);
        }
        assert_eq!(look(false), [false; 3]);
        // Over its own limit, BAE's caches shrink at once.
        w.look(shared(20 * gib), false, at(60.0));
        assert!(tight() && !still_tight() && under_pressure());
        w.look(shared(0), false, at(60.5));
        grow();
        assert!(!tight() && !under_pressure());
        set_ram_for_bae(0);
    }
}

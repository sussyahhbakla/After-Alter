//! Performance levels (Preferences ▸ Memory & CPU): how much of the computer BAE takes.
//!
//! Every number that depends on the level is in [`Limits`], and only here: whoever needs one
//! asks [`now`], each time it is needed, so another level is in effect at once.
//!
//! A level never changes what is exported: nothing in [`Limits`] may be used for a decision
//! that a finished picture or sound shows. (What an effect may ask for goes by the card,
//! whatever the level: `bae_render`'s `pictures_room`.) Only a preview may be drawn smaller,
//! and while something is exported ([`exporting`]) every level has the same numbers.

use std::sync::atomic::{AtomicUsize, Ordering};

use parking_lot::RwLock;

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

/// Environment variable: the level of this run, by its [`Level::key`], whatever Preferences
/// say.
pub const LEVEL_ENV: &str = "BAE_LEVEL";

/// From how many GB of its own memory on a graphics card is of the second level, the third
/// and so on.
pub const CARD_STEPS: [u64; 4] = [4, 8, 12, 24];
/// The same for the memory of a computer whose graphics have all of it ([`Kind::Unified`]).
pub const MEMORY_STEPS: [u64; 4] = [8, 16, 24, 36];

/// From the one that takes least of the computer to the one that takes most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Low,
    Medium,
    High,
    VeryHigh,
    Ultra,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Low,
        Level::Medium,
        Level::High,
        Level::VeryHigh,
        Level::Ultra,
    ];

    /// As Preferences and the command line have it.
    pub fn key(self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::Medium => "medium",
            Level::High => "high",
            Level::VeryHigh => "very_high",
            Level::Ultra => "ultra",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.key() == key)
    }

    /// The next one that takes less.
    pub fn lower(self) -> Option<Self> {
        Self::ALL.into_iter().rev().find(|level| *level < self)
    }

    /// What [`Chosen::Auto`] is on `machine`.
    pub fn of(machine: Machine) -> Self {
        let steps = match machine.kind {
            Kind::Software => return Level::Low,
            // Graphics in the processor share what the computer has.
            Kind::Integrated if !sold_as(machine.ram, 16) => return Level::Low,
            Kind::Integrated => return Level::Medium,
            Kind::Card(own) => (own, CARD_STEPS),
            // All of its memory is the graphics' too.
            Kind::Unified => (machine.ram, MEMORY_STEPS),
        };
        let (has, from) = steps;
        Self::ALL[from.iter().filter(|least| sold_as(has, **least)).count()]
    }
}

/// Whether `bytes` are what is sold as `gb` GB or more. The system says up to a twentieth
/// less of it: 23.5 of a card with 24, 11.7 of one with 12.
fn sold_as(bytes: u64, gb: u64) -> bool {
    bytes / 19 * 20 >= gb * GIB
}

/// `bytes` in the GB a card or a computer is sold with ([`sold_as`]).
pub fn gb(bytes: u64) -> u64 {
    (bytes + GIB / 16 * 15) / GIB
}

/// What BAE draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// No graphics card: the processor does its work.
    Software,
    /// Graphics in the processor, which use the computer's memory.
    Integrated,
    /// A graphics card with so many bytes of its own.
    Card(u64),
    /// Apple's: processor and graphics share one fast memory.
    Unified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    pub kind: Kind,
    /// The computer's memory in bytes; 0: not known.
    pub ram: u64,
}

/// What the level decides. "At most" means what is kept or done beside the frame that is
/// being drawn: that one always gets what it needs, more slowly where there is too little.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// In percent of what the system gives BAE of the graphics memory ("Maximum GPU Memory
    /// Usage").
    pub percent: u32,
    /// And no more bytes than this. (`u64::MAX`: no such limit.)
    pub most: u64,
    /// Drawn layers and comps kept in the graphics memory ("GPU Preview Cache"): so many
    /// bytes in any case, and while there is room up to this part (1/n) of BAE's limit.
    pub drawn_least: u64,
    pub drawn_part: u64,
    /// Decoded footage nobody needs just now: up to this part (1/n) of BAE's limit.
    pub footage_part: u64,
    /// Decoders one movie may have open.
    pub decoders: usize,
    /// Frames of an export under way at once.
    pub frames: usize,
    /// Processes one plug-in draws in.
    pub plug_in_processes: usize,
    /// Pixels of a frame while it plays ([`Self::play_factor`]); 0: as many as it has.
    pub play_pixels: u64,
}

/// As it was before there were levels.
const USUAL: Limits = Limits {
    percent: 80,
    most: u64::MAX,
    drawn_least: 512 * MIB,
    drawn_part: 4,
    footage_part: 4,
    decoders: 6,
    frames: 3,
    plug_in_processes: 8,
    play_pixels: 0,
};

impl Limits {
    pub fn of(level: Level, machine: Machine) -> Self {
        // Memory that is the computer's too: programs and the preview's frames need it.
        let shared = match machine.kind {
            Kind::Card(_) => u64::MAX,
            _ if machine.ram == 0 => 2 * GIB,
            _ => gb(machine.ram) * GIB / 8,
        };
        match level {
            Level::Low => Limits {
                most: (3 * GIB).min(shared).max(GIB),
                drawn_least: 128 * MIB,
                drawn_part: 6,
                footage_part: 8,
                decoders: 2,
                plug_in_processes: 2,
                play_pixels: 960 * 540,
                ..USUAL
            },
            Level::Medium => Limits {
                most: (6 * GIB).min(shared.saturating_mul(2)),
                drawn_least: 256 * MIB,
                plug_in_processes: 4,
                play_pixels: 1920 * 1080,
                ..USUAL
            },
            Level::High => Limits {
                most: 10 * GIB,
                ..USUAL
            },
            Level::VeryHigh => Limits {
                most: 20 * GIB,
                drawn_least: GIB,
                ..USUAL
            },
            Level::Ultra => Limits {
                drawn_least: 2 * GIB,
                ..USUAL
            },
        }
    }

    /// The resolution a frame of so many pixels plays at: 1, a half (2), a quarter (4) or an
    /// eighth (8), the finest that is within [`Self::play_pixels`].
    pub fn play_factor(&self, width: u32, height: u32) -> u32 {
        let pixels = u64::from(width) * u64::from(height);
        let fits = |n: &u32| pixels / u64::from(n * n) <= self.play_pixels;
        match self.play_pixels {
            0 => 1,
            _ => [1, 2, 4].into_iter().find(fits).unwrap_or(8),
        }
    }
}

/// What the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// The one for this computer ([`Level::of`]).
    Auto,
    Level(Level),
    /// Numbers of their own. What Preferences do not show of them is as with [`Self::Auto`].
    Custom(Custom),
}

/// The numbers Preferences show, each for itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Custom {
    pub percent: u32,
    pub drawn_least: u64,
    pub decoders: usize,
    pub frames: usize,
    pub plug_in_processes: usize,
    pub play_pixels: u64,
}

struct State {
    chosen: Chosen,
    /// Not known before the device is made.
    machine: Option<Machine>,
}

static STATE: RwLock<State> = RwLock::new(State {
    chosen: Chosen::Auto,
    machine: None,
});

/// Before the device is made: what it is made on.
pub(crate) fn on(machine: Machine) {
    STATE.write().machine = Some(machine);
    tracing::info!(?machine, level = level().key(), "performance level");
}

/// Preferences, or the command line for its run.
pub fn choose(chosen: Chosen) {
    STATE.write().chosen = chosen;
}

pub fn chosen() -> Chosen {
    static SET: std::sync::OnceLock<Option<Level>> = std::sync::OnceLock::new();
    let set = SET.get_or_init(|| Level::from_key(&std::env::var(LEVEL_ENV).ok()?));
    set.map_or_else(|| STATE.read().chosen, Chosen::Level)
}

/// What BAE draws with, once it does.
pub fn machine() -> Option<Machine> {
    STATE.read().machine
}

/// The one [`Chosen::Auto`] is on this computer. (Before the device is made nothing is known
/// of it.)
pub fn automatic() -> Level {
    machine().map_or(Level::High, Level::of)
}

/// The level in effect; with numbers of the user's own the one that is right for the
/// computer.
pub fn level() -> Level {
    match chosen() {
        Chosen::Level(level) => level,
        _ => automatic(),
    }
}

/// What `level` decides on this computer; `None`: [`Chosen::Auto`].
pub fn limits(level: Option<Level>) -> Limits {
    match (machine(), level) {
        (Some(machine), level) => Limits::of(level.unwrap_or(Level::of(machine)), machine),
        (None, None) => USUAL,
        (None, Some(level)) => {
            let kind = Kind::Card(8 * GIB);
            Limits::of(level, Machine { kind, ram: 0 })
        }
    }
}

/// So many exports are under way ([`exporting`]).
static EXPORTS: AtomicUsize = AtomicUsize::new(0);

/// While it lives a film is made, which no performance level has a part in: a layer that is
/// drawn again because its picture had to go may be off by the last bit, and with less to
/// have that happens elsewhere.
#[derive(Debug)]
pub struct Exporting(());

/// From now on ([`Exporting`]).
#[must_use]
pub fn exporting() -> Exporting {
    EXPORTS.fetch_add(1, Ordering::Relaxed);
    Exporting(())
}

impl Drop for Exporting {
    fn drop(&mut self) {
        EXPORTS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The numbers in effect. Costs next to nothing.
pub fn now() -> Limits {
    in_effect(chosen(), exports())
}

/// Whether an export is under way ([`exporting`]).
pub fn exports() -> bool {
    EXPORTS.load(Ordering::Relaxed) > 0
}

fn in_effect(chosen: Chosen, exports: bool) -> Limits {
    match chosen {
        // (How many at once: the user's own numbers count.)
        Chosen::Custom(own) if exports => Limits {
            frames: own.frames.max(1),
            plug_in_processes: own.plug_in_processes.max(1),
            ..USUAL
        },
        _ if exports => USUAL,
        Chosen::Auto => limits(None),
        Chosen::Level(level) => limits(Some(level)),
        Chosen::Custom(own) => Limits {
            percent: own.percent,
            most: u64::MAX,
            drawn_least: own.drawn_least,
            decoders: own.decoders.max(1),
            frames: own.frames.max(1),
            plug_in_processes: own.plug_in_processes.max(1),
            play_pixels: own.play_pixels,
            ..limits(None)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(mib: u64) -> Machine {
        Machine {
            kind: Kind::Card(mib * MIB),
            ram: 32 * GIB,
        }
    }

    fn with(kind: Kind, ram: u64) -> Machine {
        let ram = ram * GIB;
        Machine { kind, ram }
    }

    /// Cards as they say their size: an MX150, a GTX 1650, an RTX 4060, a 3080, a 4070, a
    /// 4080 and a 5090.
    #[test]
    fn a_card_gets_the_level_for_its_memory() {
        use Level::*;
        let level = |mib| Level::of(card(mib));
        assert_eq!(
            [2007, 3072, 3985, 6144, 8188, 10_240, 12_282, 16_376, 24_455].map(level),
            [
                Low, Low, Medium, Medium, High, High, VeryHigh, VeryHigh, Ultra
            ]
        );
        assert_eq!(Level::of(with(Kind::Software, 128)), Low);
        assert_eq!(
            [8, 16, 64].map(|ram| Level::of(with(Kind::Integrated, ram))),
            [Low, Medium, Medium]
        );
        assert_eq!(
            [8, 16, 18, 24, 32, 36, 64].map(|ram| Level::of(with(Kind::Unified, ram))),
            [Medium, High, High, VeryHigh, VeryHigh, Ultra, Ultra]
        );
    }

    /// Films are made with the same numbers whatever the level; the user's own ones count.
    #[test]
    fn no_level_has_a_part_in_an_export() {
        for level in Level::ALL {
            assert_eq!(in_effect(Chosen::Level(level), true), USUAL);
        }
        assert_eq!(in_effect(Chosen::Auto, true), USUAL);
        let low = in_effect(Chosen::Level(Level::Low), false);
        assert!(low.most < USUAL.most && low.plug_in_processes < USUAL.plug_in_processes);
        let own = Chosen::Custom(Custom {
            percent: 30,
            drawn_least: 0,
            decoders: 1,
            frames: 2,
            plug_in_processes: 1,
            play_pixels: 1,
        });
        let now = in_effect(own, true);
        assert_eq!((now.frames, now.plug_in_processes), (2, 1));
        assert_eq!(
            (now.percent, now.drawn_least),
            (USUAL.percent, USUAL.drawn_least)
        );
        assert_eq!(in_effect(own, false).percent, 30);
    }

    /// What `nvidia-smi` and what Windows say of a card sold with 8 GB.
    #[test]
    fn a_card_of_8_gb_is_one() {
        for mib in [8192, 8188, 7957] {
            assert_eq!(Level::of(card(mib)), Level::High, "{mib}");
            assert_eq!(gb(mib * MIB), 8, "{mib}");
        }
    }

    /// The same with 12 GB.
    #[test]
    fn a_card_of_12_gb_is_one() {
        for mib in [12_288, 12_282, 12_010] {
            assert_eq!(Level::of(card(mib)), Level::VeryHigh, "{mib}");
            assert_eq!(gb(mib * MIB), 12, "{mib}");
        }
    }

    /// The same with 24 GB; what a 5090 D v2 says is the last.
    #[test]
    fn a_card_of_24_gb_is_one() {
        for mib in [24_576, 24_455, 24_035] {
            assert_eq!(Level::of(card(mib)), Level::Ultra, "{mib}");
            assert_eq!(gb(mib * MIB), 24, "{mib}");
        }
    }

    /// A higher level never takes less of anything, and from the third on it is at least what
    /// everybody had before there were levels.
    #[test]
    fn a_higher_level_takes_no_less() {
        for machine in [
            card(8188),
            with(Kind::Integrated, 16),
            with(Kind::Unified, 16),
        ] {
            let all = Level::ALL.map(|level| Limits::of(level, machine));
            for two in all.windows(2) {
                let (a, b) = (two[0], two[1]);
                assert!(a.percent <= b.percent && a.most <= b.most, "{a:?} {b:?}");
                assert!(a.drawn_least <= b.drawn_least && a.drawn_part >= b.drawn_part);
                assert!(a.footage_part >= b.footage_part && a.decoders <= b.decoders);
                assert!(a.frames <= b.frames && a.plug_in_processes <= b.plug_in_processes);
                assert!(a.play_factor(3840, 2160) >= b.play_factor(3840, 2160));
            }
            let high = all[2];
            assert_eq!((high.percent, high.decoders, high.frames), (80, 6, 3));
            assert_eq!((high.plug_in_processes, high.play_pixels), (8, 0));
        }
    }

    #[test]
    fn a_frame_plays_no_larger_than_the_level_says() {
        let factor = |level, w, h| Limits::of(level, card(8188)).play_factor(w, h);
        let low = |w, h| factor(Level::Low, w, h);
        assert_eq!([low(640, 360), low(1280, 720), low(1920, 1080)], [1, 2, 2]);
        assert_eq!(
            [low(1080, 1920), low(3840, 2160), low(7680, 4320)],
            [2, 4, 8]
        );
        let medium = |w, h| factor(Level::Medium, w, h);
        assert_eq!(
            [medium(1920, 1080), medium(3840, 2160), medium(7680, 4320)],
            [1, 2, 4]
        );
        assert_eq!(factor(Level::High, 7680, 4320), 1);
    }

    /// Graphics that use the computer's memory leave most of it to everything else.
    #[test]
    fn the_computers_memory_is_not_used_up() {
        let most = |level, ram| Limits::of(level, with(Kind::Integrated, ram)).most;
        assert_eq!(
            [8, 16, 64].map(|ram| most(Level::Low, ram)),
            [GIB, 2 * GIB, 3 * GIB]
        );
        assert_eq!(most(Level::Medium, 16), 4 * GIB);
        assert_eq!(Limits::of(Level::Low, card(24_455)).most, 3 * GIB);
    }

    #[test]
    fn levels_have_names_and_an_order() {
        for level in Level::ALL {
            assert_eq!(Level::from_key(level.key()), Some(level));
        }
        assert_eq!(Level::from_key("auto"), None);
        assert_eq!(Level::Ultra.lower(), Some(Level::VeryHigh));
        assert_eq!(Level::Low.lower(), None);
    }
}

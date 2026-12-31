//! What Vulkan says of the graphics card's memory, for [`crate::memory`].

use bae_gpu::level::Kind;

use crate::memory::OnTheCard;

/// This process's use of the memory of the GPU it renders on, and what it may have of it now.
/// Graphics without any of their own have the computer's: then with what else the process has
/// there. `None` before the GPU is known.
pub(crate) fn video_memory() -> Option<crate::GpuMemory> {
    let kind = bae_gpu::level::machine()?.kind;
    let memory = bae_gpu::card_memory()?;
    let process = || bae_platform::memory::resident_bytes().unwrap_or_default();
    Some(crate::GpuMemory {
        used: memory.used,
        // (0 where others have all of a card: something is drawn, in the computer's memory.)
        budget: memory.budget.max(memory.least).max(1),
        total: memory.total,
        beside: match kind {
            Kind::Card(_) => None,
            // What the processor draws with is the process's like everything else.
            Kind::Software => Some(process().saturating_sub(memory.used)),
            Kind::Integrated | Kind::Unified => Some(process()),
        },
    })
}

/// The rendering GPU's own memory, and what all programs together leave of it. (What Linux moves
/// out of a card for others comes back by itself.) `None`: a GPU without memory of its own.
pub(crate) fn on_the_card() -> Option<OnTheCard> {
    if !matches!(bae_gpu::level::machine()?.kind, Kind::Card(_)) {
        return None;
    }
    let memory = bae_gpu::card_memory()?;
    Some(OnTheCard {
        total: memory.total,
        free: memory.budget.saturating_sub(memory.used),
        away: 0,
    })
}

/// What all programs together leave of the rendering GPU's own memory.
pub(crate) fn free_on_the_card() -> Option<u64> {
    on_the_card().map(|card| card.free)
}

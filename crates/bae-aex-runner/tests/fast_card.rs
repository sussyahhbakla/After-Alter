//! Drivers read from the runner's file that it wants the fast graphics card.

#![cfg(windows)]

use libloading::os::windows::Library;

#[test]
fn the_runner_asks_for_the_fast_graphics_card() {
    /// Neither its code runs nor what it needs is loaded.
    const DONT_RESOLVE_DLL_REFERENCES: u32 = 1;
    let runner = env!("CARGO_BIN_EXE_bae-aex-runner");
    // SAFETY: only read.
    let file = unsafe { Library::load_with_flags(runner, DONT_RESOLVE_DLL_REFERENCES) }.unwrap();
    for name in [
        "NvOptimusEnablement",
        "AmdPowerXpressRequestHighPerformance",
    ] {
        // SAFETY: a number in the file.
        let wants = unsafe { **file.get::<*const u32>(name.as_bytes()).unwrap() };
        assert_eq!(wants, 1, "{name}");
    }
}

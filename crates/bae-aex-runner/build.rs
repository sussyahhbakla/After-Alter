//! Windows: what the drivers of graphics cards read from the runner's file is exported from it
//! (`fast_card` in `src/main.rs`). How its file is laid out for Wine.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let is = |what: &str, value: &str| std::env::var(what).is_ok_and(|v| v == value);
    if is("CARGO_CFG_TARGET_OS", "windows") && is("CARGO_CFG_TARGET_ENV", "msvc") {
        for name in [
            "NvOptimusEnablement",
            "AmdPowerXpressRequestHighPerformance",
        ] {
            println!("cargo:rustc-link-arg-bins=/EXPORT:{name},DATA");
        }
    }
    // The one that runs in Wine: Wine maps only what begins at a whole page of the file, so that
    // all runners share it, and reads the rest into the memory of each.
    if is("CARGO_CFG_TARGET_OS", "windows") && is("CARGO_CFG_TARGET_ENV", "gnu") {
        println!("cargo:rustc-link-arg-bins=-Wl,--file-alignment,4096");
    }
}

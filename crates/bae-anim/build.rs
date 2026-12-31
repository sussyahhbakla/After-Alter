//! The expression engine's JavaScript prelude.
//! Deflated into `$OUT_DIR` (the executable keeps them compressed; they are
//! inflated once at run time). 2026-12-20 size cleanup.

#[path = "../bae-script/build_js.rs"]
mod build_js;

/// Output file and the sources joined into it (with a newline between them).
const SCRIPTS: &[(&str, &[&str])] = &[("prelude.js.deflate", &["src/expr/prelude.js"])];

fn main() {
    build_js::pack(SCRIPTS);
}

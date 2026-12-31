//! The After Effects bridge scripts written into exported .jsx files.
//! Deflated into `$OUT_DIR` (the executable keeps them compressed; they are
//! inflated once at run time). 2026-12-20 size cleanup.

#[path = "../bae-script/build_js.rs"]
mod build_js;

/// Output file and the sources joined into it (with a newline between them).
const SCRIPTS: &[(&str, &[&str])] = &[
    (
        "bae-export.jsx.deflate",
        &["../../bridges/ae/bae-export.jsx"],
    ),
    (
        "bae-import.jsx.deflate",
        &["../../bridges/ae/bae-import.jsx"],
    ),
];

fn main() {
    build_js::pack(SCRIPTS);
}

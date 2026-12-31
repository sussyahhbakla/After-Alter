//! The AE object model scripts run in QuickJS (`HOST_JS`).
//! Deflated into `$OUT_DIR` (the executable keeps them compressed; they are
//! inflated once at run time). 2026-12-20 size cleanup.

mod build_js;

/// Output file and the sources joined into it (with a newline between them).
const SCRIPTS: &[(&str, &[&str])] = &[
    ("xmp.js.deflate", &["src/xmp.js"]),
    (
        "host.js.deflate",
        &[
            "src/prelude.js",
            "src/scriptui.js",
            "src/project_services.js",
            "src/property_data.js",
            "src/fonts.js",
            "src/text_ranges.js",
            "src/essential.js",
            "src/puppet.js",
            "src/globals.js",
            "src/members.js",
            "src/names.js",
        ],
    ),
];

fn main() {
    build_js::pack(SCRIPTS);
}

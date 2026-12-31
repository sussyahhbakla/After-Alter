//! The scripts a CEP panel page gets before its own (bridge, CEP and Node shims).
//! Deflated into `$OUT_DIR` (the executable keeps them compressed; they are
//! inflated once at run time). 2026-12-20 size cleanup.

#[path = "../bae-script/build_js.rs"]
mod build_js;

/// Output file and the sources joined into it (with a newline between them).
const SCRIPTS: &[(&str, &[&str])] = &[
    ("bridge.js.deflate", &["src/bridge.js"]),
    ("cep.js.deflate", &["src/cep.js"]),
    ("node.js.deflate", &["src/node.js", "src/node_more.js"]),
];

fn main() {
    build_js::pack(SCRIPTS);
}

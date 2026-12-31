//! Source positions and literal contents in the scripts embedded by build.rs.
#[path = "../build_js.rs"]
mod build_js;

use build_js::compact;

#[test]
fn keep_lines_literals_and_notices() {
    assert_eq!(
        compact("  // notes with `quotes`\r\n\tvar a = '//'; // keep\n  \n // end"),
        "\r\nvar a = '//'; // keep\n\n"
    );
    for source in [
        "const s = `one\n  // two\n  three`;\n",
        "const s = 'one\\\n  // two';",
        "  // Copyright 2025\n  // All rights reserved\n",
        "/* SPDX-License-Identifier: MIT */\n  // notice\n",
        "  //! keep\n//# sourceURL=bridge.js\n//@cc_on",
        "/* a block\n  // */\n",
        "// a comment\u{2028}var a = 1;",
        "  var x = 1;\u{2028}  var y = 2;",
    ] {
        assert_eq!(compact(source), source);
    }
}

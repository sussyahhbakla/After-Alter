//! Pack the application's own JavaScript, preserving the original line numbers.
//! Include this from build.rs, as for bae-gpu's build_pack.rs.

/// Empty ordinary comment lines and remove indentation only where a line starts in code.
/// Keep notices verbatim, including all the lines following a copyright or license tag.
/// A template or line continuation may span arbitrary lines. Leave that suffix untouched
/// instead of trying to distinguish JS strings, regular expressions and template nesting.
pub fn compact(source: &str) -> String {
    let lower = source.to_ascii_lowercase();
    if [
        "copyright",
        "license",
        "licence",
        "spdx",
        "©",
        "@preserve",
        "all rights reserved",
    ]
    .iter()
    .any(|tag| lower.contains(tag))
    {
        return source.to_owned();
    }

    let mut output = String::with_capacity(source.len());
    let mut block = false;
    let mut remaining = source;
    for line in source.split_inclusive('\n') {
        let body = line
            .strip_suffix("\r\n")
            .or_else(|| line.strip_suffix('\n'))
            .unwrap_or(line);
        let code = body.trim_start_matches([' ', '\t']);
        if body.contains(['\r', '\u{2028}', '\u{2029}']) {
            output.push_str(remaining);
            break;
        }
        if block || code.starts_with("/*") {
            if let Some((_, tail)) = code.split_once("*/") {
                if !tail.trim().is_empty() {
                    output.push_str(remaining);
                    break;
                }
                block = false;
            } else {
                block = true;
            }
            output.push_str(line);
        } else if let Some(comment) = code.strip_prefix("//") {
            if comment.starts_with(['!', '#', '@', '/']) {
                output.push_str(line);
            } else {
                output.push_str(&line[body.len()..]);
            }
        } else if code.contains('`')
            || body.ends_with('\\')
            || code
                .rsplit_once("/*")
                .is_some_and(|(_, tail)| !tail.contains("*/"))
        {
            output.push_str(remaining);
            break;
        } else {
            output.push_str(&line[body.len() - code.len()..]);
        }
        remaining = &remaining[line.len()..];
    }
    output
}

/// Join scripts in their original order with one extra newline between files.
#[cfg(not(test))]
pub fn pack(scripts: &[(&str, &[&str])]) {
    use std::{fs, io::Write as _, path::PathBuf};
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-changed=../bae-script/build_js.rs");
    for (name, sources) in scripts {
        let mut deflate =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        for (i, source) in sources.iter().enumerate() {
            println!("cargo:rerun-if-changed={source}");
            if i > 0 {
                deflate.write_all(b"\n").unwrap();
            }
            let text = fs::read_to_string(source).expect("read script");
            deflate
                .write_all(compact(&text).as_bytes())
                .expect("deflate");
        }
        fs::write(out.join(name), deflate.finish().expect("deflate")).expect("write");
    }
}

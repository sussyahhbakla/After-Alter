//! The files a package can have, by their names: what a plug-in has a use for, and what every
//! system can have.

/// What `bae plugin pack` writes beside a package.
pub const NOTE: &str = "bae-plugin.json";
/// (Windows has 260 for the whole path.)
const LONGEST_NAME: usize = 140;

/// What a plug-in has a use for. A program is none of it, nor is a script nobody can read.
const EXTENSIONS: &[&str] = &[
    "toml",
    "json",
    "wgsl",
    "js",
    "mjs",
    "html",
    "css",
    "jsx", // what BAE reads
    "baepreset",
    "ffx",
    "bae",
    "baez",
    "cube",
    "3dl", // what is used as it is
    "png",
    "jpg",
    "jpeg",
    "webp",
    "svg",
    "md",
    "txt", // what people look at
];
const WITHOUT_EXTENSION: &[&str] = &[
    "license",
    "licence",
    "copying",
    "notice",
    "readme",
    "authors",
    "changelog",
];

/// Whether systems put it there, not the author, or `bae plugin pack` did.
pub fn is_litter(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with('.')
        || ["__macosx", "thumbs.db", "desktop.ini", NOTE].contains(&name.as_str())
        || name.ends_with(".baeplugin")
}

/// Whether a plug-in has a use for a file of this name.
pub fn has_a_use(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    match name.rsplit_once('.') {
        Some((_, ext)) => EXTENSIONS.contains(&ext),
        None => WITHOUT_EXTENSION.contains(&name.as_str()),
    }
}

/// Whether it is the text of the licence.
pub fn is_license(path: &str) -> bool {
    let name = path.to_lowercase();
    ["license", "licence", "copying"]
        .iter()
        .any(|start| name.starts_with(start))
}

/// Whether every system can have a file of this name.
pub fn is_plain(path: &str) -> bool {
    let device = |name: &str| {
        let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
        let port = |s: &str| {
            (stem.strip_prefix(s)).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        };
        ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || port("com") || port("lpt")
    };
    crate::id::check_package_path(path).is_ok()
        && path.chars().count() <= LONGEST_NAME
        && path.split('/').all(|name| {
            !name.ends_with(['.', ' '])
                && !name.contains(['<', '>', '"', '|', '?', '*'])
                && !name.contains(char::is_control)
                && !device(name)
        })
}

//! Where BAE is on the web. Every address the program opens is made from these, and
//! BetterEffects' page (README.en.md) has the same ones (`the_front_page_has_the_same_links`).

use std::path::{Path, PathBuf};

/// The project: its code, issues and releases. (GitHub leads the addresses that 0.2.6 and older
/// versions have here, as long as no new repository takes the name in them.)
pub const REPOSITORY: &str = "https://github.com/FELIXDAD/BetterEffects";
/// Whether rimlight.studio has the downloads. With `false` nothing in BAE names it as a place
/// to get BAE from, and nobody asks it for new versions: this is all there is to change.
const SITE_HAS_DOWNLOADS: bool = false;
/// The downloads at the maker's own site, where it has them.
pub const DOWNLOADS: Option<&str> = match SITE_HAS_DOWNLOADS {
    true => Some("https://rimlight.studio/docs/bae/#download"),
    false => None,
};
/// The same releases as at GitHub, for a BAE that brings itself up to date where GitHub cannot
/// be reached.
pub const OTHER_RELEASES: Option<&str> = match SITE_HAS_DOWNLOADS {
    true => Some("https://rimlight.studio/bae/releases"),
    false => None,
};
/// The license, as the project has it.
pub const LICENSE: &str = "https://github.com/FELIXDAD/BetterEffects/blob/main/LICENSE";
/// The maker's own site. (Their other pages: `MAKER` in `apps/bae/src/ui/about.rs`.)
pub const SITE: &str = "https://rimlight.studio/";
/// What BAE is, shown in a few minutes (Bilibili, in Chinese).
pub const VIDEO: &str = "https://www.bilibili.com/video/BV1cbSGz1EgS";
/// The group of users on QQ: its name, its number, and what its picture
/// (`assets/about/qq-group-1.png`) says to a camera.
pub const QQ_GROUP_NAME: &str = "BAE 交流 1 群";
pub const QQ_GROUP: &str = "1141870662";
pub const JOIN_QQ_GROUP: &str = "https://qm.qq.com/q/wgpptdayJM";

/// How a plug-in is handed in to the plug-in market: the guide in the language with this BCP 47
/// tag, or in English where nobody translated it.
pub fn plug_in_guide(tag: &str) -> String {
    let file = match tag {
        "zh-CN" => "market.md",
        _ => "market.en.md",
    };
    format!("{REPOSITORY}/blob/main/docs/plugins/{file}")
}

/// The downloads at GitHub, of `version` (what is new in it is there, too) or the newest one.
pub fn github_downloads(version: Option<&str>) -> String {
    match version {
        Some(version) => format!("{REPOSITORY}/releases/tag/v{version}"),
        None => format!("{REPOSITORY}/releases/latest"),
    }
}

/// Whether the project takes reports of problems of this program. Not where the build is not its
/// own: there a report is shown, to be copied, and goes nowhere by itself.
pub const TAKES_REPORTS: bool = crate::SELF_UPDATE;

/// A new issue with `text` in it, for the user to go on with. Nothing is sent before they do.
pub fn new_issue(text: &str) -> String {
    let mut url = format!("{REPOSITORY}/issues/new?body=");
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                url.push(char::from(byte));
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

/// A page of the documentation, `path` in `docs/`.
pub fn docs(path: &str) -> String {
    format!("{REPOSITORY}/blob/dev/docs/{path}")
}

/// What Help opens: the page `manual` of the English manual (`docs/user/en`) where it came with BAE
/// (`cargo xtask manual`), else `docs`, a page of the documentation in Chinese. `tag` is the language
/// of the interface (BCP 47).
pub fn help(manual: &str, docs: &str, tag: &str) -> PathBuf {
    let folder = || crate::AppDirs::resolve().ok()?.shipped("manual");
    let folder = if tag == "zh-CN" { None } else { folder() };
    page_of(folder.as_deref(), manual).unwrap_or_else(|| self::docs(docs).into())
}

fn page_of(manual: Option<&Path>, page: &str) -> Option<PathBuf> {
    let page = manual?.join(format!("{page}.html"));
    page.is_file().then_some(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (README.md is the page of this copy. The group of users is only on the Chinese page of
    /// BetterEffects, which is not here.)
    #[test]
    fn the_front_page_has_the_same_links() {
        let page = include_str!("../../../README.en.md");
        for link in [REPOSITORY, SITE, VIDEO] {
            assert!(page.contains(link), "README.en.md has no {link}");
        }
        assert!(LICENSE.starts_with(REPOSITORY));
    }

    #[test]
    fn help_is_on_this_computer_where_it_came_with_bae() {
        let manual = tempfile::tempdir().unwrap();
        let index = manual.path().join("index.html");
        std::fs::write(&index, "").unwrap();
        assert_eq!(page_of(Some(manual.path()), "index"), Some(index));
        assert_eq!(page_of(Some(manual.path()), "preview"), None);
        assert_eq!(page_of(None, "index"), None);
        // (None is beside the program that runs the tests.)
        for tag in ["en", "zh-CN"] {
            let page = help("index", "user/README.md", tag);
            assert_eq!(page, Path::new(&docs("user/README.md")));
        }
    }

    #[test]
    fn an_issue_begins_with_its_text() {
        let url = new_issue("a b&c=100 %\n系统");
        let text = url.split_once("?body=").unwrap().1;
        assert_eq!(text, "a%20b%26c%3D100%20%25%0A%E7%B3%BB%E7%BB%9F");
    }
}

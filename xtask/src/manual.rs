//! `cargo xtask manual`: the English manual (`docs/user/en`) as pages for a browser, without
//! scripts and without anything from the internet. The Linux package has them beside the program
//! (`dist.rs`), where Help opens them (`bae_platform::links::help`).
//!
//! `index.md` is the table of contents, too: each page is linked from it, under one of its headings.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::util;

/// Where the pages are written.
pub const PAGES: &str = "docs/user/en";
/// The page with all the others in it: a browser looks for a word only on the page it shows.
const ALL: &str = "all";
const STYLE: &str = include_str!("manual.css");

pub fn run(args: Vec<String>) -> Result<()> {
    let ws = util::Workspace::load()?;
    let to = match &args[..] {
        [] => ws.target_directory.join("manual"),
        [flag, folder] if flag == "--out" => folder.into(),
        _ => bail!("usage: cargo xtask manual [--out FOLDER]"),
    };
    let count = make(&ws.workspace_root.join(PAGES), &to)?;
    println!("{count} pages: {}", to.join("index.html").display());
    Ok(())
}

/// Makes the pages of the folder `from`, and nothing else is in the folder `to` then. Says how many
/// there are. (A folder with something else in it stays as it is.)
pub fn make(from: &Path, to: &Path) -> Result<usize> {
    let manual = Manual::read(from)?;
    let mut old = Vec::new();
    for entry in fs::read_dir(to).into_iter().flatten() {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "html") {
            bail!(
                "{} is not one of the manual's pages: give a folder for them alone",
                path.display()
            );
        }
        old.push(path);
    }
    for path in old {
        fs::remove_file(&path).with_context(|| format!("failed to remove {}", path.display()))?;
    }
    fs::create_dir_all(to).with_context(|| format!("failed to create {}", to.display()))?;
    let write = |name: &str, title: &str, body: &str| {
        let file = to.join(format!("{name}.html"));
        fs::write(&file, manual.file(name, title, body))
            .with_context(|| format!("failed to write {}", file.display()))
    };
    let mut all = String::new();
    for page in &manual.pages {
        write(&page.name, &page.title, &page.html(false))?;
        let (name, body) = (&page.name, page.html(true));
        all += &format!("<section id=\"{name}\">\n{body}</section>\n");
    }
    write(ALL, "All on one page", &all)?;
    Ok(manual.pages.len())
}

struct Manual {
    /// In the order of the table of contents.
    pages: Vec<Page>,
    /// Each heading of it with the names of the pages under it.
    contents: Vec<(String, Vec<String>)>,
}

impl Manual {
    fn read(from: &Path) -> Result<Self> {
        let mut texts = BTreeMap::new();
        let folder = fs::read_dir(from).with_context(|| format!("no {}", from.display()))?;
        for entry in folder {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "md") {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                texts.insert(name.into_owned(), fs::read_to_string(&path)?);
            }
        }
        let index = texts.get("index").context("the manual has no index.md")?;
        let contents = contents(index);
        let mut pages = Vec::new();
        let listed = contents.iter().flat_map(|(_, names)| names.clone());
        for name in std::iter::once("index".to_owned()).chain(listed) {
            let text = texts.remove(&name);
            let text = text.with_context(|| format!("index.md lists {name}.md: no such page"))?;
            pages.push(Page::new(name, text)?);
        }
        if let Some(name) = texts.keys().next() {
            bail!("index.md does not list {name}.md: nobody would find it");
        }
        let manual = Self { pages, contents };
        manual.check_links()?;
        Ok(manual)
    }

    fn check_links(&self) -> Result<()> {
        let mut places = HashSet::new();
        for page in &self.pages {
            places.insert(page.name.clone());
            let headings = headings(&events(&page.text)).into_iter();
            places.extend(headings.map(|h| format!("{}#{}", page.name, h.name)));
        }
        let mut dead = Vec::new();
        for page in &self.pages {
            for event in events(&page.text) {
                if let Event::Start(Tag::Link { dest_url, .. }) = &event
                    && let Some(link) = Link::of(dest_url)
                    && !places.contains(&link.place(&page.name))
                {
                    dead.push(format!("{}.md: {dest_url}", page.name));
                }
            }
        }
        if !dead.is_empty() {
            bail!("links that lead nowhere:\n{}", dead.join("\n"));
        }
        Ok(())
    }

    /// The whole file of the page `name`: beside `body` the list of all pages.
    fn file(&self, name: &str, title: &str, body: &str) -> String {
        let line = |to: &str, title: &str| {
            let here = if to == name {
                " aria-current=\"page\""
            } else {
                ""
            };
            format!(
                "<li><a href=\"{to}.html\"{here}>{}</a></li>\n",
                escaped(title)
            )
        };
        let mut list = format!("<ul>\n{}", line("index", "Contents"));
        list += &line(ALL, "All on one page, to search");
        for (heading, names) in &self.contents {
            list += &format!("</ul>\n<h2>{}</h2>\n<ul>\n", escaped(heading));
            for page in self.pages.iter().filter(|p| names.contains(&p.name)) {
                list += &line(&page.name, &page.title);
            }
        }
        let title = match name {
            "index" => title.to_owned(),
            _ => format!("{title} – BetterEffects"),
        };
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <title>{}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n\
             <nav>\n{list}</ul>\n</nav>\n<main>\n{body}</main>\n</body>\n</html>\n",
            escaped(&title)
        )
    }
}

struct Page {
    /// `linux` for `linux.md`.
    name: String,
    /// Its first heading.
    title: String,
    text: String,
}

impl Page {
    fn new(name: String, text: String) -> Result<Self> {
        let events = events(&text);
        for event in &events {
            // (Comments are for whoever writes the pages.)
            if let Event::Html(html) | Event::InlineHtml(html) = event
                && !(html.trim_start().starts_with("<!--") && html.trim_end().ends_with("-->"))
            {
                bail!("{name}.md has HTML in it, which the pages do not take: {html}");
            }
        }
        let title = headings(&events).into_iter().next();
        let title = title.filter(|h| h.level == HeadingLevel::H1);
        let title = title.with_context(|| format!("{name}.md does not begin with its title"))?;
        Ok(Self {
            name,
            title: title.text,
            text,
        })
    }

    /// What it says, for its own file or as a part of the page with everything (`in_all`).
    fn html(&self, in_all: bool) -> String {
        let events = events(&self.text);
        let mut headings = headings(&events).into_iter();
        let mut shown = Vec::with_capacity(events.len());
        for mut event in events {
            match &mut event {
                Event::Html(_) | Event::InlineHtml(_) => continue,
                Event::Start(Tag::Heading { id, .. }) => {
                    let heading = headings.next().map(|h| h.name);
                    let link = Link {
                        page: None,
                        heading: heading.as_deref(),
                    };
                    let address = link.address(&self.name, in_all);
                    *id = Some(address.trim_start_matches('#').to_owned().into());
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    if let Some(link) = Link::of(dest_url) {
                        *dest_url = link.address(&self.name, in_all).into();
                    }
                }
                // (One that is too wide is moved sideways by itself, without the page.)
                Event::Start(Tag::Table(_)) => {
                    shown.push(Event::Html("<div class=\"table\">\n".into()));
                }
                _ => {}
            }
            let table_ends = event == Event::End(TagEnd::Table);
            shown.push(event);
            if table_ends {
                shown.push(Event::Html("</div>\n".into()));
            }
        }
        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, shown.into_iter());
        html
    }
}

/// To another place of the manual: `page.md`, `page.md#heading` or `#heading`.
struct Link<'a> {
    page: Option<&'a str>,
    heading: Option<&'a str>,
}

impl<'a> Link<'a> {
    /// `None` for a place on the web.
    fn of(address: &'a str) -> Option<Self> {
        if address.contains("://") {
            return None;
        }
        let (page, heading) = match address.split_once('#') {
            Some((page, heading)) => (page, Some(heading)),
            None => (address, None),
        };
        let page = Some(page.strip_suffix(".md").unwrap_or(page)).filter(|p| !p.is_empty());
        Some(Self { page, heading })
    }

    /// Where it leads to from the page `from`: `page` or `page#heading`.
    fn place(&self, from: &str) -> String {
        let page = self.page.unwrap_or(from);
        match self.heading {
            Some(heading) => format!("{page}#{heading}"),
            None => page.to_owned(),
        }
    }

    /// The same for a browser. In the page with everything a page is a place of that name, and its
    /// headings have its name before their own.
    fn address(&self, from: &str, in_all: bool) -> String {
        if in_all {
            return format!("#{}", self.place(from).replace('#', "--"));
        }
        let page = self.page.map(|page| format!("{page}.html"));
        let heading = self.heading.map(|heading| format!("#{heading}"));
        page.unwrap_or_default() + &heading.unwrap_or_default()
    }
}

struct Heading {
    level: HeadingLevel,
    text: String,
    /// What links call it, as at GitHub.
    name: String,
}

fn events(text: &str) -> Vec<Event<'_>> {
    Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).collect()
}

fn headings(events: &[Event<'_>]) -> Vec<Heading> {
    let mut found: Vec<Heading> = Vec::new();
    let mut open = None;
    for event in events {
        match event {
            Event::Start(Tag::Heading { level, .. }) => open = Some((*level, String::new())),
            Event::Text(part) | Event::Code(part) => {
                if let Some((_, text)) = &mut open {
                    text.push_str(part);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                let Some((level, text)) = open.take() else {
                    continue;
                };
                let kept = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
                let name: String = text.to_lowercase().chars().filter(kept).collect();
                let name = name.replace(' ', "-");
                let same = |n: &str| found.iter().any(|h: &Heading| h.name == n);
                let name = match same(&name) {
                    true => (1..)
                        .map(|n| format!("{name}-{n}"))
                        .find(|n| !same(n))
                        .unwrap_or_default(),
                    false => name,
                };
                found.push(Heading { level, text, name });
            }
            _ => {}
        }
    }
    found
}

/// The headings of the table of contents that have pages under them, and which.
fn contents(index: &str) -> Vec<(String, Vec<String>)> {
    let events = events(index);
    let mut headings = headings(&events).into_iter();
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    for event in &events {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                let text = headings.next().map(|h| h.text);
                found.push((text.unwrap_or_default(), Vec::new()));
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                let Some(Link {
                    page: Some(page),
                    heading: None,
                }) = Link::of(dest_url)
                else {
                    continue;
                };
                let known = found
                    .iter()
                    .any(|(_, names)| names.iter().any(|n| n == page));
                if let Some((_, names)) = found.last_mut().filter(|_| !known) {
                    names.push(page.to_owned());
                }
            }
            _ => {}
        }
    }
    found.retain(|(_, names)| !names.is_empty());
    found
}

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(pages: &[(&str, &str)]) -> Result<tempfile::TempDir> {
        let dir = tempfile::tempdir()?;
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        fs::create_dir(&from)?;
        for (name, text) in pages {
            fs::write(from.join(format!("{name}.md")), text)?;
        }
        make(&from, &to)?;
        Ok(dir)
    }

    /// The real one: its links lead somewhere, and each page is in the table of contents.
    #[test]
    fn the_manual_can_be_made() {
        let ws = util::Workspace::load().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let pages = make(&ws.workspace_root.join(PAGES), dir.path()).unwrap();
        assert!(pages > 20, "{pages}");
        for entry in fs::read_dir(dir.path()).unwrap() {
            let text = fs::read_to_string(entry.unwrap().path()).unwrap();
            assert!(
                !text.contains("<script") && !text.contains("src="),
                "all is in the file"
            );
        }
        // Again, but not where something else is.
        assert_eq!(
            make(&ws.workspace_root.join(PAGES), dir.path()).unwrap(),
            pages
        );
        let other = dir.path().join("film.bae");
        fs::write(&other, "the user's").unwrap();
        assert!(make(&ws.workspace_root.join(PAGES), dir.path()).is_err());
        assert!(other.exists() && dir.path().join("index.html").exists());
    }

    #[test]
    fn links_go_to_the_pages_and_to_the_places_of_the_one_page() {
        let index = "# All\n\n## Start\n\n- [One](one.md)\n- [Two](two.md#a--b)\n- [Two](two.md)\n";
        let one = "# One & only\n\n[here](#sound), [there](two.md#sound-1), [web](https://a.b/#c)\n\n\
                   <!-- picture: a cat -->\n\n## Sound\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n";
        let two = "# Two\n\n## A & b\n\n## Sound\n\n## `Sound`?\n";
        let dir = made(&[("index", index), ("one", one), ("two", two)]).unwrap();
        let page = |name: &str| fs::read_to_string(dir.path().join("to").join(name)).unwrap();
        let text = page("one.html");
        for part in [
            "<title>One &amp; only – BetterEffects</title>",
            "<li><a href=\"one.html\" aria-current=\"page\">One &amp; only</a></li>",
            "<h2>Start</h2>",
            "<a href=\"#sound\">here</a>",
            "<a href=\"two.html#sound-1\">there</a>",
            "<a href=\"https://a.b/#c\">web</a>",
            "<h2 id=\"sound\">Sound</h2>",
            "<div class=\"table\">\n<table>",
        ] {
            assert!(text.contains(part), "{part} is not in\n{text}");
        }
        assert!(!text.contains("cat"), "{text}");
        assert!(page("two.html").contains("<h2 id=\"a--b\">"));
        let all = page("all.html");
        for part in [
            "<section id=\"two\">",
            "<a href=\"#one--sound\">here</a>",
            "<a href=\"#two--sound-1\">there</a>",
            "<h2 id=\"two--sound-1\">",
            "<a href=\"#two\">Two</a>",
        ] {
            assert!(all.contains(part), "{part} is not in\n{all}");
        }
    }

    #[test]
    fn a_manual_with_holes_is_not_made() {
        let index = ("index", "# All\n\n[One](one.md)\n");
        let said = |pages: &[(&str, &str)]| match made(pages) {
            Ok(_) => "nothing".to_owned(),
            Err(error) => format!("{error:#}"),
        };
        assert!(said(&[index]).contains("lists one.md: no such page"));
        let one = ("one", "# One\n");
        assert_eq!(said(&[index, one]), "nothing");
        assert!(said(&[index, one, ("two", "# Two\n")]).contains("does not list two.md"));
        let dead = "# One\n\n[a](two.md) [b](#three) [c](index.md#all) [d](picture.png)\n";
        let dead = said(&[index, ("one", dead)]);
        assert!(
            dead.ends_with("one.md: two.md\none.md: #three\none.md: picture.png"),
            "{dead}"
        );
        assert!(said(&[index, ("one", "One\n")]).contains("does not begin with its title"));
        assert!(said(&[index, ("one", "# One\n\n<b>bold</b>\n")]).contains("has HTML in it"));
    }
}

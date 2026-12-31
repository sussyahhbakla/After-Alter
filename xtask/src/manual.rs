//! `cargo xtask manual`: the English manual (`docs/user/en`) as pages for a browser, without the
//! internet, scripts or fonts from elsewhere. The Linux package has them beside the program
//! (`dist.rs`), and Help opens them there (`bae_platform::links::open_help`).
//!
//! `index.md` is the table of contents as well: every page is in one of its lists.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use pulldown_cmark::{CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd, html};

use crate::util;

const FROM: &str = "docs/user/en";
/// The page with all the others in it, for the browser's Ctrl+F.
const ALL: &str = "all";
const STYLE: &str = include_str!("manual.css");

pub fn run(args: Vec<String>) -> Result<()> {
    let ws = util::Workspace::load()?;
    let to = match &args[..] {
        [] => ws.target_directory.join("manual"),
        [flag, folder] if flag == "--out" => folder.into(),
        _ => bail!("usage: cargo xtask manual [--out FOLDER]"),
    };
    let pages = make(&ws.workspace_root.join(FROM), &to)?;
    println!("{pages} pages: {}", to.join("index.html").display());
    Ok(())
}

/// Writes the pages of the folder `from` into the folder `to` and says how many there are.
pub fn make(from: &Path, to: &Path) -> Result<usize> {
    let manual = Manual::read(from)?;
    let _ = fs::remove_dir_all(to);
    fs::create_dir_all(to).with_context(|| format!("failed to create {}", to.display()))?;
    let write = |name: &str, title: &str, body: &str| {
        let file = to.join(format!("{name}.html"));
        let text = manual.around(name, title, body);
        fs::write(&file, text).with_context(|| format!("failed to write {}", file.display()))
    };
    let mut all = String::new();
    for (name, page) in &manual.pages {
        write(name, &page.title, &page.html(|to| Link::Page(to)))?;
        all += &format!("<section id=\"{name}\">\n");
        all += &page.html(|to| Link::Here(to, name));
        all += "</section>\n";
    }
    write(ALL, "Everything on one page", &all)?;
    Ok(manual.pages.len())
}

struct Manual {
    /// By name, in the order of the table of contents.
    pages: Vec<(String, Page)>,
    /// The heading, and the names of the pages under it.
    contents: Vec<(String, Vec<String>)>,
}

struct Page {
    title: String,
    text: String,
}

/// Where a link of the manual goes: `page#heading`, `page` or `#heading`.
enum Link<'a> {
    /// To another file.
    Page(&'a str),
    /// To another place of the page with everything, from the page of that name.
    Here(&'a str, &'a str),
}

impl Link<'_> {
    fn address(&self) -> String {
        match *self {
            Self::Page(to) => match to.split_once('#') {
                Some(("", heading)) => format!("#{heading}"),
                Some((page, heading)) => format!("{page}.html#{heading}"),
                None => format!("{to}.html"),
            },
            Self::Here(to, from) => match to.split_once('#') {
                Some(("", heading)) => format!("#{from}--{heading}"),
                Some((page, heading)) => format!("#{page}--{heading}"),
                None => format!("#{to}"),
            },
        }
    }
}

impl Manual {
    fn read(from: &Path) -> Result<Self> {
        let mut texts = BTreeMap::new();
        for entry in fs::read_dir(from).with_context(|| format!("no {}", from.display()))? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "md") {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                texts.insert(name.into_owned(), fs::read_to_string(&path)?);
            }
        }
        let index = texts.get("index").context("the manual has no index.md")?;
        let contents = contents(index);
        let mut pages = Vec::new();
        let listed = contents.iter().flat_map(|(_, names)| names);
        for name in std::iter::once(&"index".to_owned()).chain(listed) {
            let text = texts.remove(name);
            let text = text.with_context(|| format!("index.md lists {name}.md: no such page"))?;
            pages.push((name.clone(), Page::new(name, text)?));
        }
        if let Some(name) = texts.keys().next() {
            bail!("index.md does not list {name}.md: nobody would find it");
        }
        let manual = Self { pages, contents };
        manual.check()?;
        Ok(manual)
    }

    /// Every link has to lead to a page or a heading that is there.
    fn check(&self) -> Result<()> {
        let mut there = HashSet::new();
        for (name, page) in &self.pages {
            there.insert(name.clone());
            let headings = page.headings();
            there.extend(headings.into_iter().map(|h| format!("{name}#{h}")));
        }
        let mut dead = Vec::new();
        for (name, page) in &self.pages {
            for link in page.links() {
                let full = match link.starts_with('#') {
                    true => format!("{name}{link}"),
                    false => link.clone(),
                };
                if !there.contains(&full) {
                    dead.push(format!("{name}.md: {link}"));
                }
            }
        }
        match dead.is_empty() {
            true => Ok(()),
            false => bail!("links that lead nowhere:\n{}", dead.join("\n")),
        }
    }

    /// The whole file of the page `name`: the list of all pages, then `body`.
    fn around(&self, name: &str, title: &str, body: &str) -> String {
        let titles: HashMap<_, _> = (self.pages.iter())
            .map(|(name, page)| (name.as_str(), page.title.as_str()))
            .collect();
        let line = |to: &str, title: &str| {
            let here = match to == name {
                true => " aria-current=\"page\"",
                false => "",
            };
            format!("<li><a href=\"{to}.html\"{here}>{}</a></li>\n", escaped(title))
        };
        let mut list = format!("<ul>\n{}</ul>\n", line("index", "Contents"));
        for (heading, names) in &self.contents {
            list += &format!("<h2>{}</h2>\n<ul>\n", escaped(heading));
            for to in names {
                list += &line(to, titles[to.as_str()]);
            }
            list += "</ul>\n";
        }
        list += &format!("<ul>\n{}</ul>\n", line(ALL, "Everything on one page, to search it"));
        let title = match name {
            "index" => title.to_owned(),
            _ => format!("{title} – BetterEffects"),
        };
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width\">\n\
             <meta name=\"color-scheme\" content=\"light dark\">\n<title>{}</title>\n\
             <style>\n{STYLE}</style>\n<nav>\n{list}</nav>\n<main>\n{body}</main>\n</html>\n",
            escaped(&title)
        )
    }
}

impl Page {
    fn new(name: &str, text: String) -> Result<Self> {
        let events: Vec<_> = events(&text).collect();
        for event in &events {
            if let Event::Html(html) | Event::InlineHtml(html) = event
                && !(html.trim_start().starts_with("<!--") && html.trim_end().ends_with("-->"))
            {
                bail!("{name}.md has HTML in it, which is shown nowhere: {html}");
            }
        }
        let first = headings(&events).into_iter().next();
        let title = first.filter(|h| h.level == HeadingLevel::H1);
        let title = title.with_context(|| format!("{name}.md does not begin with its title"))?;
        Ok(Self {
            title: title.text,
            text,
        })
    }

    /// The names its headings have in links.
    fn headings(&self) -> Vec<String> {
        let events: Vec<_> = events(&self.text).collect();
        headings(&events).into_iter().map(|h| h.name).collect()
    }

    /// Its links to other places of the manual, as [`Link`] takes them.
    fn links(&self) -> Vec<String> {
        let links = events(&self.text).filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. }) => inside(&dest_url),
            _ => None,
        });
        links.collect()
    }

    fn html<'a>(&'a self, link: impl Fn(&'a str) -> Link<'a>) -> String {
        // (Everything on one page: the names of the headings have their page's before them.)
        let before = match link("#") {
            Link::Page(_) => String::new(),
            Link::Here(_, from) => format!("{from}--"),
        };
        let names: Vec<_> = self.links();
        let mut names = names.into_iter();
        let events: Vec<_> = events(&self.text).collect();
        let mut headings = headings(&events).into_iter();
        let made = events.into_iter().filter_map(|event| {
            Some(match event {
                Event::Html(_) | Event::InlineHtml(_) => return None,
                Event::Start(Tag::Heading {
                    level,
                    classes,
                    attrs,
                    ..
                }) => {
                    let id = headings.next().map(|h| format!("{before}{}", h.name).into());
                    Event::Start(Tag::Heading {
                        level,
                        id,
                        classes,
                        attrs,
                    })
                }
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }) => {
                    let dest_url = match inside(&dest_url) {
                        Some(_) => address(names.next().unwrap_or_default(), &link),
                        None => dest_url,
                    };
                    Event::Start(Tag::Link {
                        link_type,
                        dest_url,
                        title,
                        id,
                    })
                }
                // (A wide one is moved by itself, not the page.)
                Event::Start(table @ Tag::Table(_)) => {
                    return Some([Event::Html("<div class=\"table\">".into()), Event::Start(table)]);
                }
                Event::End(TagEnd::Table) => {
                    return Some([Event::End(TagEnd::Table), Event::Html("</div>\n".into())]);
                }
                event => event,
            })
            .map(|event| [event, Event::Text(CowStr::Borrowed(""))])
        });
        let mut out = String::new();
        html::push_html(&mut out, made.flatten());
        out
    }
}

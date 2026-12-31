//! What a package says in other languages than English (`locales/<BCP 47 tag>.toml`, spec §5.3.10).

use std::collections::BTreeMap;

use crate::diag::Diagnostic;
use crate::manifest::PluginManifest;
use crate::package::PackageSource;

/// Where they are in a package.
pub const FOLDER: &str = "locales";
/// The tag of the Chinese: the interface has a column of it.
pub const ZH: &str = "zh-CN";

/// The translations of a package, by the tags of their languages. The English is in the manifest.
#[derive(Clone, Debug, Default)]
pub struct Locale {
    tables: BTreeMap<String, toml::Table>,
    /// Files whose names are no language's.
    misnamed: Vec<String>,
}

/// Whether `tag` is one as the files are named by: `ja`, `zh-CN`, `zh-Hant`, `es-419`.
pub fn is_tag(tag: &str) -> bool {
    let all = |part: &str, is: fn(&u8) -> bool| part.as_bytes().iter().all(is);
    let mut parts = tag.split('-').peekable();
    let language = parts.next().unwrap_or_default();
    if !(2..=3).contains(&language.len()) || !all(language, u8::is_ascii_lowercase) {
        return false;
    }
    let script = |part: &&str| {
        part.len() == 4
            && part.starts_with(|c: char| c.is_ascii_uppercase())
            && all(&part[1..], u8::is_ascii_lowercase)
    };
    parts.next_if(script);
    let region = |part: &&str| {
        part.len() == 2 && all(part, u8::is_ascii_uppercase)
            || part.len() == 3 && all(part, u8::is_ascii_digit)
    };
    parts.next_if(region);
    parts.next().is_none()
}

impl Locale {
    /// Reads them.
    pub fn read(source: &dyn PackageSource) -> Result<Self, Diagnostic> {
        let mut locale = Self::default();
        for name in source.names(FOLDER) {
            let file = format!("{FOLDER}/{name}");
            let Some(tag) = name.strip_suffix(".toml").filter(|tag| is_tag(tag)) else {
                locale.misnamed.push(file);
                continue;
            };
            let wrong = |e: String| Diagnostic::error(&file, e);
            let text = source.read_text(&file).map_err(|e| wrong(e.to_string()))?;
            let table = toml::from_str(&text).map_err(|e| wrong(e.to_string()))?;
            locale.tables.insert(tag.to_owned(), table);
        }
        Ok(locale)
    }

    /// Files beside the translations that are none, as nobody can tell their language.
    pub fn misnamed(&self) -> &[String] {
        &self.misnamed
    }

    /// The text at `path` (`["effect", "vignette", "name"]`) in the user's language. `None`: there
    /// is none, or theirs is the English of the manifest.
    pub fn get(&self, path: &[&str]) -> Option<&str> {
        let texts = self.tables.iter();
        bae_i18n::in_theirs(
            texts.filter_map(|(tag, table)| Some((tag.as_str(), text(table, path)?))),
        )
    }

    /// The text at `path` in the language `tag`.
    pub fn of(&self, tag: &str, path: &[&str]) -> Option<&str> {
        text(self.tables.get(tag)?, path)
    }

    /// The text at `path` in every language it is there in, with the tags.
    pub fn all(&self, path: &[&str]) -> Vec<(String, String)> {
        let texts = self.tables.iter();
        let texts = texts.filter_map(|(tag, t)| Some((tag.clone(), text(t, path)?.to_owned())));
        texts.collect()
    }

    /// The texts of the list at `path` (`["market", "tags"]`), of all languages.
    pub fn list(&self, path: &[&str]) -> Vec<String> {
        let mut all = Vec::new();
        for table in self.tables.values() {
            let mut at = table.get(path.first().copied().unwrap_or_default());
            for name in path.iter().skip(1) {
                at = at.and_then(|v| v.get(*name));
            }
            let list = at.and_then(toml::Value::as_array).into_iter().flatten();
            all.extend(list.filter_map(|v| Some(v.as_str()?.to_owned())));
        }
        all
    }

    /// The names the interface shows of `manifest`'s contributions, English and Chinese.
    pub fn words(&self, manifest: &PluginManifest) -> Vec<(String, String)> {
        let mut words = Vec::new();
        let mut say = |en: &str, path: &[&str]| {
            if let Some(zh) = self.of(ZH, path)
                && !en.trim().is_empty()
                && !zh.trim().is_empty()
            {
                words.push((en.to_owned(), zh.to_owned()));
            }
        };
        say(&manifest.plugin.name, &["plugin", "name"]);
        say(&manifest.plugin.description, &["plugin", "description"]);
        for panel in &manifest.panels {
            say(&panel.name, &["panel", &panel.id, "name"]);
        }
        for e in &manifest.effects {
            say(&e.name, &["effect", &e.id, "name"]);
            say(&e.description, &["effect", &e.id, "description"]);
            for p in &e.params {
                say(&p.name, &["effect", &e.id, "params", &p.key]);
                for (n, choice) in p.choices.iter().flatten().enumerate() {
                    let n = (n + 1).to_string();
                    say(choice, &["effect", &e.id, "choices", &p.key, &n]);
                }
            }
        }
        for (table, files) in [
            ("preset", &manifest.presets),
            ("template", &manifest.templates),
        ] {
            for f in files {
                say(&f.name, &[table, &f.id, "name"]);
                say(&f.description, &[table, &f.id, "description"]);
            }
        }
        words
    }

    /// Has the interface know [`Self::words`]. What it has a Chinese for already stays: a
    /// plug-in does not reword BAE.
    pub fn publish(&self, manifest: &PluginManifest) {
        let mut new = self.words(manifest);
        // (Before the table is written to: nobody can read it meanwhile.)
        new.retain(|(en, _)| !bae_i18n::has_translation(en));
        // (The table is there as long as the program. A plug-in's few words are in it once.)
        let kept = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        bae_i18n::register_base(new.into_iter().map(|(en, zh)| (kept(en), kept(zh))));
    }
}

fn text<'a>(table: &'a toml::Table, path: &[&str]) -> Option<&'a str> {
    let (last, tables) = path.split_last()?;
    let mut table = table;
    for name in tables {
        table = table.get(*name)?.as_table()?;
    }
    table.get(*last)?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::MemorySource;

    const ZH_FILE: &str = "locales/zh-CN.toml";

    #[test]
    fn it_has_every_language_somebody_wrote() {
        let name =
            |name: &str| format!("[plugin]\nname = \"{name}\"\n[market]\ntags = [\"{name}\"]\n");
        let source = MemorySource::new("test")
            .with_file(ZH_FILE, name("词"))
            .with_file("locales/ja.toml", name("ことば"))
            .with_file("locales/chinese.toml", "[plugin")
            .with_file("locales/notes/de.toml", "[plugin");
        let locale = Locale::read(&source).unwrap();
        let path = ["plugin", "name"];
        let (ja, zh) = (
            ("ja".to_owned(), "ことば".to_owned()),
            (ZH.to_owned(), "词".to_owned()),
        );
        assert_eq!(locale.all(&path), [ja, zh]);
        assert_eq!(locale.of("ja", &path), Some("ことば"));
        assert_eq!(
            (
                locale.of("de", &path),
                locale.of("ja", &["plugin", "description"])
            ),
            (None, None)
        );
        assert_eq!(locale.list(&["market", "tags"]), ["ことば", "词"]);
        assert_eq!(locale.misnamed(), ["locales/chinese.toml"]);
        for tag in ["de", "zh-CN", "zh-Hant", "zh-Hant-TW", "es-419", "fil"] {
            assert!(is_tag(tag), "{tag}");
        }
        for tag in [
            "", "z", "ZH", "zh_CN", "zh-cn", "chinese", "zh-CN-x", "zh-", "de-DE-1",
        ] {
            assert!(!is_tag(tag), "{tag}");
        }
    }

    #[test]
    fn a_plug_in_names_its_own_things_and_nothing_of_bae() {
        bae_i18n::register(&[("Radius of a test", "半径")]);
        let manifest = PluginManifest::parse(
            r#"schema_version = 1
            [plugin]
            id = "org.test.words"
            version = "1.0.0"
            api = "1.0"
            name = "Words of a test"
            [[effect]]
            id = "one"
            name = "One of a test"
            implementation = "wgsl"
            shader = "one.wgsl"
            [[effect.param]]
            id = 1
            key = "radius"
            type = "float"
            name = "Radius of a test"
            [[effect.param]]
            id = 2
            key = "shape"
            type = "popup"
            name = "Shape of a test"
            choices = ["Round of a test", "Square of a test"]
            [[preset]]
            id = "soft"
            name = "Soft of a test"
            file = "soft.baepreset""#,
        )
        .unwrap();
        let source = MemorySource::new("test").with_file(
            ZH_FILE,
            r#"[plugin]
            name = "词"
            [effect.one]
            name = "一"
            [effect.one.params]
            radius = "删除"
            shape = "形状"
            [effect.one.choices.shape]
            2 = "方"
            [preset.soft]
            name = "柔和""#,
        );
        let locale = Locale::read(&source).unwrap();
        locale.publish(&manifest);
        let zh = bae_i18n::translation;
        assert_eq!(zh("Words of a test"), Some("词"));
        assert_eq!(zh("One of a test"), Some("一"));
        assert_eq!(zh("Radius of a test"), Some("半径"));
        assert_eq!(zh("Shape of a test"), Some("形状"));
        assert_eq!(zh("Round of a test"), None);
        assert_eq!(zh("Square of a test"), Some("方"));
        assert_eq!(zh("Soft of a test"), Some("柔和"));
        let wrong = MemorySource::new("test").with_file(ZH_FILE, "[plugin");
        assert_eq!(Locale::read(&wrong).unwrap_err().file, ZH_FILE);
    }
}

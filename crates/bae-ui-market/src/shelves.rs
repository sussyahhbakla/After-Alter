//! What is on the left: groups of kinds, the kinds of the one that is open, and the categories of
//! the kind that is. Only what something is in is there, so nobody walks past empty shelves.

use bae_market::Listing;
use bae_market::catalog::{Catalog, Group, Kind, KindOf, Shelf, Words};

/// What of the market is shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum On {
    #[default]
    All,
    Group(String),
    Kind(String),
    Category(Shelf),
}

/// One line of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub on: On,
    pub title: String,
    /// 0 for a group.
    pub depth: usize,
    pub count: usize,
}

/// The groups of `catalog`. One from before there were any has a group for each kind BAE knew.
pub(crate) fn groups(catalog: &Catalog) -> Vec<Group> {
    if !catalog.groups.is_empty() {
        return catalog.groups.clone();
    }
    let kinds = [
        (Kind::Effect, "Effects"),
        (Kind::Preset, "Animation Presets"),
        (Kind::Script, "Script Tools"),
        (Kind::Template, "Project Templates"),
    ];
    let group = |(kind, title): (Kind, &str)| {
        // (In the language of now: the catalog of then is gone with the next one.)
        let name = Words::new(bae_ui::tr(title), []);
        Group {
            id: kind.id().to_owned(),
            name: name.clone(),
            kinds: vec![KindOf {
                id: kind.id().to_owned(),
                name,
                categories: Vec::new(),
            }],
        }
    };
    kinds.map(group).into()
}

impl On {
    /// Whether what is at `places` is shown.
    pub fn has(&self, groups: &[Group], places: &[Shelf]) -> bool {
        match self {
            On::All => true,
            On::Group(id) => {
                let group = groups.iter().find(|group| group.id == *id);
                let kinds = group.map_or(&[][..], |group| &group.kinds);
                let of = |place: &Shelf| kinds.iter().any(|kind| kind.id == place.kind());
                places.iter().any(of)
            }
            On::Kind(id) => places.iter().any(|place| place.kind() == id),
            On::Category(shelf) => places.contains(shelf),
        }
    }

    /// Whether the kind `id` is open: it is shown, or a category of it.
    fn opens_kind(&self, id: &str) -> bool {
        match self {
            On::Kind(kind) => kind == id,
            On::Category(shelf) => shelf.kind() == id,
            On::All | On::Group(_) => false,
        }
    }

    fn opens(&self, group: &Group) -> bool {
        *self == On::Group(group.id.clone()) || group.kinds.iter().any(|k| self.opens_kind(&k.id))
    }
}

/// The lines, with `on` shown of `listed`.
pub(crate) fn lines(groups: &[Group], listed: &[&Listing], on: &On) -> Vec<Line> {
    let places: Vec<Vec<Shelf>> = listed.iter().map(|listing| listing.places()).collect();
    let line = |on: On, name: &Words, depth: usize| {
        let count = places.iter().filter(|p| on.has(groups, p)).count();
        let title = name.get().to_owned();
        (count > 0).then_some(Line {
            on,
            title,
            depth,
            count,
        })
    };
    let categories = |kind: &KindOf, depth: usize| -> Vec<Line> {
        let shelf = |id: &str| On::Category(Shelf::new(&kind.id, Some(id)));
        let all = (kind.categories.iter()).filter_map(|c| line(shelf(&c.id), &c.name, depth));
        let all: Vec<Line> = all.collect();
        // (One that everything is in says nothing.)
        if all.len() < 2 { Vec::new() } else { all }
    };
    let mut lines = Vec::new();
    for group in groups {
        let Some(top) = line(On::Group(group.id.clone()), &group.name, 0) else {
            continue;
        };
        lines.push(top);
        if !on.opens(group) {
            continue;
        }
        let kinds = group.kinds.iter().filter_map(|kind| {
            let line = line(On::Kind(kind.id.clone()), &kind.name, 1)?;
            Some((kind, line))
        });
        let kinds: Vec<_> = kinds.collect();
        // (A group with one kind in it is that kind.)
        if let [(kind, _)] = &kinds[..] {
            lines.extend(categories(kind, 1));
            continue;
        }
        for (kind, line) in kinds {
            lines.push(line);
            if on.opens_kind(&kind.id) {
                lines.extend(categories(kind, 2));
            }
        }
    }
    lines
}

/// What the place is called: its category, else its kind.
pub(crate) fn title(groups: &[Group], shelf: &Shelf) -> Option<String> {
    let mut kinds = groups.iter().flat_map(|group| &group.kinds);
    let kind = kinds.find(|kind| kind.id == shelf.kind())?;
    let category = shelf.category().and_then(|id| {
        let mut categories = kind.categories.iter();
        categories.find(|category| category.id == id)
    });
    let name = category.map_or(&kind.name, |category| &category.name);
    Some(name.get().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalog() -> Catalog {
        let name = |en: &str| json!({ "en": en });
        let listing = |id: &str, shelves: &[&str]| {
            json!({
                "id": id, "kind": "effect", "name": name(id), "summary": name("Words."), "category": "other",
                "author": {"name": "Me"}, "license": "MIT", "shelves": shelves, "versions": [],
            })
        };
        let kind = |id: &str, categories: &[&str]| {
            let categories: Vec<_> = (categories.iter())
                .map(|id| json!({"id": id, "name": name(id)}))
                .collect();
            json!({"id": id, "name": name(id), "categories": categories})
        };
        let json = json!({
            "format": 1, "number": 1, "published": "",
            "groups": [
                {"id": "picture", "name": name("Picture"), "kinds": [
                    kind("effect", &["stylize", "blur", "empty"]), kind("transition", &["wipe"]), kind("lut", &[])]},
                {"id": "tools", "name": name("Tools"), "kinds": [kind("script", &["layer", "batch"]), kind("format", &[])]},
                {"id": "interface", "name": name("Interface"), "kinds": [kind("skin", &["dark"])]},
            ],
            "plugins": [
                listing("a", &["effect/stylize"]), listing("b", &["effect/blur", "effect/stylize"]),
                listing("c", &["transition/wipe", "script/layer"]), listing("d", &["script/batch"]),
            ],
        });
        Catalog::parse(&json.to_string()).unwrap()
    }

    fn shown(on: &On) -> Vec<String> {
        let catalog = catalog();
        let listed: Vec<&Listing> = catalog.plugins.iter().collect();
        lines(&groups(&catalog), &listed, on)
            .iter()
            .map(|l| format!("{}{} {}", "-".repeat(l.depth), l.title, l.count))
            .collect()
    }

    #[test]
    fn it_opens_step_by_step_and_has_no_empty_shelves() {
        assert_eq!(shown(&On::All), ["Picture 3", "Tools 2"]);
        let picture = shown(&On::Group("picture".into()));
        assert_eq!(
            picture,
            ["Picture 3", "-effect 2", "-transition 1", "Tools 2"]
        );
        let effects = [
            "Picture 3",
            "-effect 2",
            "--stylize 2",
            "--blur 1",
            "-transition 1",
            "Tools 2",
        ];
        assert_eq!(shown(&On::Kind("effect".into())), effects);
        let blur = On::Category(Shelf::new("effect", Some("blur")));
        assert_eq!(shown(&blur), effects);
        // (One category is no choice.)
        let transitions = shown(&On::Kind("transition".into()));
        assert_eq!(
            transitions,
            ["Picture 3", "-effect 2", "-transition 1", "Tools 2"]
        );
        // A group with one kind in it goes straight to its categories.
        let tools = shown(&On::Group("tools".into()));
        assert_eq!(tools, ["Picture 3", "Tools 2", "-layer 1", "-batch 1"]);
    }

    #[test]
    fn a_catalog_from_before_has_the_kinds_of_then() {
        let mut catalog = catalog();
        catalog.groups.clear();
        for listing in &mut catalog.plugins {
            listing.shelves.clear();
        }
        let groups = groups(&catalog);
        let listed: Vec<&Listing> = catalog.plugins.iter().collect();
        let lines = lines(&groups, &listed, &On::All);
        assert_eq!(lines.len(), 1);
        assert_eq!((lines[0].title.as_str(), lines[0].count), ("Effects", 4));
        assert_eq!(
            title(&groups, &Shelf::new("effect", Some("blur"))).unwrap(),
            "Effects"
        );
    }
}

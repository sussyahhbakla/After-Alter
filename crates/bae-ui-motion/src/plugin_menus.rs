//! The commands AE's general plug-ins put into the menus (AEGP_InsertMenuCommand), where AE has
//! them: in the menu the plug-in named, at its top or bottom, by its name among the others, or
//! below one of AE's own commands. Chosen, a command runs in the plug-in's process
//! ([`bae_aex::stay`]).

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use bae_app::{Owner, Registry};
use bae_catalog::{self as catalog, Node};
use bae_ui::menu::{MenuItemSpec, MenuPos};
use bae_ui::{ActionHandler, Invocation, PanelContext};
use serde_json::json;

const CHOOSE: &str = "motion.plugin.command";
/// How the ids of the menu items begin.
const ITEM: &str = "motion.plugin.command.";

/// Where AE's menu `menu` (AEGP_MenuID) is.
fn path_of(menu: i32) -> &'static [&'static str] {
    match menu {
        1 => &["Help"],
        2 => &["File"],
        3 => &["Edit"],
        4 => &["Composition"],
        5 => &["Layer"],
        6 => &["Effect"],
        9 => &["Animation", "Keyframe Assistant"],
        10 => &["File", "Import"],
        11 => &["Composition", "Save Frame As"],
        // (On a Mac AE's settings are elsewhere, and nobody looks for a plug-in there.)
        12 if cfg!(windows) => &["Edit", "Preferences"],
        12 => &["Edit"],
        13 => &["File", "Export"],
        14 => &["Animation"],
        15 => &["Edit", "Purge"],
        16 => &["File", "New"],
        // Window and its floating ones, and what is none.
        _ => &["Window"],
    }
}

/// The entries of the menu at `path`, and the places of the submenus on the way.
fn menu_at(path: &[&str]) -> Option<(&'static [Node], Vec<MenuPos>)> {
    let (top, below) = path.split_first()?;
    let mut nodes = catalog::menus().iter().find(|(t, _)| t == top)?.1;
    let mut places = Vec::new();
    for title in below {
        let (sub, place) = places_in(nodes).find_map(|(node, place)| match node {
            Node::Submenu(sub) if sub.title == *title && sub.platform.current() => {
                Some((sub, place))
            }
            _ => None,
        })?;
        nodes = sub.children;
        places.push(place);
    }
    Some((nodes, places))
}

/// `nodes` with their places, as [`crate::menus`] counts them.
fn places_in(nodes: &'static [Node]) -> impl Iterator<Item = (&'static Node, MenuPos)> {
    let mut group = 0;
    nodes.iter().zip(1..).map(move |(node, order)| {
        let place = MenuPos::new(group, order);
        group += i32::from(matches!(node, Node::Separator));
        (node, place)
    })
}

/// Where a command goes in a menu with `nodes`: `after` as AE has it, the `nth` of the
/// plug-ins'.
fn place(nodes: &'static [Node], after: i32, nth: i32) -> MenuPos {
    let last = places_in(nodes).last().map_or(0, |(_, p)| p.group);
    let bottom = MenuPos::new(last, 10_000 + nth);
    match after {
        0 => MenuPos::new(0, nth - 10_000),
        -1 => bottom,
        // By its name, where the menu goes by names.
        -2 => {
            let sorted = |(node, place): (&Node, MenuPos)| {
                matches!(node, Node::Item(it) if it.sorted).then_some(place.group)
            };
            let group = places_in(nodes).find_map(sorted);
            group.map_or(bottom, |g| MenuPos::new(g, nth).sorted())
        }
        // (Of the same place, what comes later is below.)
        number => {
            let below = |(node, place): (&Node, MenuPos)| {
                matches!(node, Node::Item(it) if it.ae as i64 == i64::from(number)).then_some(place)
            };
            places_in(nodes).find_map(below).unwrap_or(bottom)
        }
    }
}

/// The entry of `nodes` that stands for a command of a plug-in AE comes with (Mocha's), greyed
/// while nobody runs it: called `name`, and where it is.
fn stands_for(nodes: &'static [Node], name: &str) -> Option<MenuPos> {
    places_in(nodes).find_map(|(node, place)| match node {
        Node::Item(it) if it.title == name && it.status == catalog::Status::Adobe => {
            Some(if it.sorted { place.sorted() } else { place })
        }
        _ => None,
    })
}

/// The commands of `menus`, and the ids of the entries that stood for them.
fn items(menus: &[bae_aex::stay::Menu]) -> (Vec<(String, MenuItemSpec)>, Vec<String>) {
    let (mut out, mut taken) = (Vec::new(), Vec::new());
    for (of, menu) in menus.iter().enumerate() {
        for (nth, c) in menu.commands.iter().enumerate() {
            let path = path_of(c.menu);
            let Some((nodes, mut at)) = menu_at(path) else {
                continue;
            };
            let name = c.name.trim();
            let own = stands_for(nodes, name);
            at.push(own.unwrap_or_else(|| place(nodes, c.after, nth as i32)));
            if own.is_some() {
                taken.push(crate::menus::item_id(path, name));
            }
            let (plugin, id) = (menu.plugin.clone(), c.id);
            let checked = plugin.clone();
            let spec = MenuItemSpec::new(path, name, CHOOSE)
                .params(json!({ "plugin": menu.plugin, "id": id }))
                .workspace(crate::menus::WORKSPACE)
                .at(at)
                .beside_its_namesakes()
                .enabled_when(move |_| bae_aex::stay::state(&plugin, id).0)
                .checked_when(move |_| bae_aex::stay::state(&checked, id).1);
            out.push((format!("{ITEM}{of}.{nth}"), spec));
        }
    }
    (out, taken)
}

/// Has `menu` show the commands plug-ins have now, if they are others than last time.
pub fn refresh(menu: &Registry<MenuItemSpec>, owner: &Owner) {
    static SHOWN: AtomicU64 = AtomicU64::new(0);
    if bae_aex::stay::menus_number() == SHOWN.load(Ordering::Relaxed) {
        return;
    }
    let (number, menus) = bae_aex::stay::menus();
    SHOWN.store(number, Ordering::Relaxed);
    put(menu, owner, &menus);
}

/// Has `menu` show the commands of `menus`, and no others of plug-ins.
fn put(menu: &Registry<MenuItemSpec>, owner: &Owner, menus: &[bae_aex::stay::Menu]) {
    /// The entries that are not there while a plug-in has them.
    static TAKEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let old = menu.snapshot();
    let old = old.iter().map(|e| e.id().to_string());
    let old: Vec<String> = old.filter(|id| id.starts_with(ITEM)).collect();
    let (new, taken) = items(menus);
    let before = std::mem::replace(&mut *TAKEN.lock().unwrap(), taken.clone());
    // (Those whose plug-in is gone come back.)
    let mut back = Vec::new();
    if before.iter().any(|id| !taken.contains(id)) {
        back = crate::menus::items();
        back.retain(|(id, _)| before.contains(id) && !taken.contains(id));
    }
    menu.batch(|tx| {
        for id in old.iter().chain(&taken) {
            tx.unregister(id);
        }
        for (id, spec) in back.into_iter().chain(new) {
            let _ = tx.register(owner.clone(), id, spec);
        }
    });
}

/// Runs the commands.
pub(crate) struct PluginCommands;

impl ActionHandler for PluginCommands {
    fn actions(&self) -> Vec<String> {
        vec![CHOOSE.to_owned()]
    }

    fn workspace(&self) -> Option<&str> {
        Some(crate::menus::WORKSPACE)
    }

    fn handle(&self, inv: &Invocation, _: &mut PanelContext<'_>) -> bool {
        let plugin = inv.params.get("plugin").and_then(|p| p.as_str());
        let id = inv.params.get("id").and_then(serde_json::Value::as_i64);
        let (Some(plugin), Some(id)) = (plugin, id) else {
            return false;
        };
        bae_aex::stay::choose(Path::new(plugin), id as i32);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use bae_aex::stay::MenuCommand;

    /// A command is where AE puts it: in the menu and at the place the plug-in named.
    #[test]
    fn commands_are_where_ae_has_them() {
        let command = |id, name: &str, menu, after| MenuCommand {
            id,
            name: name.into(),
            menu,
            after,
            enabled: true,
            checked: false,
        };
        // Below Info (524298), at the bottom of the Edit menu, at the top of the Layer menu.
        let menus = [bae_aex::stay::Menu {
            plugin: PathBuf::from("/x/One.plugin"),
            commands: vec![
                command(1, "One", 7, -2),
                command(2, "Two", 7, 524_298),
                command(3, "Three", 3, -1),
                command(4, "Four", 5, 0),
                command(5, "Five", 10, -1),
                command(6, "Six", 99, -1),
            ],
        }];
        let (all, taken) = items(&menus);
        assert!(taken.is_empty(), "{taken:?}");
        let of = |nth: usize| &all[nth].1;
        assert_eq!(all.len(), 6);
        assert_eq!(of(0).path, ["Window"]);
        assert!(of(0).levels[0].sorted);
        let (nodes, _) = menu_at(&["Window"]).unwrap();
        let info = places_in(nodes)
            .find(|(n, _)| matches!(n, Node::Item(it) if it.title == "Info"))
            .unwrap()
            .1;
        assert_eq!((of(1).group, of(1).order), (info.group, info.order));
        assert_eq!(of(2).path, ["Edit"]);
        assert!(of(2).order > 1000 && of(3).order < 0);
        assert_eq!(of(4).path, ["File", "Import"]);
        assert_eq!(of(4).levels.len(), 2);
        assert_eq!(of(5).path, ["Window"]);
        let path = menus[0].plugin.to_str();
        assert_eq!(of(0).params["plugin"].as_str(), path);
    }

    /// The names in the menu at `path`, as the menu bar shows them.
    fn shown(menu: &Registry<MenuItemSpec>, path: &[&str]) -> Vec<String> {
        use bae_ui::menu::{MenuEntry, build_menus_localized};
        let tree = build_menus_localized(&menu.snapshot(), "motion", &str::to_owned);
        let top = tree.menus.into_iter().find(|(top, _)| top == path[0]);
        let mut entries = top.unwrap().1;
        for sub in &path[1..] {
            let mut all = entries.into_iter();
            entries = all
                .find_map(|e| match e {
                    MenuEntry::Submenu { title, entries } if title == *sub => Some(entries),
                    _ => None,
                })
                .unwrap();
        }
        let names = entries.into_iter().map(|e| match e {
            MenuEntry::Item { id, spec } if id.starts_with(ITEM) => format!("* {}", spec.title),
            MenuEntry::Item { spec, .. } => spec.title.clone(),
            MenuEntry::Separator => "-".into(),
            MenuEntry::Submenu { title, .. } => title,
        });
        names.collect()
    }

    /// They come up at the top, at the bottom, by their names and below another; Mocha's
    /// instead of the grey one that stands there without it, which comes back.
    #[test]
    fn the_menu_bar_shows_them_there() {
        let menu = Registry::<MenuItemSpec>::default();
        let owner = Owner::plugin("test");
        for (id, spec) in crate::menus::items() {
            let _ = menu.register(owner.clone(), id, spec);
        }
        let before = shown(&menu, &["Animation"]);
        let command = |name: &str, menu, after| MenuCommand {
            name: name.into(),
            menu,
            after,
            ..Default::default()
        };
        let one = bae_aex::stay::Menu {
            plugin: PathBuf::from("/x/One.plugin"),
            commands: vec![
                command("At the Top", 5, 0),
                command("At the Bottom", 5, -1),
                command("Infos", 7, -2),
                command("Below", 3, 196_644),
                command("Below Too", 3, 196_644),
                command("An Import", 10, -1),
                command("Track in Boris FX Mocha", 14, -2),
            ],
        };
        put(&menu, &owner, &[one]);
        let layer = shown(&menu, &["Layer"]);
        assert_eq!(layer[0], "* At the Top");
        assert_eq!(layer.last().unwrap(), "* At the Bottom");
        assert_ne!(layer[layer.len() - 2], "-");
        let follows = |all: &[String], name: &str| {
            let at = all.iter().position(|n| n == name).unwrap();
            all[at + 1].clone()
        };
        assert_eq!(follows(&shown(&menu, &["Window"]), "Info"), "* Infos");
        let edit = shown(&menu, &["Edit"]);
        assert_eq!(follows(&edit, "Paste Mocha Mask"), "* Below");
        assert_eq!(follows(&edit, "* Below"), "* Below Too");
        let import = shown(&menu, &["File", "Import"]);
        assert_eq!(import.last().unwrap(), "* An Import");
        let animation = shown(&menu, &["Animation"]);
        let taken = |n: &String| n.trim_start_matches("* ").to_owned();
        assert_eq!(animation.iter().map(taken).collect::<Vec<_>>(), before);
        assert!(animation.contains(&"* Track in Boris FX Mocha".to_owned()));
        put(&menu, &owner, &[]);
        assert_eq!(shown(&menu, &["Animation"]), before);
    }
}

//! The workspaces After Effects keeps, as BAE's.
//!
//! AE keeps one file for each workspace the user made or changed, in folders
//! named in the user's language next to its preferences (measured in 26.2.1).
//! A window is a tree of splitters (`Orient`: side by side, `Place`: the first
//! part's share) with panel groups (`Frame`) at its ends.

use std::path::Path;

use bae_host::ae_prefs::{entries, name};
use bae_model::ColdSort as _;
use bae_ui::dock::{Axis, FloatingFrame, Frame, Layout, Node};
use roxmltree::Node as Xml;

/// AE's panels and BAE's. Not here: extensions and scripts, which are found by
/// their own names, and [`OF_AE_ONLY`].
const PANELS: [(&str, &str); 28] = [
    ("AE Project", "project"),
    ("AE Effect Controls", "effect_controls"),
    ("AE Composition", "composition"),
    ("AE Layer", "layer"),
    ("AE Footage", "footage"),
    ("AE Flow", "flowchart"),
    ("AE Timeline", "timeline"),
    ("AE Render Queue", "render_queue"),
    ("AE Effects Palette", "effects"),
    ("AE Lumetri Scopes", "lumetri_scopes"),
    ("AE Metadata Panel", "metadata"),
    ("AE Media Browser Panel", "media_browser"),
    ("AEGP_Align", "align"),
    ("AEGP_AudioPal", "audio"),
    ("AEGP_BrushPalette", "brushes"),
    ("AEGP_Capsules", "essential_graphics"),
    ("AEGP_CharacterPalette", "character"),
    ("AEGP_Filler", "content_aware_fill"),
    ("AEGP_Info", "info"),
    ("AEGP_MokaPalette", "mask_interpolation"),
    ("AEGP_MotionSketch", "motion_sketch"),
    ("AEGP_PaintPal", "paint"),
    ("AEGP_ParagraphPalette", "paragraph"),
    ("AEGP_PropertiesPal", "properties"),
    ("AEGP_Smoother", "smoother"),
    ("AEGP_TimePal", "preview"),
    ("AEGP_TrackerPalette", "tracker"),
    ("AEGP_Wiggler", "wiggler"),
];
const MORE_PANELS: [(&str, &str); 3] = [
    ("ProgressPanel", "progress"),
    (
        "AE CEP Extension-com.adobe.DesignLibraries.angular",
        "libraries",
    ),
    (
        "AE CEP Extension-com.adobe.LABOR.LearningPanel.AEFT",
        "learn",
    ),
];
/// Not a panel a user would miss: AE's own developer console.
const OF_AE_ONLY: [&str; 1] = ["ConsolePanel"];

const EXTENSION: &str = "AE CEP Extension-";
const SCRIPT: &str = "Adobe Scripting-";

/// BAE's panel for AE's `panel`.
fn panel_id(panel: &str) -> Option<String> {
    let mut known = PANELS.iter().chain(&MORE_PANELS);
    if let Some((_, id)) = known.find(|(ae, _)| *ae == panel) {
        return Some((*id).to_owned());
    }
    if let Some(extension) = panel.strip_prefix(EXTENSION) {
        return Some(crate::cep::key_of(extension));
    }
    let script = panel.strip_prefix(SCRIPT)?;
    Some(bae_ui_motion::script_panel_id(Path::new(script)))
}

/// AE's `panel` as the user knows it.
fn panel_name(panel: &str) -> &str {
    let name = panel.strip_prefix(EXTENSION);
    let name = name.or_else(|| panel.strip_prefix(SCRIPT));
    let name = name.or_else(|| panel.strip_prefix("AEGP_"));
    name.or_else(|| panel.strip_prefix("AE ")).unwrap_or(panel)
}

/// A workspace as AE has it.
#[derive(Clone, Debug, PartialEq)]
pub struct AeWorkspace {
    pub name: String,
    main: Window,
    floating: Vec<Window>,
}

#[derive(Clone, Debug, PartialEq)]
struct Window {
    /// Where it is on the screen, and its size.
    place: [f32; 4],
    area: Area,
}

#[derive(Clone, Debug, PartialEq)]
enum Area {
    Split {
        side_by_side: bool,
        share: f32,
        parts: Box<[Area; 2]>,
    },
    Group(Group),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Group {
    panels: Vec<String>,
    front: usize,
    /// Headers under each other in place of tabs; `solo`: one of them is open.
    stacked: bool,
    solo: bool,
    open: Vec<bool>,
}

/// The value of `key` in a list of AE's (`prop.list`).
fn value<'a, 'i>(list: Xml<'a, 'i>, key: &str) -> Option<Xml<'a, 'i>> {
    let mut pairs = list.children().filter(|p| p.has_tag_name("prop.pair"));
    pairs.find_map(|pair| {
        let mut parts = pair.children().filter(Xml::is_element);
        let named = parts.next()?.text() == Some(key);
        named.then(|| parts.next()).flatten()
    })
}

fn is(list: Xml<'_, '_>, key: &str, otherwise: bool) -> bool {
    value(list, key).map_or(otherwise, |v| v.has_tag_name("true"))
}

fn number(list: Xml<'_, '_>, key: &str) -> Option<f32> {
    value(list, key)?.text()?.trim().parse().ok()
}

/// The parts of an array, after the note of their type.
fn parts<'a, 'i>(list: Xml<'a, 'i>, key: &str) -> Vec<Xml<'a, 'i>> {
    let mut parts = Vec::new();
    if let Some(array) = value(list, key) {
        for part in array.children() {
            if part.is_element() && !part.has_tag_name("array.type") {
                parts.push(part);
            }
        }
    }
    parts
}

/// The first list in a file.
fn list<'a, 'i>(file: &'a roxmltree::Document<'i>) -> Option<Xml<'a, 'i>> {
    let mut parts = file.root_element().children();
    parts.find(|c| c.has_tag_name("prop.list"))
}

/// `None`: nothing is there, or what is there is hidden.
fn area(list: Xml<'_, '_>, depth: usize) -> Option<Area> {
    if let Some(split) = value(list, "Splitter").filter(|_| depth < 64) {
        let part = |place: &str, shown: &str| {
            let part = value(split, place).filter(|_| is(split, shown, true))?;
            area(part, depth + 1)
        };
        return match (part("Sub1", "Sub1Vis"), part("Sub2", "Sub2Vis")) {
            (Some(first), Some(second)) => Some(Area::Split {
                side_by_side: is(split, "Orient", false),
                share: number(split, "Place").unwrap_or(0.5).clamp(0.02, 0.98),
                parts: Box::new([first, second]),
            }),
            (first, second) => first.or(second),
        };
    }
    let group = value(list, "Frame").filter(|g| is(*g, "Vis", true))?;
    let (mut panels, mut open) = (Vec::new(), Vec::new());
    for panel in parts(group, "TabIDs") {
        panels.extend(panel.text().map(str::to_owned));
    }
    for one in parts(group, "StackedViewOpen") {
        open.push(one.has_tag_name("true"));
    }
    let flags = number(group, "StackedViewFlags").unwrap_or(0.) as u32;
    (!panels.is_empty()).then(|| {
        Area::Group(Group {
            front: number(group, "CurrTab").unwrap_or(0.) as usize,
            stacked: flags & 1 != 0,
            solo: flags & 2 != 0,
            open,
            panels,
        })
    })
}

fn window(list: Xml<'_, '_>) -> Option<Window> {
    let mut numbers: Vec<f32> = Vec::new();
    for number in parts(list, "SzPos") {
        numbers.extend(number.text().and_then(|n| n.trim().parse::<f32>().ok()));
    }
    Some(Window {
        place: numbers.try_into().unwrap_or([0., 0., 1920., 1080.]),
        area: area(list, 0)?,
    })
}

/// Reads a workspace file of AE's.
pub fn read(text: &str) -> Option<AeWorkspace> {
    let file = roxmltree::Document::parse(text).ok()?;
    let list = list(&file)?;
    let mut floating = Vec::new();
    for n in 1..64 {
        let Some(own) = value(list, &format!("TopLevelFrame-{n}")) else {
            break;
        };
        floating.extend(window(own));
    }
    Some(AeWorkspace {
        name: value(list, "UserName")?.text()?.trim().to_owned(),
        main: window(value(list, "TopLevelFrame-0")?)?,
        floating,
    })
}

/// The panel of a script in a workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptPanel {
    /// Its file: `Motion Tools 2.jsxbin`.
    pub script: String,
    /// BAE's panel for it, if it has the script.
    pub panel: String,
    /// The panels of BAE's it is a tab with.
    pub beside: Vec<String>,
}

impl AeWorkspace {
    /// The panels of scripts in it.
    pub fn script_panels(&self) -> Vec<ScriptPanel> {
        fn groups<'a>(area: &'a Area, out: &mut Vec<&'a Group>) {
            match area {
                Area::Split { parts, .. } => parts.iter().for_each(|p| groups(p, out)),
                Area::Group(group) => out.push(group),
            }
        }
        let mut all = Vec::new();
        for window in std::iter::once(&self.main).chain(&self.floating) {
            groups(&window.area, &mut all);
        }
        let mut found: Vec<ScriptPanel> = Vec::new();
        for group in all {
            for panel in &group.panels {
                let Some(script) = panel.strip_prefix(SCRIPT) else {
                    continue;
                };
                let Some(id) = panel_id(panel).filter(|id| found.iter().all(|f| f.panel != *id))
                else {
                    continue;
                };
                let others = group.panels.iter().filter(|p| *p != panel);
                found.push(ScriptPanel {
                    script: script.to_owned(),
                    panel: id,
                    beside: others.filter_map(|p| panel_id(p)).collect(),
                });
            }
        }
        found
    }

    /// The names of the panels in it that BAE does not have (`known`).
    pub fn left_out(&self, known: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut left_out = Vec::new();
        self.layout(known, &mut left_out, None);
        left_out
    }

    /// It as BAE's. A panel that is not there (`known`) is left out, and its
    /// name goes to `left_out`. `size`: the place BAE's panels have. AE keeps the shares of
    /// the panels when a workspace comes from a window of another size (26.2.1).
    pub fn layout(
        &self,
        known: &dyn Fn(&str) -> bool,
        left_out: &mut Vec<String>,
        size: Option<[f32; 2]>,
    ) -> Layout {
        let mut made = Made {
            known,
            left_out,
            there: Vec::new(),
        };
        let [.., width, height] = self.main.place;
        let root = made.node(&self.main.area, size.unwrap_or([width, height]));
        let mut layout = Layout {
            root: root.unwrap_or_else(|| Node::tabs(&["composition"])),
            floating: Vec::new(),
            closed: Vec::new(),
        };
        for window in &self.floating {
            let [left, top, width, height] = window.place;
            let size = [width.max(160.), height.max(80.)];
            if let Some(root) = made.node(&window.area, size) {
                // (On the screen, as AE's; off every screen, BAE opens it over its window.)
                let at = Some([left, top]);
                let mut frame = FloatingFrame::new(Frame::new(&[]), at, size);
                frame.root = root;
                layout.floating.push(frame);
            }
        }
        layout
    }
}

struct Made<'a> {
    known: &'a dyn Fn(&str) -> bool,
    left_out: &'a mut Vec<String>,
    /// The panels put somewhere: each is in one place.
    there: Vec<String>,
}

impl Made<'_> {
    fn node(&mut self, area: &Area, size: [f32; 2]) -> Option<Node> {
        let (side_by_side, share, parts) = match area {
            Area::Group(group) => return self.group(group).map(Node::Frame),
            Area::Split {
                side_by_side,
                share,
                parts,
            } => (*side_by_side, *share, parts),
        };
        let along = usize::from(!side_by_side);
        let mut sized = Vec::new();
        for (part, share) in parts.iter().zip([share, 1. - share]) {
            let mut size = size;
            size[along] *= share;
            if let Some(node) = self.node(part, size) {
                sized.push((size[along], node));
            }
        }
        let axis = if side_by_side {
            Axis::Row
        } else {
            Axis::Column
        };
        let (mut children, mut sizes) = (Vec::new(), Vec::new());
        // AE splits in two, again and again: BAE has them next to each other.
        for (size, node) in sized {
            match node {
                Node::Split {
                    axis: inner,
                    children: nodes,
                    sizes: of,
                } if inner == axis => {
                    let whole: f32 = of.iter().sum();
                    children.extend(nodes);
                    sizes.extend(of.iter().map(|s| s / whole.max(1.) * size));
                }
                node => {
                    children.push(node);
                    sizes.push(size);
                }
            }
        }
        match children.len() {
            0 | 1 => children.pop(),
            _ => Some(Node::Split {
                axis,
                children,
                sizes,
            }),
        }
    }

    fn group(&mut self, group: &Group) -> Option<Frame> {
        let (mut ids, mut front, mut open) = (Vec::new(), 0, Vec::new());
        for (at, panel) in group.panels.iter().enumerate() {
            let id = panel_id(panel).filter(|id| (self.known)(id));
            let Some(id) = id else {
                let name = panel_name(panel).to_owned();
                if !OF_AE_ONLY.contains(&&**panel) && !self.left_out.contains(&name) {
                    self.left_out.push(name);
                }
                continue;
            };
            if self.there.contains(&id) {
                continue;
            }
            if at == group.front {
                front = ids.len();
            }
            if group.open.get(at) == Some(&true) {
                open.push(id.clone());
            }
            self.there.push(id.clone());
            ids.push(id);
        }
        let named = |ids: &[String]| Frame::new(&ids.iter().map(|i| &**i).collect::<Vec<_>>());
        let frame = (!ids.is_empty()).then(|| named(&ids).active(front))?;
        Some(match (group.stacked, group.solo) {
            (false, _) => frame,
            (true, true) => frame.stacked(None),
            (true, false) => {
                let open: Vec<_> = open.iter().map(|i| &**i).collect();
                frame.stacked(None).multi(&open)
            }
        })
    }
}

/// Whose a workspace is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    /// The one in use when AE wrote its preferences.
    InUse,
    /// One the user made.
    Users,
    /// One of AE's own, changed: only of those there are files.
    AesOwn,
}

/// The workspaces in `folder`, the settings of an After Effects: the one `in_use`, the
/// user's own, then what the user changed of AE's.
pub fn all_in(folder: &Path, in_use: Option<&str>) -> Vec<(AeWorkspace, Whose)> {
    let of_ae = built_in(folder);
    // (The folder itself too: somebody can have copied only these files.)
    let mut folders = entries(folder);
    folders.push(folder.to_owned());
    let mut files = Vec::new();
    for folder in folders {
        for file in entries(&folder) {
            if name(&file).starts_with("UserWorkspace") && name(&file).ends_with(".xml") {
                let written = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
                files.push((written, file));
            }
        }
    }
    // One as it was made and as it is now are two files: the later one.
    files.cold_sort_by(|a, b| b.cmp(a));
    let mut found: Vec<(AeWorkspace, Whose)> = Vec::new();
    for (_, file) in files {
        if let Some(workspace) = std::fs::read_to_string(file).ok().and_then(|t| read(&t))
            && !found.iter().any(|(f, _)| f.name == workspace.name)
        {
            let whose = if in_use == Some(&*workspace.name) {
                Whose::InUse
            } else if of_ae.contains(&workspace.name) {
                Whose::AesOwn
            } else {
                Whose::Users
            };
            found.push((workspace, whose));
        }
    }
    found.cold_sort_by(|(a, whose_a), (b, whose_b)| (whose_a, &a.name).cmp(&(whose_b, &b.name)));
    found
}

/// The names of AE's own workspaces, in the language it runs in.
fn built_in(version: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for file in entries(version) {
        if !(name(&file).starts_with("Workspaces") && name(&file).ends_with(".xml")) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        if let Ok(xml) = roxmltree::Document::parse(&text)
            && let Some(list) = list(&xml)
        {
            for own in parts(list, "BuiltIns") {
                names.extend(own.text().map(str::to_owned));
            }
        }
    }
    names
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A list of AE's: names and values.
    fn list(pairs: &[(&str, String)]) -> String {
        let pair = |(key, value): &(&str, String)| {
            format!("<prop.pair>\n<key>{key}</key>\n{value}\n</prop.pair>\n")
        };
        let pairs: String = pairs.iter().map(pair).collect();
        format!("<prop.list>\n{pairs}</prop.list>")
    }

    fn array(kind: &str, values: &[&str]) -> String {
        let one = |v: &&str| match kind {
            "bool" => format!("<{v}/>\n"),
            _ => format!("<{kind}>{v}</{kind}>\n"),
        };
        let values: String = values.iter().map(one).collect();
        format!("<array>\n<array.type><{kind}/></array.type>\n{values}</array>")
    }

    fn split(side_by_side: bool, share: f32, first: String, second: Option<String>) -> String {
        let shown = |shown: bool| format!("<{shown}/>");
        let mut parts = vec![
            ("Orient", shown(side_by_side)),
            ("Place", format!("<float>{share}</float>")),
            ("Sub1", first),
            ("Sub1Vis", shown(true)),
        ];
        parts.extend(second.clone().map(|s| ("Sub2", s)));
        parts.push(("Sub2Vis", shown(second.is_some())));
        list(&[("Splitter", list(&parts))])
    }

    fn group(panels: &[&str], front: usize, flags: u32, open: &[&str]) -> String {
        let int = |n: usize| format!("<int type='signed' size='32'>{n}</int>");
        list(&[(
            "Frame",
            list(&[
                ("CurrTab", int(front)),
                ("StackedViewFlags", int(flags as usize)),
                ("StackedViewOpen", array("bool", open)),
                ("TabIDs", array("string", panels)),
                ("Vis", "<true/>".to_owned()),
            ]),
        )])
    }

    /// A workspace file as AE 26.2.1 writes them: an extension that is not in
    /// BAE, a stack, and a window of its own.
    pub(crate) fn file(name: &str) -> String {
        let top = split(
            true,
            0.2,
            group(&["AE Project", "AE Effect Controls"], 1, 4, &[]),
            Some(split(
                true,
                0.25,
                group(
                    &["AE CEP Extension-com.example.none", "ConsolePanel"],
                    0,
                    4,
                    &[],
                ),
                Some(group(&["AE Composition", "AE Layer"], 0, 4, &[])),
            )),
        );
        let left = split(false, 0.6, top, Some(group(&["AE Timeline"], 0, 4, &[])));
        let stack = ["AEGP_PropertiesPal", "AEGP_Info", "AEGP_CharacterPalette"];
        let right = group(&stack, 2, 5, &["true", "false", "true"]);
        let window = |place: [&str; 4], area: String| {
            let whole = split(false, 0.5, area, None);
            let area = whole.trim_start_matches("<prop.list>\n");
            let place = array("float", &place);
            format!("<prop.list>\n<prop.pair>\n<key>SzPos</key>\n{place}\n</prop.pair>\n{area}")
        };
        let main = window(
            ["0", "30", "1000", "500"],
            split(true, 0.8, left, Some(right)),
        );
        let preview = group(&["AEGP_TimePal", "AE Project"], 0, 6, &[]);
        let floating = window(["700", "130", "210", "167"], preview);
        let whole = list(&[
            ("DVA_Wrkspce", "<float>1.2</float>".to_owned()),
            ("TopLevelFrame-0", main),
            ("TopLevelFrame-1", floating),
            ("UserName", format!("<ustring>{name}</ustring>")),
        ]);
        format!("<?xml version='1.0'?>\n<prop.map version='4'>\n{whole}\n</prop.map>\n")
    }

    #[test]
    fn a_workspace_of_ae_is_laid_out_the_same() {
        let read = read(&file("剪辑")).unwrap();
        assert_eq!(read.name, "剪辑");
        let mut left_out = Vec::new();
        let known = |id: &str| !id.starts_with("cep.");
        let layout = read.layout(&known, &mut left_out, None);
        assert_eq!(left_out, ["com.example.none"]);
        // (Parts of a part: a hundredth of a point does not matter.)
        let whole = |sizes: &[f32]| -> Vec<f32> {
            let rounded = sizes.iter().map(|s| (s * 100.0).round() / 100.0);
            rounded.collect()
        };

        let Node::Split {
            axis: Axis::Row,
            children,
            sizes,
        } = &layout.root
        else {
            panic!("{:?}", layout.root)
        };
        assert_eq!(whole(sizes), [800., 200.]);
        let Node::Split {
            axis: Axis::Column,
            children: left,
            sizes,
        } = &children[0]
        else {
            panic!("{:?}", children[0])
        };
        assert_eq!(whole(sizes), [300., 200.]);
        // Without the extension's group its room is the viewer's.
        let Node::Split { sizes, .. } = &left[0] else {
            panic!("{:?}", left[0])
        };
        assert_eq!(sizes.len(), 2);
        let frames = layout.frames();
        let tabs = |at: usize| {
            let tabs = frames[at].tabs.iter().map(|t| t.as_str());
            tabs.collect::<Vec<_>>()
        };
        assert_eq!(tabs(0), ["project", "effect_controls"]);
        assert_eq!(frames[0].active, 1);
        assert_eq!(tabs(1), ["composition", "layer"]);
        assert_eq!(tabs(2), ["timeline"]);
        assert_eq!(tabs(3), ["properties", "info", "character"]);
        assert!(frames[3].stacked);
        let open = frames[3].expanded_panels.as_ref().unwrap();
        let open: Vec<_> = open.iter().map(|p| p.as_str()).collect();
        assert_eq!(open, ["properties", "character"]);
        // The window of its own; the Project panel is docked already.
        assert_eq!(layout.floating.len(), 1);
        assert_eq!(layout.floating[0].pos, Some([700., 130.]));
        assert_eq!(tabs(4), ["preview"]);
        // In a larger window the shares are the same.
        let larger = read.layout(&known, &mut left_out, Some([2000., 500.]));
        let Node::Split { sizes, .. } = &larger.root else {
            panic!("{:?}", larger.root)
        };
        assert_eq!(whole(sizes), [1600., 400.]);
    }

    #[test]
    fn the_workspaces_of_an_ae_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        let put = |path: &str, text: &str| {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let own = list(&[("BuiltIns", array("ustring", &["默认", "标准"]))]);
        let own = format!("<?xml version='1.0'?><prop.map version='4'>{own}</prop.map>");
        put("26.2/Workspaces-CN.xml", &own);
        put("26.2/修改后的工作区/UserWorkspace.xml", &file("默认"));
        put("26.2/修改后的工作区/UserWorkspace_1.xml", &file("剪辑"));
        put("26.2/修改后的工作区/UserWorkspace_2.xml", "<prop.map/>");
        put("26.2/修改后的工作区/UserWorkspace_3.xml", &file("标准"));
        put("26.2/原始用户工作区/UserWorkspace.xml", &file("剪辑"));
        put("copied/UserWorkspace.xml", &file("Mine"));
        let all = |folder: &str, in_use| -> Vec<_> {
            let all = all_in(&dir.path().join(folder), in_use).into_iter();
            all.map(|(w, whose)| (w.name, whose)).collect()
        };
        let is = |name: &str, whose| (name.to_owned(), whose);
        let (users, aes) = (is("剪辑", Whose::Users), is("默认", Whose::AesOwn));
        let used = [is("标准", Whose::InUse), users.clone(), aes.clone()];
        assert_eq!(all("26.2", Some("标准")), used);
        let changed = [users, is("标准", Whose::AesOwn), aes];
        assert_eq!(all("26.2", None), changed);
        assert_eq!(all("copied", None), [is("Mine", Whose::Users)]);
        assert!(all("none", None).is_empty());
    }

    #[test]
    fn the_panels_of_scripts_are_found_with_their_neighbours() {
        let text = file("a").replacen(
            "<string>AEGP_Info</string>",
            "<string>Adobe Scripting-Motion Tools 2.jsxbin</string>",
            1,
        );
        let panels = read(&text).unwrap().script_panels();
        assert_eq!(panels.len(), 1);
        assert_eq!(panels[0].script, "Motion Tools 2.jsxbin");
        assert!(panels[0].panel.starts_with("scriptui."));
        assert_eq!(panels[0].beside, ["properties", "character"]);
        assert!(read(&file("a")).unwrap().script_panels().is_empty());
    }
}

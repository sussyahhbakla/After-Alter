//! AE's menu command numbers, as scripts use them (`app.findMenuCommandId`,
//! `app.executeCommand`).

/// The number `app.findMenuCommandId` gives for `item` (0: none).
pub fn script_id(item: &crate::Item) -> u32 {
    if item.action == "app.settings" {
        const PAGES: &[(&str, u32)] = include!(concat!(env!("OUT_DIR"), "/settings_ids.rs"));
        return PAGES
            .iter()
            .find(|(name, _)| *name == item.title)
            .map_or(0, |(_, id)| *id);
    }
    let native = item.ae;
    // Save Frame As ▸ File. AE's lookup goes by the words alone, which are those of Import ▸ File
    // as well: it gives the number of that, 2003.
    const FRAME_AS_FILE: u32 = 15335425;
    match item.action {
        _ if native == FRAME_AS_FILE => return 2104,
        // Their words in AE's menu say what they undo ("Can't Undo" with nothing done).
        "edit.undo" => return 16,
        "edit.redo" => return 2035,
        _ => {}
    }
    const IDS: &[(u32, u32)] = include!(concat!(env!("OUT_DIR"), "/script_ids.rs"));
    IDS.binary_search_by_key(&native, |&(key, _)| key)
        .map_or(0, |index| IDS[index].1)
}

/// Layer ▸ Layer Styles, whose items are listed at run time: 9000 and on in the menu's order.
const STYLES: [(&str, &str); 9] = [
    ("Drop Shadow", r#"{"operation":"add","style":"dropShadow"}"#),
    (
        "Inner Shadow",
        r#"{"operation":"add","style":"innerShadow"}"#,
    ),
    ("Outer Glow", r#"{"operation":"add","style":"outerGlow"}"#),
    ("Inner Glow", r#"{"operation":"add","style":"innerGlow"}"#),
    (
        "Bevel and Emboss",
        r#"{"operation":"add","style":"bevelEmboss"}"#,
    ),
    ("Satin", r#"{"operation":"add","style":"chromeFX"}"#),
    (
        "Color Overlay",
        r#"{"operation":"add","style":"solidFill"}"#,
    ),
    (
        "Gradient Overlay",
        r#"{"operation":"add","style":"gradientFill"}"#,
    ),
    ("Stroke", r#"{"operation":"add","style":"frameFX"}"#),
];

/// The item `app.executeCommand(id)` runs.
pub fn menu_command(id: u64) -> Option<crate::Item> {
    let style = |(title, params)| crate::Item {
        ae: crate::BAE_ONLY,
        title,
        action: "motion.layer.styles",
        params,
        owner: crate::Owner::B,
        status: crate::Status::Done,
        platform: crate::Platform::All,
        sorted: false,
    };
    // Numbers scripts have from older versions and AE still runs: 3131 and
    // 2359, the page where they ask the user to let them write files; menu
    // lookup returns 3216.
    let command = match id {
        9000..=9008 => return Some(style(STYLES[(id - 9000) as usize])),
        3744 => return Some(style(("Remove All", r#"{"operation":"remove_all"}"#))),
        2359 | 3131 => 3216,
        id => id,
    };
    menu_item(&|item| u64::from(script_id(item)) == command)
}

/// The first item scripts can run that `check` accepts, in AE's order.
pub fn menu_item(check: &impl Fn(&crate::Item) -> bool) -> Option<crate::Item> {
    fn visit(nodes: &[crate::Node], check: &impl Fn(&crate::Item) -> bool) -> Option<crate::Item> {
        for node in nodes {
            match node {
                crate::Node::Item(i) if script_id(i) != 0 && i.platform.current() && check(i) => {
                    return Some(*i);
                }
                crate::Node::Submenu(s) if s.platform.current() => {
                    if let Some(i) = visit(s.children, check) {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    }
    crate::menus()
        .iter()
        .find_map(|(_, nodes)| visit(nodes, check))
        .or_else(|| {
            cfg!(target_os = "macos")
                .then(|| visit(crate::mac_app_menu(), check))
                .flatten()
        })
}

#[test]
fn script_commands_open_the_named_preference_page() {
    for id in [3131, 3216] {
        let item = menu_command(id).unwrap();
        assert_eq!(item.action, "app.settings");
        assert_eq!(item.params, r#"{"page":"scripting_expressions"}"#);
        assert_eq!(script_id(&item), 3216);
    }
    assert_eq!(
        menu_command(3203).unwrap().params,
        r#"{"page":"composition"}"#
    );
    assert!(menu_command(0).is_none());
    // As older scripts ask for them.
    assert_eq!(script_id(&menu_command(2359).unwrap()), 3216);
    let frame = menu_command(2104).unwrap();
    assert_eq!(frame.action, "motion.comp.save_frame_as_file");
    assert_eq!(script_id(&frame), 2104);
    // The words alone are Import ▸ File's.
    assert_eq!(
        menu_command(2003).unwrap().action,
        "motion.file.import_file"
    );
    assert_eq!(menu_command(16).unwrap().action, "edit.undo");
    assert_eq!(menu_command(2035).unwrap().action, "edit.redo");
    assert_eq!(menu_command(9008).unwrap().title, "Stroke");
    assert!(menu_command(9009).is_none());
}

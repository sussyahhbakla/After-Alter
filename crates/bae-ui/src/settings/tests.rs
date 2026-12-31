use super::*;
use bae_prefs::keys;
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

struct State {
    dialog: SettingsDialog,
    outcomes: Vec<Outcome>,
}

fn harness(page: &str, prefs: &Preferences) -> Harness<'static, State> {
    harness_in(700.0, page, prefs)
}

/// In a window `high` points high.
fn harness_in(high: f32, page: &str, prefs: &Preferences) -> Harness<'static, State> {
    let mut dialog = SettingsDialog::default();
    dialog.open(Some(page), prefs);
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, high))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if crate::testing::first_pass_installs_fonts(ui.ctx()) {
                    return;
                }
                let o = s.dialog.show(ui.ctx());
                if o != Outcome::None {
                    s.outcomes.push(o);
                }
            },
            State {
                dialog,
                outcomes: Vec::new(),
            },
        );
    h.run();
    h
}

fn toggled(h: &Harness<'_, State>, label: &str) -> bool {
    h.query_all_by_label(label)
        .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::CheckBox)
        .find_map(|n| n.accesskit_node().toggled())
        .unwrap_or_else(|| panic!("no checkbox {label:?}"))
        == Toggled::True
}

/// The [`Item::Fold`]s of `items`.
fn folds(items: &'static [Item]) -> Vec<(&'static str, &'static [Item])> {
    let of = |item: &'static Item| match item {
        Item::Group(_, inside) => folds(inside),
        Item::Fold(title, inside) => vec![(*title, *inside)],
        _ => Vec::new(),
    };
    items.iter().flat_map(of).collect()
}

/// A performance level fills in the details; a detail changed by hand makes it Custom, with
/// the other details as they were; another level sets them all again.
#[test]
fn a_level_sets_the_details_and_a_detail_makes_it_custom() {
    let details = |level: &str| {
        let (frames, processes) = if level == "low" { (1, 2) } else { (3, 8) };
        vec![
            (keys::FRAMES_AT_ONCE, Value::from(frames)),
            (keys::PLUG_IN_PROCESSES, Value::from(processes)),
        ]
    };
    let mut dialog = SettingsDialog::default();
    dialog.set_levels(Levels {
        automatic: "high",
        details,
    });
    dialog.open(Some("memory_cpu"), &Preferences::default());
    let now = |dialog: &SettingsDialog| {
        let draft = dialog.draft();
        let number = |key| draft.int(key);
        let level = draft.str(keys::PERFORMANCE_LEVEL).to_owned();
        (
            level,
            number(keys::FRAMES_AT_ONCE),
            number(keys::PLUG_IN_PROCESSES),
        )
    };
    dialog.set(keys::PERFORMANCE_LEVEL, "low");
    assert_eq!(now(&dialog), ("low".into(), 1, 2));
    dialog.set(keys::FRAMES_AT_ONCE, 2);
    assert_eq!(now(&dialog), ("custom".into(), 2, 2));
    dialog.set(keys::PERFORMANCE_LEVEL, "auto");
    assert_eq!(now(&dialog), ("auto".into(), 3, 8));
}

/// A processor's graphics can have a long name (the driver names the processor and its own
/// name for the graphics): what stands after and below the list stays on the page.
#[test]
fn a_long_name_of_a_card_pushes_nothing_off_the_page() {
    let long = "AMD Ryzen 9 7950X 16-Core Processor (RADV RAPHAEL_MENDOCINO)";
    let mut h = harness("memory_cpu", &Preferences::default());
    let dialog = &mut h.state_mut().dialog;
    dialog.set_graphics_cards(
        vec![
            "AMD Radeon RX 7900 XT (RADV NAVI31)".to_owned(),
            long.to_owned(),
        ],
        long,
    );
    h.run();
    let buttons = h.get_by_label("OK").rect().left();
    let word = h.get_by_label("After a restart").rect();
    assert!(
        word.right() < buttons,
        "{word:?} reaches the buttons at {buttons}"
    );
}

/// Every control of every page is in the dialog (by its label) and checkboxes
/// show their AE default.
#[test]
fn every_page_has_its_controls_with_defaults() {
    let prefs = Preferences::default();
    for page in PAGES {
        let mut h = harness(page.id, &prefs);
        // What is shut away is not there until the user opens it.
        for (title, inside) in folds(page.items) {
            let mut first = "";
            schema::visit_here(inside, &mut |p| first = p.label);
            assert!(h.query_all_by_label(first).next().is_none(), "{first}");
            h.get_by_label(title).click();
            h.run();
        }
        assert!(
            h.query_all_by_label(page.title).next().is_some(),
            "page title {}",
            page.title
        );
        let mut check = |p: &'static Pref| {
            if p.label.is_empty() || p.quiet || p.kind == Kind::Path {
                return;
            }
            assert!(
                h.query_all_by_label(p.label).next().is_some(),
                "{}: no control labeled {:?}",
                page.id,
                p.label
            );
            if p.kind == Kind::Bool {
                assert_eq!(
                    toggled(&h, p.label),
                    prefs.bool(p.key),
                    "{}: default of {:?}",
                    page.id,
                    p.label
                );
            }
        };
        schema::visit_here(page.items, &mut check);
    }
    // Platform-only controls: "Use System Shortcut Keys" is macOS only.
    let h = harness("composition", &prefs);
    assert_eq!(
        h.query_all_by_label("Use System Shortcut Keys")
            .next()
            .is_some(),
        cfg!(target_os = "macos")
    );
}

#[test]
fn ok_returns_the_edits_cancel_drops_them() {
    let prefs = Preferences::default();
    let mut h = harness("composition", &prefs);
    h.get_by_label("Default Spatial Interpolation to Linear")
        .click();
    h.run();
    assert!(!toggled(&h, "Default Spatial Interpolation to Linear"));
    h.get_by_label("OK").click();
    h.run();
    let [Outcome::Ok(saved)] = h.state().outcomes.as_slice() else {
        panic!("{:?}", h.state().outcomes);
    };
    assert!(
        !saved.bool(keys::DEFAULT_SPATIAL_LINEAR),
        "AE 26's default is on; one click turned it off"
    );
    assert!(!h.state().dialog.is_open());

    let mut h = harness("appearance", &prefs);
    h.get_by_label("Show Tool Tips").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert_eq!(h.state().outcomes, [Outcome::Cancel]);
}

/// Where the list of pages has no room for all, the page shown is one of those in sight: when
/// the dialog opens on it, and as Previous and Next go on.
#[test]
fn the_list_shows_the_page_that_is_open() {
    const HIGH: f32 = 420.0;
    let (first, last) = (PAGES[0], PAGES[PAGES.len() - 1]);
    let mut h = harness_in(HIGH, last.id, &Preferences::default());
    let in_sight = |h: &Harness<'_, State>, title: &str| {
        let top = h.get_by_label("OK").rect().top();
        let rows = h.query_all_by_label(title).map(|n| n.rect());
        let mut rows = rows.filter(|r| r.right() < 300.0);
        rows.any(|r| r.top() > top - 8.0 && r.bottom() < HIGH)
    };
    assert!(in_sight(&h, last.title) && !in_sight(&h, first.title));
    h.get_by_label("Next").click();
    h.run();
    assert!(in_sight(&h, first.title) && !in_sight(&h, last.title));
}

/// Esc closed the whole dialog, with all that was changed in it, when a list was open.
#[test]
fn escape_closes_an_open_list_first() {
    let mut h = harness("memory_cpu", &Preferences::default());
    let list = h.query_all_by_role(egui::accesskit::Role::ComboBox).next();
    list.expect("a list").click();
    h.run();
    assert!(egui::Popup::is_any_open(&h.ctx));
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!egui::Popup::is_any_open(&h.ctx));
    assert!(h.state().dialog.is_open());
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().outcomes, [Outcome::Cancel]);
}

#[test]
fn escape_cancels() {
    let mut h = harness("startup_repair", &Preferences::default());
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().outcomes, [Outcome::Cancel]);
}

/// A page the host has no use for is not in the list, Previous and Next go past it, and whoever
/// asks for it gets the first one. What was set on it stays.
#[test]
fn a_page_can_be_left_out() {
    let at = |id: &str| PAGES.iter().position(|p| p.id == id).unwrap();
    let (before, after) = (PAGES[at("updates") - 1], PAGES[at("updates") + 1]);
    let mut prefs = Preferences::default();
    prefs.set("updates.check_automatically", false);
    let mut h = harness(before.id, &prefs);
    assert!(h.query_by_label("Updates").is_some());
    let dialog = std::mem::take(&mut h.state_mut().dialog);
    h.state_mut().dialog = dialog.without_pages(&["updates"]);
    h.run();
    assert!(h.query_by_label("Updates").is_none());
    h.get_by_label("Next").click();
    h.run();
    assert_eq!(h.state().dialog.page(), after.id);
    h.get_by_label("Previous").click();
    h.run();
    assert_eq!(h.state().dialog.page(), before.id);
    h.state_mut().dialog.open(Some("updates"), &prefs);
    h.run();
    assert_eq!(h.state().dialog.page(), PAGES[0].id);
    assert!(!h.state().dialog.draft().bool("updates.check_automatically"));
}

/// AE 26: Previous / Next wrap around and are never disabled.
#[test]
fn previous_next_wrap_and_page_list() {
    let mut h = harness("startup_repair", &Preferences::default());
    assert!(!h.get_by_label("Previous").accesskit_node().is_disabled());
    h.get_by_label("Previous").click();
    h.run();
    assert_eq!(h.state().dialog.page(), PAGES[PAGES.len() - 1].id);
    h.get_by_label("Next").click();
    h.run();
    assert_eq!(h.state().dialog.page(), "startup_repair");
    h.get_by_label("Next").click();
    h.run();
    assert_eq!(h.state().dialog.page(), "project");
    h.get_by_label("Grids & Guides").click();
    h.run();
    assert_eq!(h.state().dialog.page(), "grids_guides");
}

#[test]
fn dependent_controls_gray_out() {
    let mut h = harness("project", &Preferences::default());
    let enabled = |h: &Harness<'_, State>| {
        h.query_all_by_label("Save Every Interval")
            .any(|n| !n.accesskit_node().is_disabled())
    };
    assert!(enabled(&h));
    h.get_by_label("Save Every:").click();
    h.run();
    assert!(!enabled(&h), "the interval follows Save Every");
    // Choose Folder... follows Auto-Save Location (a radio value).
    let choose = |h: &Harness<'_, State>| {
        h.query_all_by_label("Choose Folder...")
            .all(|n| n.accesskit_node().is_disabled())
    };
    assert!(choose(&h));
}

/// BAE's File Association group, last on Startup & Repair: the app opening
/// After Effects projects as the host reports it, Set to BAE / Restore to
/// After Effects greyed when the host says so (After Effects not installed,
/// or already the default).
#[test]
#[cfg(any(target_os = "macos", windows))]
fn file_association_shows_the_default_app_and_greys_buttons() {
    let mut dialog = SettingsDialog::default().with_host_buttons(&[
        "startup_repair.aep_set_bae",
        "startup_repair.aep_restore_ae",
    ]);
    dialog.open(Some("startup_repair"), &Preferences::default());
    dialog.set_info("<AepDefaultApp>", "Adobe After Effects 2026");
    dialog.set_button_enabled("startup_repair.aep_restore_ae", false);
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, 900.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if !crate::testing::first_pass_installs_fonts(ui.ctx()) {
                    s.dialog.show(ui.ctx());
                }
            },
            State {
                dialog,
                outcomes: Vec::new(),
            },
        );
    h.run();
    h.get_by_label("File Association");
    h.get_by_label("Opens After Effects Projects (.aep):");
    h.get_by_label("Adobe After Effects 2026");
    let disabled =
        |h: &Harness<'_, State>, label: &str| h.get_by_label(label).accesskit_node().is_disabled();
    assert!(!disabled(&h, "Set to BAE"));
    assert!(disabled(&h, "Restore to After Effects"));
    h.get_by_label("Set to BAE").click();
    h.run();
    assert_eq!(
        h.state_mut().dialog.take_requests(),
        ["startup_repair.aep_set_bae"]
    );
    // After Effects installed: both can be used.
    h.state_mut()
        .dialog
        .set_button_enabled("startup_repair.aep_restore_ae", true);
    h.run();
    assert!(!disabled(&h, "Restore to After Effects"));
}

#[test]
fn color_theme_cards() {
    let mut h = harness("appearance", &Preferences::default());
    h.get_by_label("Light").click();
    h.run();
    assert_eq!(h.state().dialog.draft().str(keys::COLOR_THEME), "light");
}

#[test]
fn unknown_page_opens_the_first_page() {
    let h = harness("nope", &Preferences::default());
    assert_eq!(h.state().dialog.page(), "startup_repair");
}

#[test]
fn color_theme_changes_grays_only() {
    use crate::theme::{self, Appearance, color};
    assert_eq!(
        theme::adjust(color::PANEL, Appearance::Darkest),
        color::PANEL
    );
    let dark = theme::adjust(color::PANEL, Appearance::Dark);
    assert!(dark.r() > color::PANEL.r() && dark.r() == dark.g());
    let light = theme::adjust(color::PANEL, Appearance::Light);
    assert!(light.r() > 0xc0, "{light:?}");
    assert!(
        theme::adjust(color::TEXT, Appearance::Light).r() < 0x80,
        "dark text"
    );
    let red = theme::LABELS[1].1;
    assert_eq!(theme::adjust(red, Appearance::Light), red);
    assert_eq!(
        theme::adjust(color::ACCENT, Appearance::Light),
        color::ACCENT
    );
    assert_eq!(
        theme::adjust(Color32::TRANSPARENT, Appearance::Light),
        Color32::TRANSPARENT
    );
}

#[test]
fn grid_and_safe_margins_follow_preferences() {
    let mut prefs = Preferences::default();
    let g = GridGuides::from_prefs(&prefs);
    assert_eq!(g.spacing, 80.0);
    assert_eq!(g.subdivisions, 4);
    let comp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1920.0, 1080.0));
    let ([action, title], [cc_action, _]) = g.safe_rects(comp);
    assert_eq!(action.width(), 1920.0 * 0.9);
    assert_eq!(title.height(), 1080.0 * 0.8);
    // Center-cut action-safe: the 4:3 action-safe width (1440 x 0.9 = 1296).
    assert!((cc_action[1] - cc_action[0] - 1296.0).abs() < 0.5);
    // The lines (AE 26.2.1): a cross, four ticks, and in a wide picture four from the top of
    // the title-safe rectangle to its bottom.
    let upright = |size: egui::Vec2| {
        let comp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), size);
        let lines = g.safe_lines(comp);
        assert!(lines.iter().flatten().all(|p| comp.contains(*p)));
        let long = lines[6..].iter().map(|[a, b]| (a.x == b.x, a.x, a.y, b.y));
        (lines[..6].len(), long.collect::<Vec<_>>())
    };
    let near = |(up, x, top, bottom): (bool, f32, f32, f32), at: f32| {
        up && (x - at).abs() < 0.5 && (top - 108.0).abs() < 0.5 && (bottom - 972.0).abs() < 0.5
    };
    let (_, long) = upright(vec2(1920.0, 1080.0));
    assert_eq!(long.len(), 4);
    for (line, at) in long.into_iter().zip([312.0, 1608.0, 384.0, 1536.0]) {
        assert!(near(line, at), "{line:?}, not {at}");
    }
    for narrow in [
        vec2(1440.0, 1080.0),
        vec2(787.6, 576.0),
        vec2(1080.0, 1080.0),
        vec2(1080.0, 1920.0),
    ] {
        assert_eq!(upright(narrow), (6, Vec::new()), "{narrow:?}");
    }
    let lines = g.safe_lines(comp);
    let long = |[a, b]: [egui::Pos2; 2]| (a - b).length().round();
    assert_eq!(
        [0, 1, 2, 4].map(|i| long(lines[i])),
        [52.0, 52.0, 52.0, 29.0]
    );
    assert_eq!(lines[2][0], egui::pos2(action.left(), 540.0));
    assert_eq!(lines[5][1], egui::pos2(960.0, action.bottom()));
    prefs.set(bae_prefs::keys::ACTION_SAFE, 20.0);
    prefs.set(bae_prefs::keys::GRID_COLOR, "#ff0000");
    prefs.set(bae_prefs::keys::GRID_STYLE, "dots");
    let g = GridGuides::from_prefs(&prefs);
    assert_eq!(g.safe_rects(comp).0[0].width(), 1920.0 * 0.8);
    assert_eq!(g.grid_color, Color32::from_rgb(255, 0, 0));
    assert_eq!(g.grid_style, "dots");
}

#[test]
fn skins_duplicate_export_import_and_delete() {
    use crate::skin::{self, Skin};
    let mut prefs = Preferences::default();
    prefs.set(keys::SKIN, "nord");
    let mut h = harness("appearance", &prefs);
    // Color Theme is the Adobe skin's.
    assert!(h.get_by_label("Light").accesskit_node().is_disabled());

    h.get_by_label("Duplicate as Custom Skin").click();
    h.run();
    let draft = h.state().dialog.draft();
    let id = draft.str(keys::SKIN).to_owned();
    assert!(id.starts_with(skin::CUSTOM_PREFIX), "{id}");
    let copy = Skin::from_json(&id, draft.custom_skin(&id).unwrap()).unwrap();
    let nord = skin::preset("nord").unwrap();
    assert_eq!((copy.base.as_str(), copy.colors), ("nord", nord.colors));
    assert_eq!(copy.name, "Nord Style Copy");
    // The custom skin's key colors are offered.
    assert!(h.query_all_by_label("Accent Color").next().is_some());

    let (name, file) = h.state().dialog.skin_to_export().unwrap();
    assert_eq!(name, "Nord Style Copy");
    assert_eq!(Skin::from_toml("x", &file).unwrap().colors, nord.colors);

    let imported = h.state_mut().dialog.import_skin(&file).unwrap();
    assert_eq!(imported, "Nord Style Copy");
    let second = h.state().dialog.draft().str(keys::SKIN).to_owned();
    assert_ne!(second, id);
    assert!(h.state_mut().dialog.import_skin("[colors\n").is_err());
    assert_eq!(h.state().dialog.draft().str(keys::SKIN), second);

    h.run();
    h.get_by_label("Delete Skin").click();
    h.run();
    let draft = h.state().dialog.draft();
    assert_eq!(
        draft.str(keys::SKIN),
        "nord",
        "back to the preset it came from"
    );
    assert!(draft.custom_skin(&second).is_none());
    assert!(draft.custom_skin(&id).is_some());
}

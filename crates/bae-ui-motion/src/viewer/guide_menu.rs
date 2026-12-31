//! The right-click menu of a guide in the viewers: its place in numbers and its color (Edit
//! Position…, `dialogs::guide`), Remove Guide, and Guide Templates, which the Composition viewer's
//! grid and guide options have, too. A template has the guides of one item as shares of its size
//! and their colors, in a file as View ▸ Export Guides writes it (`guide-templates` beside the
//! settings).

use std::path::{Path, PathBuf};

use bae_model::PrimPath;
use bae_ui::{PanelContext, tr};
use egui::Ui;

use super::guides::{Guide, guides_of, parse_guides, set_guides, shares_json, usual_color};
use crate::dialogs::guide;
use crate::{common, why};

const FOLDER: &str = "guide-templates";
const EXTENSION: &str = "guides";

/// The folder of the templates; none where BAE keeps nothing.
fn folder(resources: &bae_app::Resources) -> Option<PathBuf> {
    let dirs = resources.get::<bae_platform::AppDirs>()?;
    Some(dirs.config_file(FOLDER))
}

/// The names of the templates in `folder`, as they are listed.
fn names(folder: &Path) -> Vec<String> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let name = |path: PathBuf| {
        let ours = path.extension().is_some_and(|e| e == EXTENSION);
        ours.then(|| path.file_stem()?.to_str().map(str::to_owned))?
    };
    let mut names: Vec<String> = files.filter_map(|file| name(file.path())).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

fn file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.{EXTENSION}"))
}

/// Whether Windows means one of its devices by it (`NUL`, `com1`), also with something after a dot.
fn device(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or_default().trim_end();
    let is = |device: &str| name.eq_ignore_ascii_case(device);
    // (The small raised 1, 2 and 3 count, too.)
    let port = |(at, _): (usize, char)| {
        let (kind, number) = name.split_at(at);
        ["COM", "LPT"].iter().any(|k| kind.eq_ignore_ascii_case(k))
            && matches!(
                number,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
    };
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .into_iter()
        .any(is)
        || name.char_indices().nth(3).is_some_and(port)
}

/// Whether a file can have this name on every system.
pub(crate) fn can_be_named(name: &str) -> bool {
    let bad = |c: char| r#"/\:*?"<>|"#.contains(c) || c.is_control();
    let ends = |c: char| c == '.' || c == ' ';
    (1..=80).contains(&name.len())
        && !device(name)
        && !name.contains(bad)
        && !name.starts_with('.')
        && !name.ends_with(ends)
}

/// Keeps the guides of `item` as the template `name`, instead of one that has the name.
pub(crate) fn save(cx: &PanelContext<'_>, item: &PrimPath, name: &str) {
    let Some(folder) = folder(cx.resources) else {
        return;
    };
    let guides = shares_json(
        name,
        &guides_of(cx.stage, item),
        super::guides::size_of(cx.stage, item),
    );
    let text = serde_json::to_string_pretty(&guides).unwrap_or_default();
    let written =
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(file(&folder, name), text));
    if let Err(error) = written {
        let error = error.to_string();
        why::tell(
            cx.resources.get(),
            "guide template",
            why::NOT_WRITTEN,
            &error,
        );
    }
}

/// The guides of the template `name` instead of those `item` has, in one step.
fn apply(cx: &mut PanelContext<'_>, item: &PrimPath, folder: &Path, name: &str) {
    let size = super::guides::size_of(cx.stage, item);
    let read = std::fs::read_to_string(file(folder, name)).ok();
    match read.and_then(|text| parse_guides(&text, size, usual_color(cx.resources))) {
        Some(guides) if guides != guides_of(cx.stage, item) => set_guides(cx, item, &guides),
        Some(_) => {}
        None => why::say(cx, "guide template", why::NO_GUIDES),
    }
}

/// What a right-click on `guide` of `item` opens.
pub(super) fn show(ui: &mut Ui, cx: &mut PanelContext<'_>, item: &PrimPath, guide: &Guide) {
    // AE's only entry, with the place behind it as AE writes it. (The dialog has its color, too.)
    if ui
        .button(format!("{}  ({:.2})", tr("Edit Position..."), guide.at))
        .clicked()
    {
        guide::edit(cx, item, *guide);
        ui.close();
    }
    if ui.button(tr("Remove Guide")).clicked() {
        let mut guides = guides_of(cx.stage, item);
        guides.retain(|g| !g.same_place(guide));
        set_guides(cx, item, &guides);
        ui.close();
    }
    ui.separator();
    templates(ui, cx, item);
}

/// Guide Templates ▸: a click on a name puts that template's guides there.
pub(super) fn templates(ui: &mut Ui, cx: &mut PanelContext<'_>, item: &PrimPath) {
    let Some(folder) = folder(cx.resources) else {
        return;
    };
    common::submenu(ui, tr("Guide Templates"), &mut |ui| {
        let names = names(&folder);
        for name in &names {
            if ui.button(name).clicked() {
                apply(cx, item, &folder, name);
                ui.close();
            }
        }
        if !names.is_empty() {
            ui.separator();
        }
        let some = !guides_of(cx.stage, item).is_empty();
        let save = egui::Button::new(tr("Save Guides as Template..."));
        if ui.add_enabled(some, save).clicked() {
            guide::name_template(cx, item);
            ui.close();
        }
        if !names.is_empty() {
            common::submenu(ui, tr("Delete Template"), &mut |ui| {
                for name in &names {
                    if ui.button(name).clicked() {
                        let _ = std::fs::remove_file(file(&folder, name));
                        ui.close();
                    }
                }
            });
        }
    });
}

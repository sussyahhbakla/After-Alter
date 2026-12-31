//! What the import window of macOS and Windows asks beside the files, for a system whose file
//! dialogs have no room for it ([`bae_ui::files::FilePicker::asks_how`]): "<Format> Sequence",
//! Force alphabetical order and Create Composition, in a box after the dialog. It comes only
//! where there is something to choose: for one of several numbered pictures. Every other file is
//! read in one way, and a Photoshop file has a question of its own.

use std::path::{Path, PathBuf};

use bae_media::sequence;
use bae_model::PrimPath;
use bae_ui::dialog::{self, Outcome};
use bae_ui::files::ImportSelection;
use bae_ui::{PanelContext, tr};

/// What the chosen files are for.
#[derive(Clone, Debug)]
pub(super) enum For {
    /// New items, in a folder of the project; `comp`: of a composition, whatever is ticked.
    Import {
        folder: Option<PrimPath>,
        comp: bool,
    },
    /// Another file for an item.
    Replace(PrimPath),
    /// The proxy of these.
    Proxy(Vec<PrimPath>),
}

/// The box, with what is ticked in it.
#[derive(Clone, Debug)]
pub struct OptionsDialog {
    what: For,
    paths: Vec<PathBuf>,
    /// "PNG", as After Effects calls the format.
    format: String,
    /// The sequence it would be: "shot_[0001-0024].png", and how many pictures there are.
    row: [String; 2],
    sequence: bool,
    alphabetical: bool,
    create_comp: bool,
}

/// The files of the import window go where they are for; `asked`: their options were in it.
pub(super) fn go_on(cx: &mut PanelContext<'_>, selection: ImportSelection, asked: bool, what: For) {
    let ask = (!asked).then(|| OptionsDialog::new(&selection, &what));
    match ask.flatten() {
        Some(ask) => {
            let dialogs = crate::dialogs::shared(cx.resources);
            dialogs.lock().options_queue.push_back(ask);
        }
        None => take(cx, selection, what),
    }
}

fn take(cx: &mut PanelContext<'_>, selection: ImportSelection, what: For) {
    let mode = super::chosen_mode(&selection);
    let kind = selection.photoshop_kind;
    let mut paths = selection.paths;
    match what {
        For::Import { folder, comp } => {
            let comp = comp || selection.create_comp;
            super::import_into(cx, &paths, folder, None, mode, comp, kind);
        }
        For::Replace(item) => super::replace_with(cx, item, paths.swap_remove(0), mode),
        For::Proxy(items) => super::set_proxy(cx, &items, paths.swap_remove(0), mode),
    }
}

/// After Effects' name for the format of a still picture.
fn format_name(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?;
    let mut formats = super::formats().iter().filter(|f| f.is_image());
    let format = formats.find(|f| {
        let mut all = f.extensions().iter();
        all.any(|e| e.eq_ignore_ascii_case(extension))
    })?;
    Some(match format.id() {
        "exr" => "OpenEXR".to_owned(),
        "webp" => "WebP".to_owned(),
        "tga" => "Targa".to_owned(),
        id => id.to_ascii_uppercase(),
    })
}

impl OptionsDialog {
    /// None: there is nothing to choose.
    fn new(chosen: &ImportSelection, what: &For) -> Option<Self> {
        let first = chosen.paths.first()?;
        let format = format_name(first)?;
        let numbered = |path: &PathBuf| sequence::parse_numbered_name(path.file_name()?.to_str()?);
        let name = numbered(first)?;
        let of_it = |path: &PathBuf| {
            let same = |other| sequence::same_sequence(&name, &other);
            path.parent() == first.parent() && numbered(path).is_some_and(same)
        };
        let row = sequence::detect_sequence(first).ok().flatten()?;
        if row.frames.len() < 2 || !chosen.paths.iter().all(of_it) {
            return None;
        }
        let info = row.info();
        let count = match info.missing.len() {
            0 => tr("{n} pictures").to_owned(),
            gone => tr("{n} pictures, {m} missing").replace("{m}", &gone.to_string()),
        };
        Some(Self {
            what: what.clone(),
            paths: chosen.paths.clone(),
            format,
            row: [
                super::sequence_name(&info),
                count.replace("{n}", &row.frames.len().to_string()),
            ],
            sequence: chosen.sequences,
            alphabetical: chosen.alphabetical,
            create_comp: chosen.create_comp,
        })
    }

    /// False: closed.
    pub(crate) fn ui(&mut self, ctx: &egui::Context, cx: &mut PanelContext<'_>) -> bool {
        let id = egui::Id::new("bae-ui-motion.import-options");
        let title = match &self.what {
            For::Import { .. } => tr("Import File"),
            For::Replace(_) => tr("Replace Footage File"),
            For::Proxy(_) => tr("Set Proxy File"),
        };
        let shown = dialog::window(ctx, id, title, |ui| self.body(ui));
        match shown.unwrap_or(Outcome::None) {
            Outcome::Ok => {
                let chosen = ImportSelection {
                    paths: std::mem::take(&mut self.paths),
                    sequences: self.sequence,
                    alphabetical: self.sequence && self.alphabetical,
                    create_comp: self.create_comp,
                    photoshop_kind: Default::default(),
                };
                take(cx, chosen, self.what.clone());
                false
            }
            Outcome::Cancel => false,
            Outcome::None => !dialog::closed_by_title_bar(ctx, id),
        }
    }

    fn body(&mut self, ui: &mut egui::Ui) -> Outcome {
        ui.set_width(360.0);
        let [name, count] = &self.row;
        ui.add(egui::Label::new(name).wrap());
        ui.label(count);
        ui.add_space(6.0);
        dialog::group(ui, tr("Sequence Options"), |ui| {
            let label = tr("{} Sequence").replace("{}", &self.format);
            bae_ui::widgets::checkbox(ui, &mut self.sequence, &label);
            ui.add_enabled_ui(self.sequence, |ui| {
                let label = tr("Force alphabetical order");
                bae_ui::widgets::checkbox(ui, &mut self.alphabetical, label);
            });
        });
        let import = matches!(self.what, For::Import { .. });
        if matches!(self.what, For::Import { comp: false, .. }) {
            ui.add_space(6.0);
            let label = tr("Create Composition");
            bae_ui::widgets::checkbox(ui, &mut self.create_comp, label);
        }
        let ok = if import { "Import" } else { "OK" };
        dialog::buttons_labeled(ui, true, tr(ok), tr("Cancel"))
    }
}

/// English texts of the box (test of the translations).
#[cfg(test)]
pub(crate) const STRINGS: &[&str] = &[
    "{n} pictures",
    "{n} pictures, {m} missing",
    "Sequence Options",
    "{} Sequence",
    "Force alphabetical order",
    "Create Composition",
    "Import",
];

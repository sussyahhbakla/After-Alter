//! Files given to BAE from outside: a double click, the command line, a later launch. The first
//! project opens, else every file comes in as what it is. What does neither is named, with the
//! reason.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bae_ui::{Invocation, tr};
use bae_ui_motion::actions::ids::{APPLY_PRESET, IMPORT_FILE};

const MISSING: &str = "These files are not there:";
const NO_TEXT: &str = "BAE cannot read the names of these files, they are not in UTF-8. Rename the files, then open them again:";
const LEFT_OUT: &str =
    "A project opens alone. These files were left out; open them again once it is there:";
/// So many are named for each reason.
const NAMED: usize = 10;

pub(crate) const ZH: &[(&str, &str)] = &[
    (MISSING, "找不到这些文件："),
    (
        NO_TEXT,
        "这些文件的名称不是 UTF-8 编码，BAE 无法读取。请给文件改名，然后重新打开：",
    ),
    (
        LEFT_OUT,
        "项目只能单独打开。以下文件没有打开，请在项目打开后再打开它们：",
    ),
];

/// Whether the file opens as a project, by its name.
pub(super) fn is_project(p: &Path) -> bool {
    p.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bae") || ext.eq_ignore_ascii_case("baez"))
        || p.file_name().is_some_and(|n| n == "project.json")
        || crate::files::opens_as_ae(p)
}

/// Opens `project`. `None`: the command takes its name as text, and it is none.
pub(super) fn open(project: &Path) -> Option<Invocation> {
    project.to_str()?;
    super::open_files_invocation(&[project.to_owned()])
}

/// The commands for `paths`, and what the user is told of those that do not come in.
pub(crate) fn sorted(
    paths: &[PathBuf],
    resources: &bae_app::Resources,
) -> (Vec<Invocation>, Option<String>) {
    // A project opens (an After Effects one too, as in AE).
    if let Some(project) = paths.iter().find(|p| is_project(p)) {
        let open = open(project);
        let told = beside(project, paths, open.is_some());
        return (open.into_iter().collect(), told);
    }
    let (missing, mut rest): (Vec<_>, Vec<_>) = paths.iter().cloned().partition(|p| is_missing(p));
    let mut all = Vec::new();
    // A plug-in is installed.
    if let Some(market) = resources.get::<Arc<bae_ui_market::Service>>() {
        let packages = rest.extract_if(.., |p| bae_ui_market::is_package(p));
        all.extend(bae_ui_market::install(market, packages.collect()));
    }
    // (The commands take a name as text.)
    let no_text: Vec<_> = rest.extract_if(.., |p| p.to_str().is_none()).collect();
    // An animation preset goes onto the selected layers, or onto a new one.
    for preset in rest.extract_if(.., |p| bae_ui_motion::is_preset_file(p)) {
        let params = serde_json::json!({ "path": preset.to_string_lossy(), "new_layer": true });
        all.push(Invocation::with_params(APPLY_PRESET, params));
    }
    // Other files are imported.
    if !rest.is_empty() {
        let rest: Vec<_> = rest.iter().map(|p| p.to_string_lossy()).collect();
        let params = serde_json::json!({ "paths": rest });
        all.push(Invocation::with_params(IMPORT_FILE, params));
    }
    (all, told(&[(MISSING, missing), (NO_TEXT, no_text)]))
}

/// What the user is told of the files given together with `project`, and of itself unless it
/// `opens`: the reason is its name then.
pub(super) fn beside(project: &Path, paths: &[PathBuf], opens: bool) -> Option<String> {
    let others = paths.iter().filter(|p| **p != project).cloned();
    let (missing, left_out) = others.partition(|p| is_missing(p));
    let no_text = (!opens).then(|| project.to_owned()).into_iter().collect();
    told(&[(NO_TEXT, no_text), (MISSING, missing), (LEFT_OUT, left_out)])
}

fn is_missing(path: &Path) -> bool {
    matches!(path.try_exists(), Ok(false))
}

fn told(reasons: &[(&str, Vec<PathBuf>)]) -> Option<String> {
    let mut text = String::new();
    for (reason, files) in reasons.iter().filter(|(_, files)| !files.is_empty()) {
        if !text.is_empty() {
            text += "\n\n";
        }
        text += tr(reason);
        for file in files.iter().take(NAMED) {
            text += &format!("\n• {}", file.display());
        }
        if let Some(more) = files.len().checked_sub(NAMED).filter(|more| *more > 0) {
            text += "\n";
            text += &tr("and {n} more").replace("{n}", &more.to_string());
        }
    }
    (!text.is_empty()).then_some(text)
}

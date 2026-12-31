//! File ▸ Import ▸ After Effects Project…: an `.aep`, read directly, or a
//! project After Effects exported with `bridges/ae/bae-export.jsx` (which
//! brings over more). File ▸ Import ▸ File… and dropped files route both here
//! too, as AE imports a project dropped on it. The `ae.import` command does
//! the import in one undo step. The worker reads and plans it once, including
//! the report; no second pass through the project or its footage is needed.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use bae_interop_ae::{EntryKind, ImportAe, ImportReport};
use bae_ui::PanelContext;
use bae_ui::files::{OpenRequest, SharedFilePicker};
use bae_ui::tr;
use serde_json::json;

use super::Dialog;

/// Asks for the project and imports it.
pub(crate) fn import(cx: &mut PanelContext<'_>) {
    let request = OpenRequest {
        title: tr("Import AE Project").to_owned(),
        filters: vec![
            (
                tr("After Effects Project").to_owned(),
                (bae_interop_ae::AE_EXTENSIONS.into_iter())
                    .chain([bae_interop_ae::EXTENSION])
                    .map(str::to_owned)
                    .collect(),
            ),
            (
                tr("BAE Interchange File").to_owned(),
                vec![bae_interop_ae::EXTENSION.to_owned()],
            ),
        ],
        multiple: false,
        folders: false,
    };
    if let Some(file) = SharedFilePicker::open(cx.resources, &request)
        .into_iter()
        .next()
    {
        import_path(cx, &file);
    }
}

/// Imports the AE project at `file` (see [`bae_interop_ae::is_project_file`]).
pub(crate) fn import_path(cx: &mut PanelContext<'_>, file: &Path) {
    // Hosts without the motion module only accept ordinary command requests.
    if cx.resources.get::<ImportAe>().is_none() {
        cx.invoke_with(
            "ae.import",
            json!({"file": file, "project_dir": project_dir(cx)}),
        );
        return;
    }
    let dialogs = super::shared(cx.resources);
    let mut dialogs = dialogs.lock();
    let batch = dialogs.ae_import.get_or_insert_with(|| Batch {
        stage_id: cx.stage.instance_id(),
        ..Default::default()
    });
    batch.files.push_back(file.to_owned());
}

fn project(cx: &PanelContext<'_>) -> Option<PathBuf> {
    cx.resources.get::<bae_ui::files::ProjectFile>()?.get()
}

fn project_dir(cx: &PanelContext<'_>) -> Option<PathBuf> {
    let path = project(cx)?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("baez"))
    {
        path.parent().map(Path::to_owned)
    } else {
        Some(path)
    }
}

/// Plan one input at a time: the next folder name depends on what the last
/// command added. A cancelled worker has no access to the destination.
#[derive(Debug, Default)]
pub(crate) struct Batch {
    stage_id: u64,
    files: std::collections::VecDeque<PathBuf>,
    reading: Option<mpsc::Receiver<Result<bae_interop_ae::PreparedImport, String>>>,
    submitted: Option<(u64, mpsc::Receiver<ImportReport>)>,
    done: usize,
}

const CHANGED: &str = "The project was closed or replaced. Import stopped.";
const READING: &str = "Reading AE project {current} of {total}…";

pub(super) fn poll(ctx: &egui::Context, cx: &mut PanelContext<'_>) -> bool {
    let dialogs = super::shared(cx.resources);
    let Some(mut batch) = dialogs.lock().ae_import.take() else {
        return false;
    };
    let Some(import) = cx.resources.get::<ImportAe>() else {
        return false;
    };
    let title = tr("Import AE Project");
    let changed = batch.stage_id != cx.stage.instance_id();
    if changed || bae_ui::ProjectReadOnly::of(cx.resources) {
        import.discard();
        let reason = if changed {
            CHANGED
        } else {
            bae_ui::read_only::READ_ONLY
        };
        super::alert(cx, title, tr(reason).to_owned());
        return false;
    }
    let frame = ctx.cumulative_frame_nr();
    if let Some((sent, report)) = &batch.submitted {
        // egui can do multiple passes before the host dispatches this frame.
        if *sent == frame {
            dialogs.lock().ae_import = Some(batch);
            ctx.request_repaint();
            return true;
        }
        import.discard();
        let Ok(report) = report.try_recv() else {
            return false;
        };
        if !cx.stage.has_prim(&report.folder) {
            return false;
        }
        dialogs
            .lock()
            .waiting
            .push_back(Dialog::AeImportReport(Box::new(report)));
        batch.submitted = None;
        batch.done += 1;
        batch.files.pop_front();
    }
    let Some(file) = batch.files.front() else {
        return false;
    };
    if batch.reading.is_none() {
        let dir = project_dir(cx).map(|p| p.to_string_lossy().into_owned());
        let work = import.prepare(cx.stage, file.to_string_lossy().into_owned(), dir);
        // The desktop checks readability when describing a file error.
        // Keep that work off the UI thread too.
        let describe = cx.resources.get::<super::AeImportError>().map(|f| f.0);
        let path = file.clone();
        let (send, receive) = mpsc::channel();
        let start = std::thread::Builder::new()
            .name("bae-ae-import".into())
            .spawn(move || {
                let _ = send.send(work().map_err(|e| match describe {
                    Some(explain) => explain(&path, &e.to_string()),
                    None => e.to_string(),
                }));
                bae_gpu::warm_up::request_redraw();
            });
        if let Err(error) = start {
            super::alert(cx, title, error.to_string());
            return false;
        }
        batch.reading = Some(receive);
    }
    let result = batch.reading.as_ref().unwrap().try_recv();
    match result {
        Err(mpsc::TryRecvError::Empty) => {
            let text = tr(READING)
                .replace("{current}", &(batch.done + 1).to_string())
                .replace("{total}", &(batch.done + batch.files.len()).to_string());
            if bae_ui::dialog::busy(ctx, egui::Id::new("ae-import-progress"), title, &text, true) {
                return false;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        Ok(Ok(prepared)) => {
            let dir = project_dir(cx).map(|p| p.to_string_lossy().into_owned());
            let (params, report) = import.queue_into(prepared, dir);
            cx.invoke_with("ae.import", params);
            batch.reading = None;
            batch.submitted = Some((frame, report));
            ctx.request_repaint();
        }
        error => {
            let message = match error {
                Ok(Err(message)) => message,
                _ => tr("Could not read the AE project.").to_owned(),
            };
            super::alert(cx, title, message);
            batch.reading = None;
            batch.files.pop_front();
            batch.done += 1;
            ctx.request_repaint();
        }
    }
    dialogs.lock().ae_import = Some(batch);
    true
}

/// The effects here an AE project's `match_name` may be, when nobody can tell which: AE has room
/// for only the beginning of a long name.
fn alike(match_name: &str) -> Vec<String> {
    let Some(effects) = bae_effects::registries::global() else {
        return Vec::new();
    };
    let all = effects.defs.snapshot();
    let names = all.iter().map(|e| e.item().match_name.as_str());
    let found = bae_model::effect::cut_names(match_name, names);
    found.into_iter().map(str::to_owned).collect()
}

/// What the report says of an effect that may be any of `alike`, else that it is not here.
fn not_here(detail: &str, alike: &[String]) -> String {
    match alike {
        [] => tr(detail).to_owned(),
        several => tr(SEVERAL).replace("{names}", &several.join(", ")),
    }
}

/// How many missing effects AE names before "…" ("等").
const NAMED_EFFECTS: usize = 5;

/// AE's warnings when a project opens with footage or effects missing
/// (`$$$/AE/Egg/Dialog/Progress/ProjectLoad/…`, `$$$/AE/BEE/LStr/0273–0290`).
fn open_warnings(report: &ImportReport) -> Option<String> {
    let files: Vec<&str> = report
        .of(EntryKind::Footage)
        .map(|e| e.what.as_str())
        .collect();
    let shown: Vec<String> = report
        .of(EntryKind::Effect)
        .map(|e| match &alike(&e.what)[..] {
            [] => e.what.clone(),
            several => several.join(" / "),
        })
        .collect();
    let mut effects: Vec<&str> = Vec::new();
    for name in &shown {
        if !effects.contains(&name.as_str()) {
            effects.push(name);
        }
    }
    if files.is_empty() && effects.is_empty() {
        return None;
    }
    let mut lines = vec![tr(super::missing_footage::WARNINGS).to_owned()];
    if !files.is_empty() {
        lines.push(super::missing_footage::text(&files));
    }
    if !effects.is_empty() {
        let key = match (effects.len(), effects.len() > NAMED_EFFECTS) {
            (1, _) => {
                "This project contains {n} reference to a missing effect. Please install the following effect to restore this reference. ({names})"
            }
            (_, false) => {
                "This project contains {n} references to missing effects. Please install the following effects to restore these references. ({names})"
            }
            (_, true) => {
                "This project contains {n} references to missing effects. Please install the following effects to restore these references. ({names}, …)"
            }
        };
        let names: Vec<&str> = effects.iter().take(NAMED_EFFECTS).copied().collect();
        lines.push(
            tr(key)
                .replace("{n}", &effects.len().to_string())
                .replace("{names}", &names.join(", ")),
        );
    }
    Some(lines.join("\n\n"))
}

impl super::SharedDialogs {
    /// After File ▸ Open Project read an After Effects project: AE's
    /// warnings about missing footage and effects, then the report of what
    /// did not map, when there is any (missing fonts come from the font check
    /// every opened project gets).
    pub fn ae_project_opened(&self, report: ImportReport) {
        let mut d = self.lock();
        if d.open.is_none()
            && let Some(message) = open_warnings(&report)
        {
            d.open = Some(Dialog::Alert {
                title: tr("Open Project").to_owned(),
                message,
            });
        }
        let more = [EntryKind::Property, EntryKind::Export, EntryKind::Setting]
            .into_iter()
            .any(|k| report.of(k).next().is_some());
        if more {
            d.ae_report = Some(Box::new(report));
        }
    }
}

/// Section titles, in the report's order.
fn section(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Footage => "Footage not found",
        EntryKind::Effect => "Effects BAE does not have (kept as placeholders)",
        EntryKind::Property => "Properties and values",
        EntryKind::Export => "Not brought over from After Effects",
        EntryKind::Setting => "Project settings not applied",
    }
}

/// The plain-text report (also what Copy puts on the clipboard).
pub fn text(report: &ImportReport) -> String {
    let c = &report.counts;
    // Opened (File ▸ Open Project): the items are at the root, no folder.
    let summary = if report.folder.is_root() {
        "{comps} comps, {layers} layers, {keys} keyframes, {expressions} expressions and {effects} effects opened."
    } else {
        "{comps} comps, {layers} layers, {keys} keyframes, {expressions} expressions and {effects} effects imported into “{folder}”."
    };
    let mut out = tr(summary)
        .replace("{comps}", &c.comps.to_string())
        .replace("{layers}", &c.layers.to_string())
        .replace("{keys}", &c.keyframes.to_string())
        .replace("{expressions}", &c.expressions.to_string())
        .replace("{effects}", &c.effects.to_string())
        .replace("{folder}", report.folder.name());
    if report.is_clean() {
        out.push_str("\n\n");
        out.push_str(tr("Everything in the After Effects project came over."));
        return out;
    }
    for kind in [
        EntryKind::Footage,
        EntryKind::Effect,
        EntryKind::Property,
        EntryKind::Export,
        EntryKind::Setting,
    ] {
        let mut entries = report.of(kind).peekable();
        if entries.peek().is_none() {
            continue;
        }
        out.push_str("\n\n");
        out.push_str(tr(section(kind)));
        for e in entries {
            out.push_str("\n• ");
            if !e.location.is_empty() {
                out.push_str(&e.location);
                out.push_str(" — ");
            }
            out.push_str(&e.what);
            out.push_str(": ");
            match kind {
                EntryKind::Effect => out.push_str(&not_here(&e.detail, &alike(&e.what))),
                _ => out.push_str(tr(&e.detail)),
            }
        }
    }
    out
}

/// Draws the report; returns whether it stays open.
pub(super) fn ui(ctx: &egui::Context, report: &ImportReport) -> bool {
    use bae_ui::dialog::{self, Outcome};
    let id = egui::Id::new("bae-ui-motion.ae-import-report");
    let body = text(report);
    let title = if report.folder.is_root() {
        "Open Project"
    } else {
        "Import AE Project"
    };
    let shown = dialog::window(ctx, id, tr(title), |ui| {
        ui.set_max_width(560.0);
        egui::ScrollArea::vertical()
            .max_height((ctx.content_rect().height() - 140.0).clamp(80.0, 480.0))
            .show(ui, |ui| ui.label(&body));
        ui.add_space(8.0);
        let mut ok = false;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 24.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let b = egui::Button::new(tr("OK")).min_size(egui::vec2(72.0, 22.0));
                ok = ui.add(b).clicked();
                if !report.is_clean() {
                    let copy = egui::Button::new(tr("Copy")).min_size(egui::vec2(72.0, 22.0));
                    if ui.add(copy).clicked() {
                        ui.ctx().copy_text(body.clone());
                    }
                }
            },
        );
        // Enter and Esc both close it.
        ok || dialog::keys(ui.ctx(), true) != Outcome::None
    });
    match shown {
        Some(done) => !done,
        None => !dialog::closed_by_title_bar(ctx, id),
    }
}

const SEVERAL: &str = "After Effects keeps only the beginning of the name, and these effects all begin so: {names}. Kept as a placeholder with its settings";

/// Chinese strings (AE's Simplified Chinese terms).
pub(crate) const ZH: &[(&str, &str)] = &[
    ("Import AE Project", "导入 AE 工程"),
    (CHANGED, "工程已关闭或切换，导入已停止。"),
    (READING, "正在读取 AE 工程（{current}/{total}）…"),
    ("Could not read the AE project.", "无法读取 AE 工程。"),
    (
        "Import expired. Choose the project again.",
        "导入已失效，请重新选择工程。",
    ),
    ("Open Project", "打开项目"),
    (
        "{comps} comps, {layers} layers, {keys} keyframes, {expressions} expressions and {effects} effects opened.",
        "已打开 {comps} 个合成、{layers} 个图层、{keys} 个关键帧、{expressions} 个表达式和 {effects} 个效果。",
    ),
    (
        "This project contains {n} reference to a missing effect. Please install the following effect to restore this reference. ({names})",
        "此项目包含 {n} 个丢失效果的参考。请安装以下效果以恢复此参考。({names})",
    ),
    (
        "This project contains {n} references to missing effects. Please install the following effects to restore these references. ({names})",
        "此项目包含 {n} 个丢失效果的参考。请安装以下效果以恢复这些参考。({names})",
    ),
    (
        "This project contains {n} references to missing effects. Please install the following effects to restore these references. ({names}, …)",
        "此项目包含 {n} 个丢失效果的参考。请安装以下效果以恢复这些参考。（{names} 等）",
    ),
    ("BAE Interchange File", "BAE 交换文件"),
    ("After Effects Project", "After Effects 项目"),
    (
        "BAE cannot read this from .aep files yet; it may look different from After Effects",
        "BAE 暂时读不了 .aep 里的这一项，画面可能和 AE 不一样",
    ),
    ("a blend mode BAE does not know", "BAE 不认识的混合模式"),
    (
        "gradient midpoints other than 50% are not kept: BAE blends the stops evenly",
        "不是 50% 的渐变中点没有保留：BAE 在色标之间均匀过渡",
    ),
    (
        "keyframes stored in a way BAE cannot read yet",
        "关键帧的存储方式 BAE 暂时读不了",
    ),
    ("footage whose source could not be read", "读不出来源的素材"),
    ("Footage not found", "找不到的素材"),
    (
        "Effects BAE does not have (kept as placeholders)",
        "BAE 没有的效果（保留为占位）",
    ),
    ("Properties and values", "属性和值"),
    (
        "Not brought over from After Effects",
        "没有从 After Effects 带过来的内容",
    ),
    ("Project settings not applied", "没有应用的工程设置"),
    (
        "{comps} comps, {layers} layers, {keys} keyframes, {expressions} expressions and {effects} effects imported into “{folder}”.",
        "已导入 {comps} 个合成、{layers} 个图层、{keys} 个关键帧、{expressions} 个表达式和 {effects} 个效果，放在“{folder}”里。",
    ),
    (
        "Everything in the After Effects project came over.",
        "After Effects 工程的内容已全部导入。",
    ),
    (
        "not available in BAE: kept as a placeholder with its settings",
        "BAE 里没有这个效果：保留为占位，设置都在",
    ),
    (
        "the .aep has only the beginning of these parameters' numbers: they are at their defaults",
        ".aep 里这几个参数的编号只剩开头，分不清是哪一个：现在是默认值",
    ),
    (
        SEVERAL,
        "After Effects 只留下名字的开头，这几个效果都对得上，分不清是哪一个：{names}；保留为占位，设置都在",
    ),
    (
        "animated in AE; kept, but BAE does not use it yet",
        "在 AE 里有动画；已保留，但 BAE 暂时不使用",
    ),
    (
        "keyframes dropped: BAE cannot animate this setting (the first value is used)",
        "关键帧没有导入：BAE 不能给这个设置做动画（用第一个值）",
    ),
    (
        "BAE does not come with this LUT: load its file in the effect to see it (kept for AE)",
        "BAE 不带这个 LUT：在效果里加载它的文件才看得到（已为 AE 保留）",
    ),
    (
        "value BAE does not support; kept as AE data",
        "BAE 不支持这个值；作为 AE 数据保留",
    ),
    (
        "color profile BAE does not have: the project's working space is used",
        "BAE 没有这个颜色配置文件：改用项目工作空间",
    ),
    (
        "text animator property BAE does not apply yet: kept as AE data",
        "BAE 暂时不应用的文字动画器属性：作为 AE 数据保留",
    ),
    (
        "file not found: imported as missing footage (File ▸ Replace Footage relinks it)",
        "找不到文件：作为缺失素材导入（文件 ▸ 替换素材 可以重新链接）",
    ),
    (
        "gradient colors could not be read in AE (BAE uses its default)",
        "AE 里读不到渐变颜色（BAE 用默认值）",
    ),
    (
        "AE does not let scripts read this value (curves, levels…)",
        "AE 不允许脚本读取这个值（曲线、色阶等）",
    ),
    (
        "BAE does not hear this expression yet: the sound is as loud as without it",
        "音量上的表达式 BAE 暂时听不到：声音和没有这个表达式时一样大",
    ),
    ("property path too long to export", "属性路径太长，没有导出"),
    (
        "the expression had an error in AE",
        "这个表达式在 AE 里有错误",
    ),
    (
        "the footage was missing in AE",
        "这个素材在 AE 里就是缺失的",
    ),
    ("collecting the file failed in AE", "在 AE 里收集文件失败"),
    ("AE could not read this property", "AE 读不出这个属性"),
    (
        "AE reported an invalid number (written as 0)",
        "AE 给出了无效数值（写成了 0）",
    ),
    ("an AE setting BAE does not know", "BAE 不认识的 AE 设置"),
    ("a value type AE does not document", "AE 没有说明的值类型"),
];

/// Where nobody can tell which effect AE's short name was, the report says which it may be.
#[test]
fn effects_that_begin_alike_are_named() {
    let names = ["a.b/one".to_owned(), "a.b/other".to_owned()];
    assert!(not_here("not here", &names).contains("a.b/one, a.b/other"));
    assert_eq!(not_here("not here", &[]), "not here");
}

#[test]
fn open_project_resolves_an_installed_effect_before_the_scan_finishes() {
    use crate::effects::EffectRegistries;
    use bae_app::{Owner, PendingRegistrations, Resources};
    use bae_render::effect::registry_id;

    let mut resources = Resources::default();
    let effects = EffectRegistries {
        defs: Default::default(),
        infos: Default::default(),
    };
    let (pending, scanner) = PendingRegistrations::start();
    resources.insert(pending);
    resources.insert(effects.clone());
    let lookup = crate::ae_effect_lookup(&resources);
    let name = "Example Plug-in";
    let read: Box<dyn FnOnce() + Send> = Box::new(move || {
        assert!(lookup("Missing").is_none());
        assert_eq!(lookup(name).unwrap().match_name, name);
    });
    let register = move || {
        let def =
            serde_json::from_value(json!({"match_name": name, "name": name, "params":[]})).unwrap();
        effects
            .defs
            .register(Owner::plugin("test"), registry_id(name).into_owned(), def)
            .unwrap();
    };
    // The reader runs while the normal scan is still on its first file.
    scanner.run([
        (vec!["Unrelated".into()], read),
        (vec![name.into()], Box::new(register)),
    ]);
}

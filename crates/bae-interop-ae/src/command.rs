//! `ae.import`: the import as a bae-model command, so File ▸ Import, scripts
//! and agents (MCP) run it as one undo step.

use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};

use bae_model::effect::EffectDef;
use bae_model::{Command, CommandError, CommandRegistry, Op, Transaction};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::import::{Destination, ImportOptions, ImportPlan, Inputs, plan_for, plan_import};
use crate::report::ImportReport;

/// Effect definitions by matchName, shared with the app's effect registry.
pub type Effects = Arc<dyn Fn(&str) -> Option<EffectDef> + Send + Sync>;

/// Registers the AE interchange commands; `effects` finds BAE's effect
/// definitions (unknown effects import as placeholders).
pub fn register_commands(r: &mut CommandRegistry, effects: Effects) -> Result<(), CommandError> {
    r.register(ImportAe::new(effects))
}

/// `ae.import`.
#[derive(Clone)]
pub struct ImportAe {
    effects: Effects,
    queued: Arc<Mutex<Option<Queued>>>,
}

#[derive(Debug)]
pub struct PreparedImport {
    stage_id: u64,
    target: Destination,
    doc: crate::Interchange,
    inputs: Inputs,
    file: String,
    project_dir: Option<String>,
    plan: ImportPlan,
}

struct Queued {
    ticket: u64,
    import: PreparedImport,
    report: mpsc::Sender<ImportReport>,
}

impl ImportAe {
    pub fn new(effects: Effects) -> Self {
        ImportAe {
            effects,
            queued: Default::default(),
        }
    }

    /// Capture the destination on the caller, then read and plan on a worker.
    pub fn prepare(
        &self,
        stage: &bae_model::Stage,
        file: String,
        project_dir: Option<String>,
    ) -> impl FnOnce() -> Result<PreparedImport, crate::Error> + Send + 'static + use<> {
        let stage_id = stage.instance_id();
        let target = Destination::of(stage);
        let effects = self.effects.clone();
        move || {
            let path = Path::new(&file);
            let doc = crate::read_project(path)?;
            let options = ImportOptions {
                project_dir,
                ..Default::default()
            };
            let mut inputs = Inputs::default();
            let plan = plan_for(&doc, path, &target, &*effects, &options, &mut inputs)?;
            Ok(PreparedImport {
                stage_id,
                target,
                doc,
                inputs,
                file,
                project_dir: options.project_dir,
                plan,
            })
        }
    }

    /// Hand off one plan for this app's next command, without serializing its tree.
    pub fn queue(
        &self,
        import: PreparedImport,
    ) -> (serde_json::Value, mpsc::Receiver<ImportReport>) {
        let dir = import.project_dir.clone();
        self.queue_into(import, dir)
    }

    /// The destination can have been saved elsewhere while the worker ran.
    pub fn queue_into(
        &self,
        import: PreparedImport,
        project_dir: Option<String>,
    ) -> (serde_json::Value, mpsc::Receiver<ImportReport>) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let ticket = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let params = serde_json::json!({
            "file": import.file,
            "project_dir": project_dir,
            "prepared_ticket": ticket
        });
        let (report, rx) = mpsc::channel();
        *self.queued.lock().unwrap() = Some(Queued {
            ticket,
            import,
            report,
        });
        (params, rx)
    }

    /// Release the hand-off even if command dispatch was denied or cancelled.
    pub fn discard(&self) {
        self.queued.lock().unwrap().take();
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ImportAeParams {
    /// An After Effects project (`.aep`, read directly: comps, layers and
    /// their transforms so far) or the interchange file
    /// `bridges/ae/bae-export.jsx` wrote in After Effects
    /// (`<project>.bae-interchange.json`, everything it exports).
    pub file: String,
    #[serde(flatten)]
    pub options: ImportOptions,
    /// App-local hand-off only. Scripts continue to provide just the file and options.
    #[schemars(skip)]
    #[serde(default)]
    pub prepared_ticket: Option<u64>,
}

impl Command for ImportAe {
    type Params = ImportAeParams;
    type Output = ImportReport;
    const ID: &'static str = "ae.import";
    const FILESYSTEM: bool = true;
    const TITLE: &'static str = "Import AE Project";
    const DESCRIPTION: &'static str = "Import an After Effects project exported with the BAE export script (bridges/ae/bae-export.jsx): comps, layers, keyframes with their eases, expressions, masks, shapes, text and animators, effects, markers and footage (relinked from the file's manifest), all in a new project folder named after the AE project. Into a project with nothing in it yet the AE project's settings come too (color depth, working space and gamma, expression engine, time display); one that has something keeps its own, and those that differ are listed. Returns what was imported and everything that did not map (effects BAE does not have stay as placeholders).";

    fn run(&self, tx: &mut Transaction<'_>, p: Self::Params) -> Result<ImportReport, CommandError> {
        let (plan, report) = if let Some(ticket) = p.prepared_ticket {
            let queued = self.queued.lock().unwrap().take_if(|q| {
                q.ticket == ticket
                    && q.import.stage_id == tx.stage().instance_id()
                    && q.import.file == p.file
            });
            let Some(Queued {
                mut import, report, ..
            }) = queued
            else {
                return Err(CommandError::Failed("Import expired.".into()));
            };
            let target = Destination::of(tx.stage());
            let moved = import.project_dir != p.options.project_dir;
            if moved {
                let base = p.options.project_dir.as_deref().map(Path::new);
                for file in import.inputs.files.iter_mut().flatten().flatten() {
                    file.rebase(base);
                }
            }
            // No intervening edit is possible between this comparison and
            // RestorePrim: both are inside the same model transaction.
            let plan = if !moved && target == import.target {
                import.plan
            } else {
                drop(import.plan);
                plan_for(
                    &import.doc,
                    Path::new(&p.file),
                    &target,
                    &*self.effects,
                    &p.options,
                    &mut import.inputs,
                )?
            };
            (plan, Some((report, import.doc)))
        } else {
            let path = Path::new(&p.file);
            let doc = crate::read_project(path)?;
            (
                plan_import(&doc, path, tx.stage(), &*self.effects, &p.options)?,
                None,
            )
        };
        tx.apply(Op::RestorePrim {
            path: plan.folder.clone(),
            tree: plan.tree,
            index: None,
        })?;
        crate::import::set_project(tx, plan.settings, plan.definitions)?;
        if let Some((report, _doc)) = report {
            let _ = report.send(plan.report.clone());
        }
        Ok(plan.report)
    }
}

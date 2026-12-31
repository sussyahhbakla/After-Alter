//! The document side of web panel requests. Only model commands enter the
//! transaction; never dispatch a shell invocation supplied by a panel.

use super::Document;
use bae_model::{DynCommand, Stage};
use bae_script::panel::{Batch, Host};
use serde_json::Value;
use std::sync::Arc;

impl Host for Document {
    fn command(&self, id: &str) -> Option<Arc<dyn DynCommand>> {
        Document::command(self, id)
    }

    fn stage(&self) -> &Stage {
        Document::stage(self)
    }

    fn prim(&self, params: Value) -> Result<Value, String> {
        let p: bae_agent::describe::PrimGetParams =
            serde_json::from_value(params).map_err(|e| e.to_string())?;
        if p.checkpoint.is_some() {
            return Err("only the open project is available".into());
        }
        bae_agent::describe::prim_json(self.stage(), &p).map_err(|e| e.to_string())
    }

    fn apply(&mut self, label: &str, batch: Batch) -> Result<Value, String> {
        if self.viewing.is_some() || self.read_only() {
            return Err("read-only project".into());
        }
        if let Some(log) = &self.history {
            log.label_next(super::shown_label(label));
        }
        let (output, event) = self
            .project
            .stage
            .transact_guarded(&self.author, label, &|_| true, |tx| batch.run(tx))
            .map_err(|e| e.to_string())?;
        self.edit_notes = event.notes;
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_script::ProjectAccess;
    use serde_json::json;

    #[test]
    fn a_panel_sees_the_current_stage_and_undo_step() {
        let app = crate::app_builder().build();
        let mut doc = Document::new(None);
        doc.add_module_commands(&app);
        for (id, _) in doc.command_titles() {
            if doc.command(&id).unwrap().info().owner.is_none() {
                assert!(bae_script::panel::classify(&id).is_some(), "{id}");
            }
        }
        let call = |doc: &mut Document, request| {
            bae_script::panel::dispatch(
                doc,
                ProjectAccess::Write,
                false,
                "Stagger",
                request,
                || Value::Null,
            )
            .unwrap()
        };
        let step = json!({"id":"comp.create","params":{}});
        call(&mut doc, json!({"op":"run","steps":[step,step]}));
        let list = call(&mut doc, json!({"op":"query","name":"comp.list"}));
        assert_eq!(list.as_array().unwrap().len(), 2);
        let prim = call(
            &mut doc,
            json!({"op":"query","name":"prim.get","params":{"path":list[0]}}),
        );
        assert!(prim["attributes"].is_object());
        assert_eq!(doc.stage().undo_label(&doc.author), Some("Stagger"));
        doc.project.stage.undo(&doc.author).unwrap();
        assert!(bae_motion::query::comps(doc.stage()).is_empty());
    }
}

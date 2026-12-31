//! One layer put back as it was in a version has its old name again, and what names it goes
//! along, as with any rename; the project as a whole goes back by itself.

use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage};
use bae_sync::{ProjectVersion, RevertScope};
use serde_json::{Value as Json, json};

struct Work {
    stage: Stage,
    reg: CommandRegistry,
    me: AuthorId,
}

impl Work {
    fn run(&mut self, id: &str, params: Json) -> Json {
        let done = self.reg.execute(&mut self.stage, &self.me, id, params);
        done.unwrap_or_else(|e| panic!("{id}: {e}")).output
    }

    fn null(&mut self, comp: &Json, name: &str) -> PrimPath {
        let made = json!({"comp": comp, "kind": "null", "name": name});
        let made = self.run("layer.create", made);
        PrimPath::new(made["path"].as_str().unwrap()).unwrap()
    }

    fn call(&mut self, layer: &PrimPath, name: &str) {
        let value = json!({"type": "string", "value": name});
        let set = json!({"path": layer, "attr": "name", "value": value});
        self.run("attr.set", set);
    }

    fn name(&self, layer: &PrimPath) -> String {
        bae_motion::query::display_name_of(&self.stage, layer)
    }

    fn expression(&self, layer: &PrimPath) -> String {
        let layer = self.stage.prim(layer).unwrap();
        let expression = layer.attr("transform:rotation").unwrap().expression.clone();
        expression.unwrap().source
    }
}

#[test]
fn a_layer_put_back_takes_the_expressions_of_the_others_along() {
    let mut reg = CommandRegistry::with_builtins();
    bae_motion::register_commands(&mut reg);
    bae_sync::register_commands(&mut reg);
    let mut w = Work {
        stage: Stage::new(),
        reg,
        me: AuthorId::new("user:me").unwrap(),
    };
    let comp = w.run("comp.create", json!({"width": 64, "height": 36}))["path"].clone();
    let (lead, other) = (w.null(&comp, "Lead"), w.null(&comp, "Other"));
    let follow = |name: &str| format!("thisComp.layer(\"{name}\").transform.rotation");
    let source = json!({"path": other, "attr": "transform:rotation", "source": follow("Lead")});
    w.run("attr.set_expression", source);
    let then = ProjectVersion::current(&w.stage);
    w.call(&lead, "Second");
    assert_eq!(w.expression(&other), follow("Second"));

    // From the Version History panel.
    let back = RevertScope::Prim(lead.clone());
    bae_sync::history::revert(&mut w.stage, &w.me, "back", &then, &back).unwrap();
    assert_eq!(w.name(&lead), "Lead");
    assert_eq!(w.expression(&other), follow("Lead"));
    // One step.
    w.stage.undo(&w.me).unwrap();
    assert_eq!(w.name(&lead), "Second");
    assert_eq!(w.expression(&other), follow("Second"));

    // By an agent.
    let params = json!({"version": then.to_json(), "prim": lead});
    let done = w.run(bae_sync::REVERT_COMMAND, params);
    assert_eq!(done["edits"], 1, "what it put back");
    assert_eq!(w.name(&lead), "Lead");
    assert_eq!(w.expression(&other), follow("Lead"));
    w.stage.undo(&w.me).unwrap();

    // The layer with the expression alone: it is as it was, also what it says.
    let back = RevertScope::Prim(other.clone());
    bae_sync::history::revert(&mut w.stage, &w.me, "back", &then, &back).unwrap();
    assert_eq!(w.name(&lead), "Second");
    assert_eq!(w.expression(&other), follow("Lead"));
    w.stage.undo(&w.me).unwrap();
    // All of it.
    let all = RevertScope::Project;
    bae_sync::history::revert(&mut w.stage, &w.me, "back", &then, &all).unwrap();
    assert_eq!(w.name(&lead), "Lead");
    assert_eq!(w.expression(&other), follow("Lead"));
}

//! Giving something that is there another name: the layers that go by an item's
//! name follow it, and the expressions that name either get the new one, all in
//! the command that renames (AE 26.2.1).
//!
//! `attr.set` on `name` and `prim.rename` do it by themselves; commands of this
//! crate rename with [`rename`], never with a plain set.

use bae_model::commands::{RenameFollower, SetAttr, SetAttrParams, set_rename_follower};
use bae_model::{Command as _, CommandError, PrimPath, PrimType, Stage, Transaction, Value};

use crate::query;
use crate::util::set;

/// Calls what is at `path` `name`.
pub(crate) fn rename(
    tx: &mut Transaction<'_>,
    path: &PrimPath,
    name: &str,
) -> Result<(), CommandError> {
    let params = SetAttrParams {
        path: path.clone(),
        attr: "name".into(),
        value: Value::String(name.to_owned()),
    };
    SetAttr.run(tx, params)
}

/// Installs what follows a rename (process-wide).
pub(crate) fn follow_renames() {
    set_rename_follower(std::sync::Arc::new(Follow));
}

struct Follow;

impl RenameFollower for Follow {
    fn renamed(
        &self,
        tx: &mut Transaction<'_>,
        path: &PrimPath,
        old: &str,
        new: &str,
    ) -> Result<(), CommandError> {
        let is_item = tx
            .stage()
            .prim(path)
            .is_some_and(|v| v.is_a(&PrimType::COMP) || v.is_a(&PrimType::ASSET));
        if is_item {
            // A layer nobody named shows its source's name, whatever that is.
            let layers = crate::layer::layers_showing(tx.stage(), std::slice::from_ref(path));
            tx.allow_locked(|tx| -> Result<(), CommandError> {
                for layer in &layers {
                    if query::display_name_of(tx.stage(), layer) == old
                        && !crate::replace_source::has_own_name(tx.stage(), layer)
                    {
                        set(tx, layer, "name", Value::String(new.to_owned()))?;
                    }
                }
                Ok(())
            })?;
        }
        bae_anim::follow_rename(tx, path, old, new);
        Ok(())
    }

    fn fails(&self, stage: &Stage, path: &PrimPath, attr: &str) -> bool {
        bae_anim::expression_fails(stage, path, attr)
    }

    fn along(
        &self,
        stage: &Stage,
        path: &PrimPath,
        attr: &str,
        value: &Value,
    ) -> Vec<(String, Value)> {
        crate::keys::set_along(stage, path, attr, bae_model::Time::ZERO, value)
    }
}

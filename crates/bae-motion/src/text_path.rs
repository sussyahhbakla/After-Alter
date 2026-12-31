//! Text on a path (AE: Text > Path Options > Path): `text.set_path` makes one
//! of a text layer's masks the path its characters follow, or takes the text
//! off its path. The other Path Options are plain attributes (`attr.set_at`).

use bae_model::{Change, Command, CommandError, PrimPath, PrimType, Stage, Transaction, Value};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::query;
use crate::util::{ensure_unlocked, fail, set};

/// The mask the text follows.
pub const PATH: &str = "text:path";
/// Whether that mask masks by its own mode. Projects from before 0.2.9 do not have it: there
/// the mask never masked, whatever its mode said.
pub const MASK_MODE: &str = "text:path_mask_mode";
/// The other Path Options, of text on a path.
pub const OPTIONS: [&str; 5] = [
    "text:reverse_path",
    "text:perpendicular_to_path",
    "text:force_alignment",
    "text:first_margin",
    "text:last_margin",
];

pub struct SetTextPath;

#[derive(Deserialize, JsonSchema)]
pub struct SetTextPathParams {
    /// The text layer.
    pub layer: PrimPath,
    /// One of the layer's masks; null = None (the text leaves the path).
    #[serde(default)]
    pub mask: Option<PrimPath>,
}

impl Command for SetTextPath {
    type Params = SetTextPathParams;
    type Output = ();
    const ID: &'static str = "text.set_path";
    const TITLE: &'static str = "Change Path";
    const DESCRIPTION: &'static str = "Lay a text layer's characters along one of its masks (AE: Text > Path Options > Path), or set Path to None, which also takes the other Path Options back to their defaults.";

    fn run(&self, tx: &mut Transaction<'_>, p: Self::Params) -> Result<(), CommandError> {
        let stage = tx.stage();
        if query::layer_kind(stage, &p.layer).as_deref() != Some("text") {
            return Err(fail(format!("{} is not a text layer", p.layer)));
        }
        ensure_unlocked(stage, [&p.layer])?;
        // Off its path, its mask deleted too, text has no other Path Options:
        // the next path starts with new ones (AE 26.2.1).
        let on = stage.prim(&p.layer).and_then(|l| l.value(PATH).cloned());
        let deleted = matches!(&on, Some(Value::PrimRef(m)) if !stage.has_prim(m));
        // The mask it leaves stays None, and says so from now on.
        if let Some(Value::PrimRef(left)) = &on
            && !deleted
            && p.mask.as_ref() != Some(left)
            && mask_mode(stage, left) == "none"
        {
            set(tx, left, "mode", none())?;
        }
        if deleted || p.mask.is_none() {
            for option in OPTIONS {
                tx.clear_attr(&p.layer, option)?;
            }
        }
        match p.mask {
            Some(mask) => {
                let own = mask
                    .parent()
                    .is_some_and(|m| p.layer.child("masks").ok() == Some(m))
                    && tx
                        .stage()
                        .prim(&mask)
                        .is_some_and(|v| v.is_a(&PrimType::MASK));
                if !own {
                    return Err(fail(format!("{mask} is not a mask of {}", p.layer)));
                }
                set(tx, &p.layer, PATH, Value::PrimRef(mask))
            }
            None => Ok(tx.clear_attr(&p.layer, PATH)?),
        }
    }
}

fn none() -> Value {
    Value::Enum("none".into())
}

/// The layer `mask` belongs to and whether its text goes along it.
fn along(stage: &Stage, mask: &PrimPath) -> Option<(PrimPath, bool)> {
    let layer = query::owning_layer(stage, mask)?;
    let on = matches!(stage.prim(&layer)?.value(PATH), Some(Value::PrimRef(m)) if m == mask);
    Some((layer, on))
}

/// Whether the text of its layer goes along `mask`.
pub(crate) fn is_path(stage: &Stage, mask: &PrimPath) -> bool {
    along(stage, mask).is_some_and(|(_, on)| on)
}

fn mode_counts(stage: &Stage, layer: &PrimPath) -> bool {
    let layer = stage.prim(layer);
    layer.is_some_and(|l| l.value(MASK_MODE).and_then(Value::as_bool) == Some(true))
}

/// The mode `mask` has, as it is drawn: None for the one a text goes along while its own does
/// not count ([`MASK_MODE`]).
pub fn mask_mode(stage: &Stage, mask: &PrimPath) -> String {
    if along(stage, mask).is_some_and(|(layer, on)| on && !mode_counts(stage, &layer)) {
        return "none".into();
    }
    let view = stage.prim(mask);
    let mode = view.and_then(|v| query::static_value(&v, "mode"));
    let mode = mode.and_then(|v| v.as_str().map(str::to_owned));
    mode.unwrap_or_else(|| "add".into())
}

/// At the end of every command ([`bae_model::after_each_command`]), of its changes from `since`
/// on: a mask that a text was put on goes to None, as in AE (26.2.1), unless the same command
/// says what it is; and from then on, or once its mode is changed, that mode counts.
pub(crate) fn settle(tx: &mut Transaction<'_>, since: usize) -> Result<(), CommandError> {
    let (mut put_on, mut modes, mut made) = (Vec::new(), Vec::new(), Vec::new());
    for change in tx.changes().get(since..).unwrap_or_default() {
        match change {
            Change::AttrChanged { path, attr, .. } if attr == PATH => put_on.push(path.clone()),
            Change::AttrChanged { path, attr, .. } if attr == "mode" => modes.push(path.clone()),
            Change::PrimCreated { path } if !tx.was_there(path) => made.push(path.clone()),
            _ => {}
        }
    }
    // (What came whole, a pasted layer or an imported one, is as it was.)
    let made = |path: &PrimPath| made.iter().any(|m| m == path || m.is_ancestor_of(path));
    put_on.retain(|layer| !made(layer));
    for layer in put_on {
        let on = tx.stage().prim(&layer).and_then(|l| l.value(PATH).cloned());
        let Some(Value::PrimRef(mask)) = on.filter(|_| tx.stage().has_prim(&layer)) else {
            continue;
        };
        if tx.stage().has_prim(&mask) && !modes.contains(&mask) && !made(&mask) {
            set(tx, &mask, "mode", none())?;
        }
        if !mode_counts(tx.stage(), &layer) {
            set(tx, &layer, MASK_MODE, Value::Bool(true))?;
        }
    }
    for mask in modes {
        if let Some((layer, true)) = along(tx.stage(), &mask)
            && !made(&layer)
            && !mode_counts(tx.stage(), &layer)
        {
            set(tx, &layer, MASK_MODE, Value::Bool(true))?;
        }
    }
    Ok(())
}

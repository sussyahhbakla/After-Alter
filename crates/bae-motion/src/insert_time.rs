//! `comp.insert_time`: room for something in the middle of a comp. AE's Ripple Insert Edit (the
//! Footage panel) makes it for the layer it adds: every layer across the time is split there, and
//! what begins there or later moves on (measured in AE 26.2.1).

use bae_model::{Command, CommandError, PrimPath, Time, Transaction, Value};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::layer::LayersOutput;
use crate::query;
use crate::util::{fail, set};

pub struct InsertTime;

#[derive(Deserialize, JsonSchema)]
pub struct InsertTimeParams {
    pub comp: PrimPath,
    /// Where the room begins (comp time, flicks).
    pub time: Time,
    /// How long it is (flicks).
    pub duration: Time,
    /// The later piece of a split layer goes above the earlier one (default) or below it.
    #[serde(default = "yes")]
    pub above: bool,
}

fn yes() -> bool {
    true
}

impl Command for InsertTime {
    type Params = InsertTimeParams;
    type Output = LayersOutput;
    const ID: &'static str = "comp.insert_time";
    const TITLE: &'static str = "Insert Time";
    const DESCRIPTION: &'static str = "Make room in the middle of a comp, as AE's Ripple Insert Edit does for the layer it adds: every unlocked layer across the time is split there, and what begins there or later moves later by the duration, with its keyframes and markers. The comp's length and its markers stay. Returns the later pieces of the split layers.";

    fn run(&self, tx: &mut Transaction<'_>, p: Self::Params) -> Result<LayersOutput, CommandError> {
        query::comp_info(tx.stage(), &p.comp)
            .ok_or_else(|| fail(format!("{} is not a comp", p.comp)))?;
        if p.duration <= Time::ZERO {
            return Err(fail("the duration must be more than nothing"));
        }
        let (mut split, mut pieces, mut moved) = (Vec::new(), Vec::new(), Vec::new());
        let mut names = None;
        for l in query::comp_layers(tx.stage(), &p.comp) {
            if query::is_locked(tx.stage(), &l) {
                continue;
            }
            let t = query::layer_timing(tx.stage(), &l);
            let (from, to) = (t.in_point.min(t.out_point), t.in_point.max(t.out_point));
            if from >= p.time {
                moved.push(l);
            } else if to > p.time {
                let new = crate::layer::duplicate_layer_at(tx, &mut names, &l, !p.above)?;
                set(tx, &l, "out_point", Value::Time(p.time))?;
                set(tx, &new, "in_point", Value::Time(p.time))?;
                split.push(l);
                pieces.push(new.clone());
                moved.push(new);
            }
        }
        // Each piece has the markers that are in it.
        for (l, piece) in split.iter().zip(&pieces) {
            for (owner, later) in [(l, false), (piece, true)] {
                for (marker, t) in crate::markers::markers_of(tx.stage(), owner) {
                    let at = query::to_comp_time(tx.stage(), &marker, t);
                    if (at >= p.time) != later {
                        tx.apply(bae_model::Op::DeletePrim { path: marker })?;
                    }
                }
            }
        }
        crate::layer::link_copies(tx, &split, &pieces)?;
        for l in &moved {
            crate::layer::move_in_time(tx, l, p.duration)?;
        }
        Ok(LayersOutput { paths: pieces })
    }
}

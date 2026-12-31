//! A comp gets longer or shorter (Composition Settings, `comp.duration` in a script), as in AE
//! 26.2.1: its layers end where they did, those that show it in other comps too, and the work
//! area stays inside.

use bae_model::{CommandError, PrimPath, Stage, Time, Transaction, Value};

use crate::query::{self, CompInfo};
use crate::util::{fail, set};

/// The layers of `layers` without an out point of their own: they would end elsewhere with
/// another length.
fn open_ended(stage: &Stage, layers: Vec<PrimPath>) -> Vec<(PrimPath, Time)> {
    let open = |l: &PrimPath| {
        let layer = stage.prim(l);
        layer.is_some_and(|v| v.value("out_point").is_none())
    };
    layers
        .into_iter()
        .filter(open)
        .map(|l| {
            let end = query::layer_timing(stage, &l).out_point;
            (l, end)
        })
        .collect()
}

/// Writes down where the layers in `comp` and those that show it end, before its length changes.
pub(crate) fn keep_ends(tx: &mut Transaction<'_>, comp: &PrimPath) -> Result<(), CommandError> {
    let stage = tx.stage();
    let mut open = open_ended(stage, query::comp_layers(stage, comp));
    // (A layer whose time is remapped does not end with what it shows.)
    let mut showing = crate::layer::layers_showing(stage, std::slice::from_ref(comp));
    showing.retain(|l| !query::is_remapped(stage, l));
    open.extend(open_ended(stage, showing));
    // The length is the comp's, whatever is locked in it (AE).
    tx.allow_locked(|tx| {
        for (layer, end) in open {
            set(tx, &layer, "out_point", Value::Time(end))?;
        }
        Ok(())
    })
}

/// `comp` is as long as `duration` from now on.
pub(crate) fn set_length(
    tx: &mut Transaction<'_>,
    comp: &CompInfo,
    duration: Time,
) -> Result<(), CommandError> {
    if duration.0 <= 0 {
        return Err(fail("duration must be positive"));
    }
    keep_ends(tx, &comp.path)?;
    set(tx, &comp.path, "duration", Value::Time(duration))?;
    let now = query::comp_info(tx.stage(), &comp.path).unwrap_or_else(|| comp.clone());
    // A work area up to the end goes to the new one; at least one frame of it stays.
    let area = comp.work_area;
    let start = area.start.min(now.playhead_time(duration));
    let end = match area.end >= comp.duration {
        true => duration,
        false => area.end.clamp(start, duration),
    };
    let end = match end > start {
        true => end,
        false => duration,
    };
    if start != now.work_area.start {
        set(tx, &comp.path, "work_area_start", Value::Time(start))?;
    }
    let now = query::comp_info(tx.stage(), &comp.path).map_or(now.work_area, |c| c.work_area);
    if end != now.end {
        let length = Value::Time(end - start);
        set(tx, &comp.path, "work_area_duration", length)?;
    }
    Ok(())
}

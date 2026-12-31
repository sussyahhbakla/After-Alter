//! Preserve the whole top-level LIST LRdr. Its LItm lists include output
//! module options that only the plug-in can interpret. Even padding matters.
use super::{
    Fields, Value, format_error,
    open_comps::Raw,
    update::body,
    write::{children, id_in, value},
};
use crate::{Error, Interchange};
use std::collections::HashSet;

pub(crate) const ATTR: &str = "ae:renderQueue";

pub(super) fn in_body(bytes: &[u8]) -> Option<&[u8]> {
    Raw(bytes)
        .find(|c| c.tag == b"LIST" && c.data.starts_with(b"LRdr"))
        .map(|c| c.whole)
}

/// Byte scans for BAE's own markers and controller ids must neither look
/// inside a plug-in's private data nor match across its boundary.
pub(super) fn outside(file: &[u8]) -> [std::ops::Range<usize>; 2] {
    let Some(queue) = body(file).ok().and_then(in_body) else {
        return [0..file.len(), 0..0];
    };
    let start = queue.as_ptr() as usize - file.as_ptr() as usize;
    [0..start, start + queue.len()..file.len()]
}

pub(super) fn saved(doc: &Interchange) -> Result<Option<&[u8]>, Error> {
    let Some(queue) = doc.root("project").and_then(|p| value(p, ATTR)) else {
        return Ok(None);
    };
    // A project attribute must never be able to append unrelated root chunks.
    if let Value::Bytes(bytes) = queue
        && in_body(bytes).is_some_and(|q| q.len() == bytes.len() && q.len().is_multiple_of(2))
    {
        return Ok(Some(bytes));
    }
    Err(format_error("invalid saved render queue"))
}

/// A queue that had to change when the project was saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QueueChange {
    Kept,
    Removed(usize),
    Unreadable,
}

const ROW: usize = 2246;

// AE 26.2.1: deleting comp 25 from [25, 13] removed a row, five Rout
// entries and one pair inside the single LItm list. The surviving row
// and pair were identical, including the output plug-in's private data.
fn filter(raw: &[u8], doc: &Interchange) -> Option<(Vec<u8>, usize)> {
    let chunks = raw.get(12..)?;
    let find = |tag: &[u8; 4]| Raw(chunks).find(|c| c.tag == tag);
    let list = |kind: &[u8; 4]| Raw(chunks).find(|c| c.tag == b"LIST" && c.data.starts_with(kind));
    let entries = list(b"list")?;
    let mut fields = Raw(&entries.data[4..]);
    let header = fields
        .next()
        .filter(|c| c.tag == b"lhd3" && c.data.len() >= 32)?;
    let count = Fields(header.data).u32(8)? as usize;
    let items = list(b"LItm");
    if count == 0 && fields.0.is_empty() && items.as_ref().is_none_or(|c| c.data.len() == 4) {
        return Some((Vec::new(), 0));
    }
    let rows = fields.next().filter(|c| c.tag == b"ldat")?.data;
    if Fields(header.data).u32(16)? != ROW as u32
        || count.checked_mul(ROW)? != rows.len()
        || !fields.0.is_empty()
    {
        return None;
    }
    let items = items?;
    let mut pairs = Raw(&items.data[4..]);
    let route = find(b"Rout")?;
    let n = Fields(route.data).u32(0)? as usize;
    let mut routes = route.data.get(4..)?;
    if n.checked_mul(4)? != routes.len() {
        return None;
    }
    let comps: HashSet<_> = children(&doc.prims, "comps")
        .iter()
        .filter_map(|t| id_in(t, "ae:id").or_else(|| id_in(t, bae_model::AE_ID)))
        .collect();
    let at = |s: &[u8]| s.as_ptr() as usize - raw.as_ptr() as usize;
    if at(route.data) >= at(entries.data) || at(entries.data) >= at(items.data) {
        return None;
    }
    let mut cuts = Vec::new();
    let (mut output_bytes, mut path_bytes) = (0, 0);
    for row in rows.as_chunks::<ROW>().0 {
        let options = pairs.next()?;
        let output = pairs.next()?;
        let h = Raw(options.data.strip_prefix(b"list")?).next()?;
        if options.tag != b"LIST"
            || output.tag != b"LIST"
            || !output.data.starts_with(b"LOm ")
            || h.tag != b"lhd3"
        {
            return None;
        }
        let outputs = Fields(h.data).u32(8)? as usize;
        let (paths, rest) = routes.split_at_checked((3 + 2 * outputs) * 4)?;
        routes = rest;
        if !comps.contains(&Fields(row).u32(8)?) {
            let size = options.whole.len() + output.whole.len();
            cuts.extend([
                (at(row), ROW),
                (at(paths), paths.len()),
                (at(options.whole), size),
            ]);
            output_bytes += size;
            path_bytes += paths.len();
        }
    }
    if !pairs.0.is_empty() || !routes.is_empty() {
        return None;
    }
    let removed = cuts.len() / 3;
    if removed == 0 {
        return Some((Vec::new(), 0));
    }
    let remaining = count - removed;
    let mut data = raw.to_vec();
    let mut put = |offset: usize, n: usize| {
        data[offset..offset + 4].copy_from_slice(&(n as u32).to_be_bytes())
    };
    put(at(header.data) + 8, remaining);
    for field in [12, 24, 28] {
        put(at(header.data) + field, remaining.max(1));
    }
    let mut records = removed * ROW;
    if remaining == 0 {
        cuts.push((at(rows) - 8, 8)); // No ldat in an empty queue.
        records += 8;
    } else {
        put(at(rows) - 4, remaining * ROW);
    }
    put(at(entries.data) - 4, entries.data.len() - records);
    put(at(items.data) - 4, items.data.len() - output_bytes);
    put(at(route.data) - 4, route.data.len() - path_bytes);
    put(at(route.data), n - path_bytes / 4);
    put(4, raw.len() - 8 - records - output_bytes - path_bytes);
    // Compact once, keeping the opaque payload and alignment of each survivor.
    let first_removed = cuts[0].0 == at(rows);
    cuts.sort_unstable();
    let mut shift = 0;
    for (i, &(start, len)) in cuts.iter().enumerate() {
        let end = cuts.get(i + 1).map_or(data.len(), |c| c.0);
        data.copy_within(start + len..end, start - shift);
        shift += len;
    }
    data.truncate(data.len() - shift);
    if first_removed && remaining > 0 {
        data[at(route.data) + 4] &= !0x40;
    }
    Some((data, removed))
}

fn replace(bytes: &mut Vec<u8>, new: &[u8]) -> Result<(), Error> {
    let inside = body(bytes)?;
    let current = in_body(inside).ok_or_else(|| format_error("missing render queue"))?;
    let start = current.as_ptr() as usize - bytes.as_ptr() as usize;
    let end = start + current.len();
    let len = u32::try_from(4 + inside.len() - current.len() + new.len())
        .map_err(|_| format_error("RIFX exceeds 4 GiB"))?;
    bytes.splice(start..end, new.iter().copied());
    bytes[4..8].copy_from_slice(&len.to_be_bytes());
    Ok(())
}

/// Reconcile a queue with the saved comps. Called also for the unchanged
/// file fast path, since an incoming file may already have dangling ids.
pub fn reconcile_render_queue(
    original: Option<&[u8]>,
    doc: &Interchange,
    bytes: &mut Vec<u8>,
) -> Result<QueueChange, Error> {
    let source = original.and_then(|b| body(b).ok()).and_then(in_body);
    let Some(raw) = source.or(saved(doc)?) else {
        return Ok(QueueChange::Kept);
    };
    let current = in_body(body(bytes)?);
    let (new, change) = match filter(raw, doc) {
        Some((_, 0)) => {
            if current != Some(raw) {
                return Err(format_error("the original render queue was not preserved"));
            }
            return Ok(QueueChange::Kept);
        }
        Some((data, n)) => (data, QueueChange::Removed(n)),
        None => (super::write::empty_queue(), QueueChange::Unreadable),
    };
    if current != Some(&new) {
        replace(bytes, &new)?;
    }
    Ok(change)
}

/// Recreate the unfiltered file for a backup if only a native project remains.
pub fn with_original_queue(doc: &Interchange, mut bytes: Vec<u8>) -> Result<Vec<u8>, Error> {
    if let Some(raw) = saved(doc)? {
        replace(&mut bytes, raw)?;
    }
    Ok(bytes)
}

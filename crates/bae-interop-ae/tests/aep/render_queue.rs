//! Synthetic RIFX fixture. Keep unknown data, even non-zero alignment
//! bytes. No AE file or output plug-in needed.
use bae_interop_ae::{aep, export, open_document_into, plan_import};
use bae_model::{AttrSpec, Project, Stage, Value};
use std::path::Path;

const NONE: fn(&str) -> Option<bae_model::EffectDef> = |_| None;

fn chunk(tag: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.extend((bytes.len() as u32).to_be_bytes());
    out.extend(bytes);
    if bytes.len() % 2 == 1 {
        out.push(0x9b);
    }
    out
}

fn fixture(ids: &[u32]) -> (Vec<u8>, Vec<u8>) {
    let mut doc = super::example();
    let comps = &mut doc
        .prims
        .iter_mut()
        .find(|t| t.name == "comps")
        .unwrap()
        .children;
    let mut comp = comps.pop().unwrap();
    comp.children.clear();
    for id in [13, 25] {
        comp.name = format!("Comp{id}");
        comp.spec
            .attrs
            .insert("ae:id".into(), AttrSpec::with_value(Value::Int(id)));
        comps.push(comp.clone());
    }
    let mut file = aep::encode(&doc, &NONE).unwrap();
    let at = file.windows(4).position(|w| w == b"LRdr").unwrap() - 8;
    let len = u32::from_be_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
    let mut header = [0; 52];
    let n = ids.len() as u32;
    header[8..12].copy_from_slice(&n.to_be_bytes());
    for at in [12, 24, 28] {
        header[at..at + 4].copy_from_slice(&n.max(1).to_be_bytes());
    }
    header[16..20].copy_from_slice(&2246u32.to_be_bytes());
    let mut list = b"list".to_vec();
    list.extend(chunk(b"lhd3", &header));
    let mut data = vec![0; 2246 * ids.len()];
    for (row, id) in data.as_chunks_mut::<2246>().0.iter_mut().zip(ids) {
        row[8..12].copy_from_slice(&id.to_be_bytes());
    }
    if !data.is_empty() {
        list.extend(chunk(b"ldat", &data));
    }
    let mut queue = b"LRdr".to_vec();
    queue.extend(chunk(b"Rhed", &[0; 20]));
    let mut routes = (n * 5).to_be_bytes().to_vec();
    let mut item = b"LItm".to_vec();
    for (i, id) in ids.iter().enumerate() {
        let flags = if i == 0 { 20u32 } else { 0x40000014 };
        routes.extend(
            [flags, 0x80000014, 0xa000008f, 0x80000014, 0xa00000a1]
                .into_iter()
                .flat_map(u32::to_be_bytes),
        );
        let mut settings = b"list".to_vec();
        let mut h = [0; 52];
        h[11] = 1;
        settings.extend(chunk(b"lhd3", &h));
        item.extend(chunk(b"LIST", &settings));
        let mut module = b"LOm ".to_vec();
        module.extend(chunk(b"xopt", b"\0\xffLRdr\0"));
        // Even BAE's private error marker is just data in an output module.
        module.extend(chunk(b"xopt", b"!bae\0\0\0\x16cannot be written here"));
        module.extend(chunk(b"xopt", &id.to_be_bytes()));
        item.extend(chunk(b"LIST", &module));
    }
    queue.extend(chunk(b"Rout", &routes));
    queue.extend(chunk(b"LIST", &list));
    queue.extend(chunk(b"LIST", &item));
    queue.extend(chunk(b"junk", b"unrecognised\0"));
    let queue = chunk(b"LIST", &queue);
    file.splice(at..at + 8 + len, queue.iter().copied());
    let size = (file.len() - 8) as u32;
    file[4..8].copy_from_slice(&size.to_be_bytes());
    (file, queue)
}

fn assert_kept(bytes: &[u8], queue: &[u8]) {
    let at = bytes
        .windows(4)
        .position(|w| w == b"LRdr")
        .expect("missing queue")
        - 8;
    assert!(bytes[at..].starts_with(queue), "render queue changed");
}

#[test]
fn unchanged_queue_survives_rewrite_patch_and_native_project() {
    for ids in [&[][..], &[25], &[25, 25], &[25, 13]] {
        let (file, queue) = fixture(ids);
        let doc = aep::read_aep(&file, "queue.aep").unwrap();
        assert_kept(&aep::encode(&doc, &NONE).unwrap(), &queue);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bridge.bae");
        let mut project = Project::new();
        open_document_into(&doc, Path::new("queue.aep"), &mut project.stage, &NONE).unwrap();
        project.save_as(&path).unwrap();
        let reopened = Project::open(&path).unwrap();
        let before = export::export(&reopened.stage, &Default::default());
        let mut after = before.clone();
        let comps = after.prims.iter_mut().find(|t| t.name == "comps").unwrap();
        comps.children[0]
            .spec
            .attrs
            .insert("width".into(), AttrSpec::with_value(Value::Int(128)));
        let after = aep::with_ids(after, Some((&before, &file)));
        assert_kept(&aep::encode(&after, &NONE).unwrap(), &queue);
        let edited = aep::encode_edits(&file, &before, &after, &NONE).unwrap();
        assert_ne!(file, edited);
        assert_kept(&edited, &queue);
        let (older, _) = aep::for_older(&edited, aep::Older::V25).unwrap();
        assert_kept(&older, &queue);
        assert_kept(&aep::current(&older).unwrap(), &queue);
    }
}

#[test]
fn importing_items_does_not_replace_the_project_queue() {
    let (file, _) = fixture(&[25]);
    let doc = aep::read_aep(&file, "import.aep").unwrap();
    let plan = plan_import(
        &doc,
        Path::new("import.aep"),
        &Stage::new(),
        &NONE,
        &Default::default(),
    )
    .unwrap();
    assert!(plan.settings.iter().all(|(k, _)| k != "ae:renderQueue"));
}

fn changed_comp(ids: &[u32], delete: bool) {
    let (file, _) = fixture(ids);
    let doc = aep::read_aep(&file, "queue.aep").unwrap();
    let mut after = doc.clone();
    let comps = &mut after
        .prims
        .iter_mut()
        .find(|t| t.name == "comps")
        .unwrap()
        .children;
    if delete {
        comps.retain(|c| c.name != "Comp25");
    }
    for c in comps {
        c.spec
            .attrs
            .insert("width".into(), AttrSpec::with_value(Value::Int(102)));
    }
    let (_, expected) = fixture(&[13]);
    for mut bytes in [
        aep::encode(&after, &NONE).unwrap(),
        aep::encode_edits(&file, &doc, &after, &NONE).unwrap(),
    ] {
        let change = aep::reconcile_render_queue(Some(&file), &after, &mut bytes).unwrap();
        assert_eq!(change, aep::QueueChange::Removed(ids.len() - 1));
        assert_kept(&bytes, &expected);
        let back = aep::read_aep(&bytes, "result.aep").unwrap();
        let comps = &back.root("comps").unwrap().children;
        assert_eq!(comps.len(), if delete { 1 } else { 2 });
        assert_eq!(comps[0].spec.attrs["width"].value, Some(Value::Int(102)));
    }
}

#[test]
fn remove_the_deleted_comp_but_keep_the_other_output_byte_for_byte() {
    changed_comp(&[25, 13], true);
}

#[test]
fn an_already_missing_comp_does_not_prevent_saving() {
    changed_comp(&[99, 13, 99], false);
}

#[test]
fn a_change_to_an_intact_queue_is_an_error() {
    let (file, _) = fixture(&[13]);
    let doc = aep::read_aep(&file, "queue.aep").unwrap();
    let mut damaged = file.clone();
    let at = damaged.windows(4).position(|s| s == b"xopt").unwrap();
    damaged[at + 15] ^= 1;
    assert!(aep::reconcile_render_queue(Some(&file), &doc, &mut damaged).is_err());
}

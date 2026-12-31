use bae_interop_ae::aep::{patch, save_aep};
use std::fs;

fn chunk(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut data = [tag.as_slice(), &(body.len() as u32).to_be_bytes(), body].concat();
    if body.len() % 2 == 1 {
        data.push(0x51);
    }
    data
}
fn group(tag: &[u8; 4], content: &[u8]) -> Vec<u8> {
    chunk(b"LIST", &[tag.as_slice(), content].concat())
}
fn file(content: &[u8]) -> Vec<u8> {
    chunk(b"RIFX", &[b"Egg!".as_slice(), content].concat())
}
fn layer(id: u32, flags: u8, name: &str, private: &[u8]) -> Vec<u8> {
    let mut ldta = [0; 164];
    ldta[..4].copy_from_slice(&id.to_be_bytes());
    ldta[39] = flags;
    group(
        b"Layr",
        &[
            chunk(b"ldta", &ldta),
            private.to_vec(),
            chunk(b"Utf8", name.as_bytes()),
        ]
        .concat(),
    )
}

#[test]
fn controller_ids_in_render_options_are_private() {
    let ours = b"11111111-2222-3333-4444-555555555555";
    let theirs = b"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    let options = [b"opt".as_slice(), ours, b"!"].concat();
    let queue = group(b"LRdr", &chunk(b"xopt", &options));
    let make = |id: &[u8], reference: &[u8], private: &[u8]| {
        let mut item = [0; 20];
        item[19] = 1;
        let data = [chunk(b"idta", &item), group(b"CIF3", &chunk(b"uuid", id))].concat();
        file(
            &[
                group(b"Item", &data),
                chunk(b"ref ", reference),
                private.to_vec(),
            ]
            .concat(),
        )
    };
    let source = make(theirs, b"", &queue);
    let edited = patch(&source, &make(ours, b"", &[]), &make(ours, ours, &[])).unwrap();
    assert_eq!(edited, make(theirs, theirs, &queue));
}

#[test]
fn edits_only_the_target_id_and_preserves_padding_flags_and_trailer() {
    let unknown = chunk(b"ZZZZ", b"odd");
    let src = |name: &str, flags: u8| {
        [
            file(
                &[
                    layer(10, 1, "A", &[]),
                    layer(4, flags, name, &unknown),
                    unknown.clone(),
                ]
                .concat(),
            ),
            b"trailer".to_vec(),
        ]
        .concat()
    };
    let base = file(&layer(4, 1, "B", &[]));
    let change = file(&layer(4, 0, "Longer", &[]));
    assert_eq!(
        patch(&src("B", 0x81), &base, &base).unwrap(),
        src("B", 0x81)
    );
    assert_eq!(
        patch(&src("B", 0x81), &base, &change).unwrap(),
        src("Longer", 0x80)
    );
    assert!(patch(&src("B", 1)[..29], &base, &change).is_err());
}

#[test]
fn reordering_keeps_each_layers_unknown_data() {
    let source = |id| layer(id, 1, "same", &chunk(b"test", &[id as u8]));
    let a = layer(1, 1, "same", &[]);
    let b = layer(2, 1, "same", &[]);
    assert_eq!(
        patch(
            &file(&[source(1), source(2)].concat()),
            &file(&[a.clone(), b.clone()].concat()),
            &file(&[b, a].concat())
        )
        .unwrap(),
        file(&[source(2), source(1)].concat())
    );
}

#[test]
fn new_layer_gets_the_host_view_records_before_existing_layer() {
    let first = layer(1, 1, "first", &[]);
    let new = layer(2, 1, "new", &[]);
    let camera = group(b"DLay", &[]);
    let view = chunk(b"fvdv", &[0; 4]);
    let full_view = [group(b"Ewst", &[]), view.clone()].concat();
    let project = |prefix: &[u8], v: &[u8]| file(&[prefix, &first, v, &camera, v].concat());
    let add = |v: &[u8]| [new.as_slice(), v].concat();
    let result = patch(
        &project(&[], &full_view),
        &project(&[], &view),
        &project(&add(&view), &view),
    )
    .unwrap();
    assert_eq!(result, project(&add(&full_view), &full_view));
}

#[test]
fn backups_keep_the_first_and_last_ten_per_project() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("Film.aep");
    let other = dir.path().join("Film 2.aep");
    // The existing folder was made while the interface was in Chinese.
    bae_i18n::register(&[("BAE Backups", "BAE 备份")]);
    let folder = dir.path().join("BAE 备份");
    fs::create_dir(&folder).unwrap();
    let version = |i| file(&layer(1, i, "Scene", &[]));
    let unrelated = folder.join("Film 2025-01-02 03-04-05.aep");
    let legacy = dir.path().join("Film BAE 备份 179860173287.aep");
    for path in [&project, &other, &unrelated, &legacy] {
        fs::write(path, version(0)).unwrap();
    }
    let second = save_aep(&other, &version(1), None).unwrap().unwrap();
    let mut backups = Vec::new();
    for i in 1..=12 {
        let p = save_aep(&project, &version(i), Some(&version(i - 1)))
            .unwrap()
            .unwrap();
        assert_eq!(p.parent(), Some(folder.as_path()));
        assert!(
            p.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("Film 20")
        );
        if i == 2 {
            let f = fs::File::options().write(true).open(&p).unwrap();
            let time = f.metadata().unwrap().modified().unwrap();
            f.set_modified(time - std::time::Duration::from_secs(2))
                .unwrap();
        }
        backups.push(p);
    }
    for (i, path) in backups.iter().enumerate() {
        if i == 1 {
            assert!(!path.exists());
        } else {
            assert_eq!(fs::read(path).unwrap(), version(i as u8));
        }
    }
    // A user replaced a backup with a different file.
    fs::write(&backups[2], b"private").unwrap();
    save_aep(&project, &version(13), None).unwrap();
    assert_eq!(fs::read(&backups[2]).unwrap(), b"private");
    for path in [&second, &unrelated, &legacy, &backups[0]] {
        assert_eq!(fs::read(path).unwrap(), version(0));
    }
}

#[test]
fn backups_fall_back_beside_the_project_when_the_folder_cannot_be_used() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("Film.aep");
    let folder = dir.path().join("BAE Backups");
    let a = file(&layer(1, 0, "A", &[]));
    let b = file(&layer(1, 1, "B", &[]));
    fs::write(&project, &a).unwrap();
    fs::create_dir(&folder).unwrap();
    let writable = fs::metadata(&folder).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&folder, read_only).unwrap();
    let result = save_aep(&project, &b, Some(&a));
    fs::set_permissions(&folder, writable).unwrap();
    let backup = result.unwrap().unwrap();
    assert_eq!(backup.parent(), Some(dir.path()));
    assert_eq!(fs::read(backup).unwrap(), a);
    assert_eq!(fs::read(&project).unwrap(), b);
    fs::remove_dir(&folder).unwrap();
    fs::write(&folder, b"private").unwrap();
    let backup = save_aep(&project, &a, Some(&b)).unwrap().unwrap();
    assert_eq!(backup.parent(), Some(dir.path()));
    assert_eq!(fs::read(backup).unwrap(), b);
    assert_eq!(fs::read(folder).unwrap(), b"private");
}

#[test]
fn backup_is_exact_and_stale_or_failed_writes_do_not_replace_the_target() {
    let dir = std::env::temp_dir().join(format!("bae-save-aep-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Example.aep");
    let a = file(&layer(1, 0, "A", &[]));
    let b = file(&layer(1, 1, "B", &[]));
    assert!(save_aep(&path, &a, None).unwrap().is_none());
    assert!(save_aep(&path, &b, Some(&b)).is_err());
    assert!(save_aep(&path, b"bad", Some(&a)).is_err());
    assert_eq!(fs::read(&path).unwrap(), a);
    assert_eq!(files(&dir), 1);
    let backup = save_aep(&path, &b, Some(&a)).unwrap().unwrap();
    assert_eq!(backup.parent().unwrap(), dir.join("BAE Backups"));
    assert_eq!(fs::read(&backup).unwrap(), a);
    assert_eq!(fs::read(&path).unwrap(), b);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_read_only_ae_project_stays_intact_in_a_writable_folder() {
    let dir = tempfile_dir("bae-save-aep-read-only");
    let path = dir.join("Example.aep");
    let before = file(&layer(1, 0, "A", &[]));
    let after = file(&layer(1, 1, "B", &[]));
    save_aep(&path, &before, None).unwrap();
    let original = fs::metadata(&path).unwrap().permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    let result = save_aep(&path, &after, Some(&before));
    fs::set_permissions(&path, original).unwrap();
    assert_eq!(
        result.unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(files(&dir), 1);
    fs::remove_dir_all(dir).unwrap();
}

/// The file was deleted, moved or renamed after it was opened: After Effects 26.2.1 writes it
/// again where it was. What it was is kept beside it, as at every save. Without its folder
/// there is nowhere to write to.
#[test]
fn a_project_whose_file_is_gone_is_written_there_again() {
    let dir = tempfile_dir("bae-save-aep-gone");
    let path = dir.join("Example.aep");
    let a = file(&layer(1, 0, "A", &[]));
    let b = file(&layer(1, 1, "B", &[]));
    save_aep(&path, &a, None).unwrap();
    fs::rename(&path, dir.join("Moved.aep")).unwrap();
    let backup = save_aep(&path, &b, Some(&a)).unwrap().unwrap();
    assert_eq!(fs::read(&path).unwrap(), b);
    assert_eq!(fs::read(&backup).unwrap(), a);
    assert_eq!(fs::read(dir.join("Moved.aep")).unwrap(), a);
    assert_eq!(files(&dir), 3);
    fs::remove_dir_all(&dir).unwrap();
    let error = save_aep(&path, &a, Some(&b)).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(!dir.exists());
}

/// An AE project on a share without `F_FULLFSYNC` (macOS's SMB client,
/// #1188): saved and backed up through the plain sync; a disk error from the
/// sync still fails the save and leaves the project and no temporary file.
#[test]
fn an_aep_saves_on_a_share_without_a_full_sync() {
    use bae_model::durable::fallbacks;
    use bae_model::durable::fault::{SyncFault, set_full_sync};
    let dir = tempfile_dir("bae-save-aep-share");
    let path = dir.join("Example.aep");
    let a = file(&layer(1, 0, "A", &[]));
    let b = file(&layer(1, 1, "B", &[]));
    let before = fallbacks();
    set_full_sync(Some(SyncFault::Unsupported));
    let first = save_aep(&path, &a, None);
    let second = save_aep(&path, &b, Some(&a));
    set_full_sync(None);
    assert!(first.unwrap().is_none());
    let backup = second.unwrap().unwrap();
    assert!(fallbacks() > before, "the plain sync was not used");
    assert_eq!(fs::read(&path).unwrap(), b);
    assert_eq!(fs::read(&backup).unwrap(), a);
    fs::remove_file(&backup).unwrap();

    set_full_sync(Some(SyncFault::DiskError));
    let failed = save_aep(&path, &a, Some(&b));
    set_full_sync(None);
    assert!(failed.is_err(), "a disk error did not fail the save");
    assert_eq!(fs::read(&path).unwrap(), b);
    assert_eq!(files(&dir), 2); // The project and its backup directory.
    fs::remove_dir_all(dir).unwrap();
}

/// A file another program has open, shared with nobody, for reading, or for writing as well:
/// that is what the save says, and the folder is as it was.
#[cfg(windows)]
#[test]
fn a_file_in_use_is_said_to_be_and_nothing_is_left() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile_dir("bae-save-aep-in-use");
    let path = dir.join("Film.aep");
    let [a, b] = ["A", "B"].map(|name| file(&layer(1, 0, name, b"private")));
    save_aep(&path, &a, None).unwrap();
    for share in [0, 1, 3] {
        let mut open = fs::OpenOptions::new();
        let held = open.read(true).share_mode(share).open(&path).unwrap();
        let error = save_aep(&path, &b, Some(&a)).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(32), "shared {share}: {error}");
        drop(held);
        assert_eq!(files(&dir), 1, "shared {share}");
        assert_eq!(fs::read(&path).unwrap(), a);
    }
    save_aep(&path, &b, Some(&a)).unwrap();
    assert_eq!(files(&dir), 2);
    fs::remove_dir_all(dir).unwrap();
}

/// How many files there are, without those macOS puts beside each on a disk that cannot keep
/// what it notes of a file (exFAT).
fn files(dir: &std::path::Path) -> usize {
    let own = |e: &fs::DirEntry| !e.file_name().to_string_lossy().starts_with("._");
    let all = fs::read_dir(dir).unwrap().map(Result::unwrap);
    all.filter(own).count()
}

fn tempfile_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    dir
}

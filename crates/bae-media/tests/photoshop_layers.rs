//! The layers of a Photoshop file are opened one by one.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bae_media::{FrameCache, MediaFormats, MediaLibrary, OpenOptions};
use bae_model::psd::{LayerImage, LayerKey, NO_LAYER, PixelMask};

/// One the file does not have says nothing about the others: not before they are opened
/// either, nor about the whole picture.
#[test]
fn a_layer_that_is_gone_is_the_only_one() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../bae-interop-psd/tests/fixtures/art.psd");
    let cache = Arc::new(FrameCache::new(1 << 20));
    let library = Arc::new(MediaLibrary::new(MediaFormats::builtin(), cache));
    let of = |key| OpenOptions {
        psd_layer: Some(LayerImage {
            key,
            canvas: true,
            mask: PixelMask::AsSaved,
        }),
        ..OpenOptions::default()
    };
    let gone = LayerKey::Index(NO_LAYER);
    let error = library.source_info(&path, &of(gone)).err().unwrap();
    let why = Some(error.to_string());
    assert_eq!(library.open_error(&path, Some(gone)), why);
    assert_eq!(library.preview_info(&path, &of(gone)).err(), why);
    // No reason to read the file again, as half of one would be.
    assert_eq!(library.unread(&path), None);
    for options in [of(LayerKey::Id(2)), OpenOptions::default()] {
        let layer = options.psd_layer.map(|layer| layer.key);
        assert_eq!(library.open_error(&path, layer), None);
        let began = Instant::now();
        while library.preview_info(&path, &options).unwrap().is_none() {
            assert!(began.elapsed() < Duration::from_secs(20), "{options:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    // It is still gone, until the file changes.
    assert_eq!(library.open_error(&path, Some(gone)), why);
    library.invalidate(&path);
    assert_eq!(library.open_error(&path, Some(gone)), None);
}

/// Half of a file, for it is being saved, is one to be read again.
#[test]
fn half_of_a_file_is_not_read() {
    let art = include_bytes!("../../bae-interop-psd/tests/fixtures/art.psd");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("art.psd");
    std::fs::write(&path, &art[..60]).unwrap();
    let cache = Arc::new(FrameCache::new(1 << 20));
    let library = MediaLibrary::new(MediaFormats::builtin(), cache);
    let layer = OpenOptions {
        psd_layer: Some(LayerImage {
            key: LayerKey::Id(2),
            canvas: true,
            mask: PixelMask::AsSaved,
        }),
        ..OpenOptions::default()
    };
    assert!(library.source_info(&path, &layer).is_err());
    assert_eq!(library.unread(&path), Some(false));
    std::fs::write(&path, art).unwrap();
    library.invalidate(&path);
    assert!(library.source_info(&path, &layer).is_ok());
    assert_eq!(library.unread(&path), None);
}

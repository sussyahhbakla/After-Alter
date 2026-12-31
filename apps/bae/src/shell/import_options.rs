//! What the Import File dialog's options offer for the files picked so far, as
//! in AE: a "<Format> Sequence" check box for a still image (checked when it is one
//! of a series, "Sequence not available" for other files); Import As only for
//! layered Photoshop files. The formats come from `bae-media`, so the dialogs
//! follow what BAE can import. The Windows dialog asks here for every
//! selection; the macOS panel gets the format names once. The dialogs of a Linux
//! desktop show none of the options: BAE asks after them (`bae_ui_motion::import`).

use std::path::Path;
#[cfg(any(windows, target_os = "linux", test))]
use std::path::PathBuf;

use bae_media::MediaFormats;

#[cfg(any(windows, target_os = "linux", test))]
use crate::i18n::tr;

/// What was chosen in a dialog without options: read as After Effects' panel would have it
/// without another click.
#[cfg(target_os = "linux")]
pub fn selection(paths: Vec<PathBuf>) -> bae_ui::files::ImportSelection {
    bae_ui::files::ImportSelection {
        sequences: matches!(&paths[..], [one] if in_series(one)),
        paths,
        alphabetical: false,
        create_comp: false,
        photoshop_kind: Default::default(),
    }
}

/// `request` with the filters of the Windows dialog. (File names of cameras are often in
/// capitals, and here `*.jpg` does not have to mean them, too.)
#[cfg(target_os = "linux")]
pub fn with_filters(request: &bae_ui::files::OpenRequest) -> bae_ui::files::OpenRequest {
    let known = acceptable_extensions(&MediaFormats::builtin());
    let capitals: Vec<String> = known.iter().map(|e| e.to_ascii_uppercase()).collect();
    let mut request = request.clone();
    request.filters = vec![
        (
            tr("All Acceptable Files").to_owned(),
            known.into_iter().chain(capitals).collect(),
        ),
        (tr("All Files").to_owned(), vec!["*".to_owned()]),
    ];
    request
}

/// The "<Format> Sequence" check box for the first selected file.
#[cfg(any(windows, test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequenceCheck {
    /// "PNG Sequence", or "Sequence not available".
    pub label: String,
    pub enabled: bool,
    /// [`in_series`], when it is the only file selected.
    pub checked: bool,
}

/// Whether AE takes the one picture selected for one of a sequence and ticks the box: when
/// the picture before or after it is there (AE 26.2.1). One with a number in its name and no
/// such neighbour is a still, and so are several selected together. (AE knows no sequences
/// of WebP files; here one has to be asked for.)
pub fn in_series(path: &Path) -> bool {
    let webp = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("webp"));
    !webp && bae_media::sequence::has_neighbor(path)
}

/// The check box for the files selected; the first one decides what it is called (none
/// selected: not available).
#[cfg(any(windows, test))]
pub fn sequence_check(formats: &MediaFormats, selected: &[PathBuf]) -> SequenceCheck {
    match (selected.first()).and_then(|p| Some((p, still_format(formats, p)?))) {
        Some((path, name)) => SequenceCheck {
            label: tr("{} Sequence").replace("{}", &name),
            enabled: true,
            checked: selected.len() == 1 && in_series(path),
        },
        None => SequenceCheck {
            label: tr("Sequence not available").to_owned(),
            enabled: false,
            checked: false,
        },
    }
}

/// A layered Photoshop document (Import As applies to it).
#[cfg(any(windows, test))]
pub fn is_layered(path: &Path) -> bool {
    extension(path).is_some_and(|e| e == "psd" || e == "psb")
}

/// Every extension BAE imports, for the "All Acceptable Files" filter.
#[cfg(any(windows, target_os = "linux", test))]
pub fn acceptable_extensions(formats: &MediaFormats) -> Vec<String> {
    let mut all: Vec<String> = formats
        .iter()
        .flat_map(|f| f.extensions().iter().map(|e| e.to_ascii_lowercase()))
        .collect();
    all.extend(
        bae_media::audio::AUDIO_EXTENSIONS
            .iter()
            .map(|s| s.to_string()),
    );
    all.extend(bae_ui_motion::import::other_extensions().map(str::to_owned));
    all.sort();
    all.dedup();
    all
}

/// The still formats that import as sequences: each extension (lowercase) and
/// AE's name for its format (the importer's name: "PNG", "OpenEXR").
#[cfg(any(target_os = "macos", windows, test))]
pub fn sequence_formats(formats: &MediaFormats) -> Vec<(String, String)> {
    formats
        .iter()
        .filter(|f| f.is_image())
        .flat_map(|f| {
            f.extensions().iter().map(|e| {
                let name = match f.id() {
                    "png" => "PNG".to_owned(),
                    "jpeg" => "JPEG".to_owned(),
                    "tiff" => "TIFF".to_owned(),
                    "exr" => "OpenEXR".to_owned(),
                    "webp" => "WebP".to_owned(),
                    "tga" => "Targa".to_owned(),
                    _ => e.to_ascii_uppercase(),
                };
                (e.to_ascii_lowercase(), name)
            })
        })
        .collect()
}

/// AE's name for the still format of `path`, when it can be read as an image
/// sequence.
#[cfg(any(windows, test))]
fn still_format(formats: &MediaFormats, path: &Path) -> Option<String> {
    let ext = extension(path)?;
    sequence_formats(formats)
        .into_iter()
        .find_map(|(e, name)| (e == ext).then_some(name))
}

#[cfg(any(windows, test))]
fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As After Effects 26.2.1's panel has it for the same files.
    #[test]
    fn stills_offer_a_named_sequence_checked_when_one_of_a_series() {
        let formats = MediaFormats::builtin();
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        for name in [
            "shot_0001.png",
            "shot_0002.png",
            "IMG_7.jpg",
            "a1.webp",
            "a2.webp",
        ] {
            std::fs::write(file(name), b"").unwrap();
        }
        let check = |name: &str| sequence_check(&formats, &[file(name)]);
        for name in ["shot_0001.png", "shot_0002.png"] {
            let png = check(name);
            assert!(png.enabled && png.checked);
            assert_eq!(png.label, tr("{} Sequence").replace("{}", "PNG"));
        }
        // Both selected: two pictures.
        let both = ["shot_0001.png", "shot_0002.png"].map(file);
        let both = sequence_check(&formats, &both);
        assert!(both.enabled && !both.checked);
        // A picture on its own is a still, whatever it is called.
        for name in ["logo.JPG", "IMG_7.jpg"] {
            let still = check(name);
            assert!(still.enabled && !still.checked, "{name}");
            assert_eq!(still.label, tr("{} Sequence").replace("{}", "JPEG"));
        }
        let webp = check("a1.webp");
        assert!(webp.enabled && !webp.checked);
        assert_eq!(
            check("plate.0001.exr").label,
            tr("{} Sequence").replace("{}", "OpenEXR")
        );
        for none in ["clip_01.mov", "layers.psd", "notes.txt"] {
            let c = check(none);
            assert!(!c.enabled && !c.checked, "{none}");
            assert_eq!(c.label, tr("Sequence not available"));
        }
        assert!(!sequence_check(&formats, &[]).enabled);
    }

    /// What the dialog of a Linux desktop cannot ask is as the other systems' dialogs begin. It
    /// shows files with an ending in capitals, too.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_dialog_without_options_reads_files_as_the_others_begin() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &&str| dir.path().join(name);
        let all = ["shot_0001.png", "shot_0002.png", "Logo v3.png"];
        for name in &all {
            std::fs::write(file(name), b"").unwrap();
        }
        let sequence = |names: &[&str]| selection(names.iter().map(file).collect()).sequences;
        assert!(sequence(&all[..1]));
        for stills in [&all[..2], &all[2..], &[]] {
            assert!(!sequence(stills), "{stills:?}");
        }
        let request = with_filters(&Default::default());
        let [(_, known), (_, any)] = &request.filters[..] else {
            panic!("{request:?}")
        };
        for ending in ["jpg", "JPG", "mov"] {
            assert!(known.iter().any(|e| e == ending), "{ending}");
        }
        assert_eq!(any[..], ["*"]);
    }

    #[test]
    fn photoshop_files_are_layered_and_every_format_is_acceptable() {
        assert!(is_layered(Path::new("a.PSD")) && is_layered(Path::new("b.psb")));
        assert!(!is_layered(Path::new("c.png")));
        let all = acceptable_extensions(&MediaFormats::builtin());
        for ext in [
            "png", "jpg", "tif", "exr", "webp", "psd", "mpg", "vob", "flv", "dv", "ac3", "ape",
            "w64", "caf", "ogv", "amr", "dts", "fbx", "obj", "glb", "gltf", "json", "csv", "tsv",
            "mgjson", "ai", "pdf", "aep", "aepx",
        ] {
            assert!(all.iter().any(|e| e == ext), "{ext} in {all:?}");
        }
    }
}

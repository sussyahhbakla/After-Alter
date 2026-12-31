//! After Effects interchange (workstream 15): the bae-interchange format that
//! `bridges/ae/bae-export.jsx` writes in AE, read into a BAE project and
//! written back.
//!
//! ```text
//! AE ──bae-export.jsx──► interchange JSON ──import──► commands ──► Stage (one undo step)
//! Stage ──export──► interchange JSON ──bae-import.jsx──► AE
//! ```
//!
//! - [`format`]: the document (header, Prim trees in bae-model JSON, asset
//!   manifest, the exporter's report).
//! - [`names`]: the reversible `ae:` attribute names (AE matchName paths).
//! - [`mapping`]: AE properties and settings ↔ BAE attributes, one table for
//!   both directions.
//! - [`time`]: AE's decimal NTSC rates and comp ↔ layer key times.
//! - [`plan_import`] / [`ImportAe`] (`ae.import`): a file into the open
//!   project as one undo step, with an [`ImportReport`] of what did not map.
//! - [`mogrt`]: the project in a Motion Graphics template, unpacked to open.
//! - [`export`] / [`jsx`]: a project back into the format, and the AE script
//!   that rebuilds it in AE (File ▸ Export ▸ AE Script).
//!
//! The format: `docs/interop/bae-interchange.md`. No GPU, window or platform
//! dependencies.

mod ae_styles;
pub mod aep;
mod aep_text;
mod command;
mod disk;
mod error;
pub mod export;
pub mod format;
mod import;
pub mod jsx;
pub mod lottie;
pub mod mapping;
pub mod mogrt;
pub mod names;
mod relink;
mod report;
pub mod time;

pub use aep_text::{IllustratorText, TextOnPath, Unread, font_on_axes, illustrator_texts};
pub use command::{Effects, ImportAe, ImportAeParams, PreparedImport, register_commands};
pub use error::Error;
pub use format::{AssetEntry, ExportReport, Interchange, ReportItem};
pub use import::{
    COMPARED_SETTINGS, EffectLookup, ImportOptions, ImportPlan, carried_definition,
    is_empty_project, open_document_into, open_project_into, param_value, params_begun_with,
    plan_import, preview_import,
};
pub use report::{Counts, EntryKind, ImportReport, ReportEntry};

/// Reads an After Effects project (`.aep`) or an interchange file the export
/// script wrote, by content.
pub fn read_project(path: &std::path::Path) -> Result<Interchange, Error> {
    let bytes = std::fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })?;
    read_project_bytes(path, &bytes)
}

/// The bytes of an AE project as an `.aep` has them, whichever kind of file they are of.
pub fn as_aep(bytes: Vec<u8>) -> Result<Vec<u8>, Error> {
    match aep::is_aepx(&bytes) {
        true => aep::from_aepx(&bytes),
        false => Ok(bytes),
    }
}

/// Decode the exact bytes retained by the file-open worker.
pub fn read_project_bytes(path: &std::path::Path, bytes: &[u8]) -> Result<Interchange, Error> {
    if aep::is_aepx(bytes) {
        return read_project_bytes(path, &aep::from_aepx(bytes)?);
    }
    // Keep accepting interchange JSON renamed to .aep. Other .aep files
    // without a signature need the binary reader's header diagnostic.
    let binary = is_ae_file(path)
        && !bytes
            .strip_prefix(b"\xEF\xBB\xBF")
            .unwrap_or(bytes)
            .trim_ascii_start()
            .starts_with(b"{");
    if binary || aep::is_aep(bytes) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return aep::read_aep(bytes, &name);
    }
    Interchange::from_slice(bytes)
}

/// Whether File ▸ Import should hand `path` to the AE importer: an AE project, or
/// a file the export script wrote (`*.bae-interchange.json`).
pub fn is_project_file(path: &std::path::Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    is_ae_file(path) || name.ends_with(FILE_SUFFIX)
}

/// File extension of AE project files, read directly.
pub const AEP_EXTENSION: &str = "aep";

/// Of AE's XML projects: the same as text ([`aep::from_aepx`]).
pub const AEPX_EXTENSION: &str = "aepx";

/// Of AE's template projects: an `.aep` that is opened as a new project.
pub const AET_EXTENSION: &str = "aet";

/// The extensions of the files AE opens as a project.
pub const AE_EXTENSIONS: [&str; 3] = [AEP_EXTENSION, AEPX_EXTENSION, AET_EXTENSION];

/// Whether `path` is named like a project of AE's that can be saved to.
pub fn is_ae_project_name(path: &std::path::Path) -> bool {
    is_ae_file(path) && !has_extension(path, AET_EXTENSION)
}

/// Whether `path` is named like a file AE opens as a project.
pub fn is_ae_file(path: &std::path::Path) -> bool {
    AE_EXTENSIONS.iter().any(|e| has_extension(path, e))
}

/// Whether the name `path` ends in the extension `ext`, in whichever case.
pub fn has_extension(path: &std::path::Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// File extension of interchange files (`<project>.bae-interchange.json`).
pub const EXTENSION: &str = "json";
/// The suffix the AE export script gives its files.
pub const FILE_SUFFIX: &str = ".bae-interchange.json";

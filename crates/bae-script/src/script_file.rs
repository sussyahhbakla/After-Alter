//! The text of script files.

use std::io;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

/// The text of bytes that are no UTF-8, as the system reads them.
static READER: OnceLock<fn(&[u8]) -> String> = OnceLock::new();

/// How script files are read that are not UTF-8: in the encoding of the system, as in After
/// Effects (a comment in Chinese, saved by an editor that is not asked). The first one stays.
pub fn read_files_with(reader: fn(&[u8]) -> String) {
    let _ = READER.set(reader);
}

/// The text of the script file `path`; characters nobody can read are `�`, as they are mostly in
/// a comment. Says in the log that it begins: a script that hangs is told by that.
pub fn read_file(path: &Path) -> io::Result<String> {
    let (began, name) = (Instant::now(), name(&path.to_string_lossy()));
    let name = name.unwrap_or_default();
    let size = std::fs::metadata(path)?.len();
    tracing::info!("script {name}: {size} bytes");
    let text = String::from_utf8(std::fs::read(path)?).unwrap_or_else(|e| match READER.get() {
        Some(read) => read(e.as_bytes()),
        None => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    });
    let kind = match crate::jsxbin::is_jsxbin(&text) {
        true => "JSXBIN",
        false => "text",
    };
    tracing::info!("script {name}: read in {:.0?}, {kind}", began.elapsed());
    Ok(text)
}

/// The name of the file `path`, for the log: not the folders it is in.
pub(crate) fn name(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_in_another_encoding_is_read() {
        let dir = std::env::temp_dir().join(format!("bae-script-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.jsx");
        // (Two characters of GBK.)
        std::fs::write(&file, b"// \xd6\xd0\xce\xc4\n1 + 1").unwrap();
        let text = read_file(&file).unwrap();
        assert!(
            text.starts_with("// ") && text.ends_with("\n1 + 1"),
            "{text}"
        );
        std::fs::write(&file, "// 中文\n2").unwrap();
        assert_eq!(read_file(&file).unwrap(), "// 中文\n2");
        assert!(read_file(&dir.join("none.jsx")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

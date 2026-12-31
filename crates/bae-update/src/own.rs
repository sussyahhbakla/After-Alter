//! A copy of BAE that its user changed, or built: it is not replaced without them, and it is kept
//! where they find it when it is.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bae_delta::{PACKED, Packed};
use bae_i18n::tr;

use crate::patience::patiently;
use crate::place::{Kind, Place};

/// The folders beside the program for what the user adds: an update leaves that where it is.
const USERS: [&str; 2] = ["Plug-ins", "Scripts"];

const NOTE: &str = "How to go back - 怎么换回来.txt";
const OF_A_FOLDER: &str = "\
这是你改过的 BAE，更新时留下的，BAE 不会删它。
想换回来：退出 BAE，把这个文件夹里的东西全部拷到上一层，覆盖那里的。
以后有新版，BAE 还是会先问你。

This is the BAE you had changed. It was kept when BAE was updated, and BAE never deletes it.
To go back: quit BAE and copy everything in this folder into the one above, over what is there.
BAE asks you again before the next update.
";
const OF_A_BUNDLE: &str = "\
这是你改过的 BAE，更新时留下的，BAE 不会删它。
想换回来：退出 BAE，把这里的程序拖到上一层文件夹，替换那里的。
以后有新版，BAE 还是会先问你。

This is the BAE you had changed. It was kept when BAE was updated, and BAE never deletes it.
To go back: quit BAE and drag the program in here into the folder above, in place of the one there.
BAE asks you again before the next update.
";

/// What a changed copy of this version is called where it is kept.
pub(crate) fn name(product: &crate::Product) -> String {
    tr("{name} {version} (changed)")
        .replace("{name}", &product.name)
        .replace("{version}", &product.version.to_string())
}

impl Place {
    /// What is not as BAE's makers packed it, for the log; `None`: it is as they did.
    pub fn changed(&self) -> Option<String> {
        match Packed::read(&self.root) {
            Ok(packed) if packed.official => packed.changed(&self.root),
            Ok(_) => Some("packed by somebody else".into()),
            Err(error) => Some(format!("{PACKED}: {error}")),
        }
    }

    /// Where a copy called `name` is kept: beside a bundle; in the folder itself of others, which
    /// BAE may change for certain, and which may be all there is on a disk.
    pub(crate) fn free(&self, name: &str) -> PathBuf {
        let at = match self.kind {
            Kind::Bundle => self.root.parent().unwrap_or(&self.root),
            Kind::Folder => &self.root,
        };
        let mut names = std::iter::once(name.to_owned())
            .chain((2..).map(|number: u32| format!("{name} {number}")))
            .map(|name| at.join(name));
        // (There are more numbers than folders.)
        names.find(|to| !to.exists()).unwrap_or_default()
    }

    /// Keeps the installed version, as it is, under `name` ([`Self::free`]); where that is. The
    /// new one waits, complete.
    pub(crate) fn keep_own(&self, name: &str) -> io::Result<PathBuf> {
        // (As a whole or not at all.)
        let half = self.waiting.join("own");
        if half.exists() {
            patiently(|| fs::remove_dir_all(&half))?;
        }
        fs::create_dir_all(&half)?;
        let note = match self.kind {
            Kind::Bundle => {
                copy_bundle(
                    &self.root,
                    &half.join(self.root.file_name().unwrap_or_default()),
                )?;
                OF_A_BUNDLE
            }
            Kind::Folder => {
                for file in self.of_the_version()? {
                    let to = half.join(&file);
                    fs::create_dir_all(to.parent().unwrap_or(&half))?;
                    patiently(|| fs::copy(self.root.join(&file), &to))?;
                }
                OF_A_FOLDER
            }
        };
        // (With the mark every editor reads it as UTF-8.)
        fs::write(half.join(NOTE), format!("\u{feff}{note}"))?;
        let to = self.free(name);
        patiently(|| fs::rename(&half, &to))?;
        Ok(to)
    }

    /// The installed files that belong to the program: those a package has, and all in its folders.
    /// (Not everything there is: some unpack BAE into a folder with much else.)
    fn of_the_version(&self) -> io::Result<Vec<String>> {
        let mut top = BTreeSet::new();
        for entry in fs::read_dir(self.fresh())? {
            top.insert(entry?.file_name().to_string_lossy().into_owned());
        }
        for file in Packed::read(&self.root).unwrap_or_default().files.keys() {
            top.extend(file.split('/').next().map(str::to_owned));
        }
        let mut files = Vec::new();
        for name in top.iter().filter(|name| !USERS.contains(&name.as_str())) {
            let at = self.root.join(name);
            if at.is_dir() {
                let inside = crate::stage::files_in(&at)?;
                files.extend(inside.into_iter().map(|file| format!("{name}/{file}")));
            } else if at.is_file() {
                files.push(name.clone());
            }
        }
        Ok(files)
    }
}

/// With its signature and its marks. (Where the disk can, without taking any room.)
fn copy_bundle(from: &Path, to: &Path) -> io::Result<()> {
    let copy = |how: &[&str]| {
        let mut ditto = std::process::Command::new("/usr/bin/ditto");
        ditto.args(how).args([from, to]).output()
    };
    // (An older one does not know that.)
    let mut done = copy(&["--clone"])?;
    if !done.status.success() {
        done = copy(&[])?;
    }
    match done.status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!(
            "ditto: {}",
            String::from_utf8_lossy(&done.stderr).trim()
        ))),
    }
}

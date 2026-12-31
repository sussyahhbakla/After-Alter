//! What can go wrong, in the user's words.

use std::io;
use std::path::PathBuf;

use bae_i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Problem {
    /// No answer from where the releases are.
    NoConnection(String),
    /// The answer is not a release.
    NoRelease,
    /// The release has no package for this system, or none that is signed.
    NoPackage,
    /// Not signed by BAE.
    NotSigned,
    /// Not what the release says it is.
    Damaged,
    NoSpace,
    /// The folder BAE is in may not be changed.
    NoPermission(PathBuf),
    /// BAE runs from a disk image, or from where macOS put it for safety.
    NotInstalled,
    /// Not a copy of BAE from a package.
    NotAPackage,
    /// The user changed this copy, and did not say that it is to be replaced.
    OwnCopy,
    /// These programs of its folder run: another BAE, one that an agent uses, a plug-in's
    /// ([`Problem::who`] says which).
    InUse(String),
    /// Another BAE of this user gets it at the moment.
    Elsewhere,
    /// The new version does not start on this computer.
    DoesNotStart(String),
    /// The new version ended before its window was there.
    Ended(String),
    /// The computer or BAE was ended while the files were exchanged.
    Interrupted,
    /// The user stopped it.
    Stopped,
    Other(String),
}

impl Problem {
    /// Of a file operation in the folder BAE is in.
    pub(crate) fn of(error: &io::Error, place: &std::path::Path) -> Self {
        match error.kind() {
            io::ErrorKind::PermissionDenied => Problem::NoPermission(place.to_owned()),
            io::ErrorKind::ReadOnlyFilesystem => Problem::NotInstalled,
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Problem::NoSpace,
            _ => Problem::Other(error.to_string()),
        }
    }

    /// Whether it is the new version that does not work here; everything else may go well the
    /// next time.
    pub fn of_the_version(&self) -> bool {
        matches!(self, Problem::DoesNotStart(_) | Problem::Ended(_))
    }

    /// Whether the user can still do it by hand (download the package, unpack it).
    pub fn by_hand(&self) -> bool {
        !matches!(
            self,
            Problem::NoConnection(_)
                | Problem::NoRelease
                | Problem::Stopped
                | Problem::OwnCopy
                | Problem::InUse(_)
                | Problem::Elsewhere
        )
    }

    /// Whom the user has to close first.
    pub fn who(&self) -> Option<String> {
        match self {
            Problem::InUse(programs) => Some(crate::others::named(programs)),
            _ => None,
        }
    }

    pub fn sentence(&self) -> String {
        match self {
            Problem::NoConnection(why) => {
                tr("BAE cannot reach GitHub, where its new versions are. ({why})")
                    .replace("{why}", why)
            }
            Problem::NoRelease => tr("The download page did not say which version is the newest.").into(),
            Problem::NoPackage => tr("This version has no package that BAE can install by itself.").into(),
            Problem::NotSigned => tr("The downloaded package is not signed by BAE. It was deleted and not installed.").into(),
            Problem::Damaged => tr("The downloaded package is damaged. It was deleted and not installed.").into(),
            Problem::NoSpace => tr("There is not enough disk space for the update.").into(),
            Problem::NoPermission(place) => {
                tr("BAE may not change the folder it is in: {folder}")
                    .replace("{folder}", &place.display().to_string())
            }
            Problem::NotInstalled => tr("BAE runs from a disk image or a temporary place. Move it to the Applications folder first, then it can update itself.").into(),
            Problem::NotAPackage => tr("This copy of BAE did not come from a package, so it cannot update itself.").into(),
            Problem::OwnCopy => tr("This copy of BAE was changed, so it was not replaced.").into(),
            Problem::InUse(programs) => {
                let named = crate::others::named(programs);
                // (It begins the sentence.)
                let mut rest = named.chars();
                let first = rest.next().into_iter().flat_map(char::to_uppercase);
                let named: String = first.chain(rest).collect();
                tr("{programs} is open and uses BAE’s files. Close it first, then BAE can be updated.")
                    .replace("{programs}", &named)
            }
            Problem::Elsewhere => tr("Another BAE is downloading this version right now.").into(),
            Problem::DoesNotStart(why) => {
                tr("The new version does not start on this computer: {why}").replace("{why}", why)
            }
            Problem::Ended(how) => {
                tr("The new version ended before its window was there ({how}).")
                    .replace("{how}", how)
            }
            Problem::Interrupted => tr("The update was interrupted.").into(),
            Problem::Stopped => tr("The update was stopped.").into(),
            Problem::Other(why) => tr("The update failed: {why}").replace("{why}", why),
        }
    }
}

pub(crate) const ZH: &[(&str, &str)] = &[
    (
        "{programs} is using {file}. Close it or wait for it to finish, then try the update again.",
        "{programs} 正在使用 {file}。请关闭它或等它用完，再试一次更新。",
    ),
    (
        "This copy of BAE was changed, so it was not replaced.",
        "你这份 BAE 是改过的，没有换掉。",
    ),
    (
        "Another BAE is downloading this version right now.",
        "另一个 BAE 正在下载这一版。",
    ),
    (
        "BAE cannot reach GitHub, where its new versions are. ({why})",
        "连不上 GitHub，新版本在那里。（{why}）",
    ),
    (
        "The download page did not say which version is the newest.",
        "下载页没有说哪一版最新。",
    ),
    (
        "This version has no package that BAE can install by itself.",
        "这一版没有 BAE 能自己安装的安装包。",
    ),
    (
        "The downloaded package is not signed by BAE. It was deleted and not installed.",
        "下载的安装包没有 BAE 的签名。已经删掉，没有安装。",
    ),
    (
        "The downloaded package is damaged. It was deleted and not installed.",
        "下载的安装包是坏的。已经删掉，没有安装。",
    ),
    (
        "There is not enough disk space for the update.",
        "磁盘空间不够，装不下更新。",
    ),
    (
        "BAE may not change the folder it is in: {folder}",
        "BAE 没有权限修改自己所在的文件夹：{folder}",
    ),
    (
        "BAE runs from a disk image or a temporary place. Move it to the Applications folder first, then it can update itself.",
        "BAE 现在是从磁盘映像或临时位置打开的。先把它移到“应用程序”文件夹，才能自己更新。",
    ),
    (
        "This copy of BAE did not come from a package, so it cannot update itself.",
        "这一份 BAE 不是从安装包来的，不能自己更新。",
    ),
    (
        "{programs} is open and uses BAE’s files. Close it first, then BAE can be updated.",
        "{programs}还开着，占着 BAE 的文件。先把它关掉，就能更新了。",
    ),
    (
        "The new version does not start on this computer: {why}",
        "新版在这台电脑上启动不了：{why}",
    ),
    (
        "The new version ended before its window was there ({how}).",
        "新版还没有显示窗口就退出了（{how}）。",
    ),
    ("The update was interrupted.", "更新到一半中断了。"),
    ("The update was stopped.", "更新已停止。"),
    ("The update failed: {why}", "更新失败：{why}"),
];

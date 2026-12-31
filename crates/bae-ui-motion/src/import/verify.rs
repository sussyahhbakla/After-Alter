//! Import diagnostics. Decode requested sequence frames sequentially off the UI thread.
use super::{Probed, formats};
use crate::dialogs::{Dialog, SharedDialogs};
use bae_import::ranges;
use bae_media::SequenceMode;
use bae_ui::{PanelContext, tr};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct FormatWarmUp;
impl bae_gpu::WarmUp for FormatWarmUp {
    fn name(&self) -> &str {
        "import format registry"
    }
    fn run(&self, _: &Arc<bae_gpu::GpuContext>) -> Result<(), String> {
        formats();
        Ok(())
    }
}

#[derive(Default, Debug)]
pub(crate) struct FrameChecks {
    pending: VecDeque<(String, PathBuf, String, SequenceMode)>,
    notices: VecDeque<(String, String)>,
    running: bool,
}

impl FrameChecks {
    pub(crate) fn next_notice(&mut self) -> Option<Dialog> {
        self.notices
            .pop_front()
            .map(|(title, message)| Dialog::Alert { title, message })
    }
}

/// The lines of `said`, "name — reason", with a reason that many files have said once: after the
/// names of the first of them.
fn by_reason(said: &[String]) -> Vec<String> {
    const NAMES: usize = 10;
    let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in said {
        // (With this dash in its name a file has a line of its own.)
        let (name, reason) = line.split_once(" — ").unwrap_or((line, ""));
        let known = reasons.iter_mut().find(|(is, _)| *is == reason);
        match known.filter(|_| !reason.is_empty()) {
            Some((_, names)) => names.push(name),
            None => reasons.push((reason, vec![name])),
        }
    }
    let line = |(reason, names): (&str, Vec<&str>)| {
        let mut line = names[..names.len().min(NAMES)].join(", ");
        if names.len() > NAMES {
            let more = tr("and {n} more").replace("{n}", &(names.len() - NAMES).to_string());
            line = format!("{line} {more}");
        }
        match reason {
            "" => line,
            reason => format!("{line} — {reason}"),
        }
    };
    reasons.into_iter().map(line).collect()
}

pub(super) fn report(cx: &PanelContext<'_>, title: &str, mut result: Probed) {
    result.notices = by_reason(&result.notices);
    if !result.failed.is_empty() {
        result.notices.insert(
            0,
            format!(
                "{}\n{}",
                tr("These files could not be imported because their format is not supported:"),
                by_reason(&result.failed).join("\n")
            ),
        );
    }
    if result.notices.is_empty() && result.sequences_to_verify.is_empty() {
        return;
    }
    let dialogs = crate::dialogs::shared(cx.resources);
    let mut d = dialogs.lock();
    if !result.notices.is_empty() {
        d.frame_checks
            .notices
            .push_back((title.to_owned(), result.notices.join("\n")));
        if d.open.is_none() {
            d.open = d.frame_checks.next_notice();
        }
    }
    d.frame_checks.pending.extend(
        result
            .sequences_to_verify
            .into_iter()
            .map(|(path, name, mode)| (title.to_owned(), path, name, mode)),
    );
    if d.frame_checks.running || d.frame_checks.pending.is_empty() {
        return;
    }
    d.frame_checks.running = true;
    drop(d);
    let worker = dialogs.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("bae-verify-sequences".into())
        .spawn(move || run(&worker))
    {
        let mut d = dialogs.lock();
        d.frame_checks.running = false;
        d.frame_checks.pending.clear();
        d.frame_checks.notices.push_back((
            title.to_owned(),
            format!("{} {error}", tr("Could not verify the image sequence.")),
        ));
    }
}

/// Clears `running` however the worker ends (a decoder panic on a damaged
/// frame included), so later imports are checked again.
struct Running<'a>(&'a SharedDialogs);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.lock().frame_checks.running = false;
    }
}

fn run(dialogs: &SharedDialogs) {
    bae_gpu::warm_up::lower_priority();
    let _running = Running(dialogs);
    loop {
        let (title, path, name, mode) = {
            let mut d = dialogs.lock();
            let Some(job) = d.frame_checks.pending.pop_front() else {
                return;
            };
            job
        };
        if let Some(message) = verify(&path, &name, mode) {
            dialogs
                .lock()
                .frame_checks
                .notices
                .push_back((title, message));
            // The dialog host shows it on the next frame: wake the UI then,
            // not on a timer while the check runs.
            bae_gpu::warm_up::request_redraw();
        }
    }
}

fn verify(path: &Path, name: &str, mode: SequenceMode) -> Option<String> {
    let sequence = if mode == SequenceMode::Alphabetical {
        bae_media::sequence::alphabetical_sequence(path).map(Some)
    } else {
        bae_media::sequence::detect_sequence(path)
    };
    let Ok(Some(seq)) = sequence else {
        return Some(format!(
            "{} — {}",
            path.display(),
            tr("Could not verify the image sequence.")
        ));
    };
    let bad: Vec<_> = seq
        .frames
        .iter()
        .copied()
        .filter(|&n| {
            let path = seq.path_for(n);
            formats()
                .open(&path, &Default::default())
                .and_then(|mut s| s.decode_cpu(&bae_media::FrameRequest::new(0)))
                .is_err()
        })
        .collect();
    (!bad.is_empty()).then(|| format!("{name} — {}: {}", tr("Unreadable frames"), ranges(&bad)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_of_many_files_is_said_once() {
        let said = [
            "readme.txt",
            "1.heic — Install it.",
            "a — b.heic — Install it.",
            "2.heic — Install it.",
            "notes.doc",
            "c.braw — Another codec",
        ];
        assert_eq!(
            by_reason(&said.map(String::from)),
            [
                "readme.txt",
                "1.heic, 2.heic — Install it.",
                "a — b.heic — Install it.",
                "notes.doc",
                "c.braw — Another codec",
            ]
        );
        let many: Vec<_> = (0..40).map(|n| format!("{n}.heic — Install it.")).collect();
        let said = by_reason(&many);
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("0.heic, 1.heic, "));
        assert!(said[0].ends_with(", 9.heic and 30 more — Install it."));
    }
}

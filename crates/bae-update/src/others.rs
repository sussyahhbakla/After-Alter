//! Who else runs from BAE's folder while a new version is to take its place. Files of a program
//! that runs cannot be replaced on Windows, and nobody's work is to be broken off.
//!
//! What only passes on what an AI tool asks the open BAE (`bae mcp --attach`) has nothing of its
//! own, and nobody to talk to once BAE has ended: it does not count, and is ended when its turn
//! comes. (The AI tool may start it again at once: [`crate::step`].) All others are the user's to
//! close, who is told which they are ([`Problem::InUse`]).

use bae_i18n::tr;

use crate::{Place, Problem, Product};

/// What a program from BAE's folder is there for, by what it was started with.
#[derive(Debug, PartialEq, Eq)]
enum Who {
    /// Passes on what an agent says to the BAE that is open.
    Relay,
    /// It ends with the BAE it belongs to.
    Helper,
    /// The user's to close: what [`named`] says of it.
    Named(String),
}

fn who(arguments: &[String]) -> Who {
    let has = |what: &str| arguments.iter().any(|argument| argument == what);
    let mut words = arguments.iter().map(String::as_str);
    let command = loop {
        match words.next() {
            Some("--log") => drop(words.next()),
            Some(word) if word.starts_with('-') => {}
            word => break word,
        }
    };
    match command {
        Some("mcp") if has("--attach") => Who::Relay,
        Some("mcp") => Who::Named(AI_TOOL.into()),
        Some("plugin") if has("runner") => Who::Helper,
        // (A project's file is not a command.)
        Some(command) if command.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') => {
            Who::Named(format!("{COMMAND}{command}"))
        }
        _ => Who::Named(WINDOW.into()),
    }
}

const AI_TOOL: &str = "bae mcp";
const COMMAND: &str = "bae ";
const WINDOW: &str = "BAE";
const AND: &str = ", ";

/// What [`Problem::InUse`] says, in the user's words. (It is written down by one program and read
/// by another, which may speak another language.)
pub(crate) fn named(programs: &str) -> String {
    let named = |program: &str| match (program, program.strip_prefix(COMMAND)) {
        (AI_TOOL, _) => tr("an AI tool (bae mcp)").into(),
        // (The last is what BAE wrote until 0.2.12, whichever it was.)
        (WINDOW | "bae" | "bae.exe", _) => tr("another BAE").into(),
        (_, Some(command)) => {
            tr("BAE on the command line (bae {command})").replace("{command}", command)
        }
        (program, None) => tr("a plug-in’s process ({program})").replace("{program}", program),
    };
    let all: Vec<String> = programs.split(AND).map(named).collect();
    all.join(tr(AND))
}

/// Those there are now, without this process.
#[derive(Default)]
pub(crate) struct Others {
    relays: Vec<u32>,
    /// The user's to close.
    names: Vec<String>,
    /// Plug-ins' processes: they end with the BAE they belong to.
    helpers: Vec<String>,
    #[cfg(windows)]
    runners: Vec<u32>,
}

/// Where the program goes that is replaced while it runs.
pub(crate) fn aside(place: &Place) -> std::path::PathBuf {
    place.waiting.join("aside")
}

impl Others {
    /// Looks at every process there is: not for the thread of the window.
    pub(crate) fn of(product: &Product, place: &Place) -> Self {
        let name = |path: &std::path::Path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.into_owned()
        };
        let own = name(&place.program(product)).to_lowercase();
        let aside = aside(place);
        let mut others = Others::default();
        for (pid, program) in bae_platform::process::run_from(&place.root) {
            let was = program.starts_with(&aside);
            // (What puts a version in place runs from there.)
            if program.starts_with(&place.waiting) && !was {
                continue;
            }
            let who = match name(&program).to_lowercase() == own {
                false => Who::Helper,
                true => match bae_platform::process::arguments(pid) {
                    Some(arguments) => who(&arguments),
                    // It ended meanwhile, or is somebody else's on this computer.
                    None if bae_platform::process::signal(pid, 0).is_err() => continue,
                    None => who(&[]),
                },
            };
            match who {
                Who::Relay => others.relays.push(pid),
                Who::Helper => {
                    #[cfg(windows)]
                    if name(&program).eq_ignore_ascii_case("bae-aex-runner.exe")
                        && bae_platform::process::real_path(&program)
                            == Some(place.root.join("bae-aex-runner.exe"))
                    {
                        others.runners.push(pid);
                    }
                    others.helpers.push(name(&program));
                }
                Who::Named(name) if !was => others.names.push(name),
                Who::Named(_) => {}
            }
        }
        for all in [&mut others.names, &mut others.helpers] {
            all.sort();
            all.dedup();
        }
        others
    }

    /// Those the user has to close first.
    pub(crate) fn to_close(&self) -> Option<Problem> {
        (!self.names.is_empty()).then(|| Problem::InUse(self.names.join(AND)))
    }

    /// Those, and what should have ended with BAE.
    pub(crate) fn still_there(&self) -> Option<Problem> {
        if let Some(problem) = self.to_close() {
            return Some(problem);
        }
        #[cfg(windows)]
        if !self.runners.is_empty() {
            return Some(Problem::Other(tr("BAE’s plug-in runner is still using its files. Restart the computer and try the update again.").into()));
        }
        (!self.helpers.is_empty()).then(|| Problem::InUse(self.helpers.join(AND)))
    }

    /// Older crashes and nested runners can have a different or absent parent.
    /// Leave them alone while another window or command may still be using them.
    #[cfg(windows)]
    pub(crate) fn finish_runners(&self, place: &Place) {
        if self.names.is_empty() {
            for &pid in &self.runners {
                crate::windows::finish_runner(&place.root, pid);
            }
        }
    }

    /// Whether an AI tool is connected.
    pub(crate) fn has_relays(&self) -> bool {
        !self.relays.is_empty()
    }

    /// Ends what only passes something on.
    pub(crate) fn end_relays(&self) {
        for pid in &self.relays {
            // (It may have ended by itself.)
            let _ = bae_platform::process::signal(*pid, 15);
        }
    }
}

pub(crate) const ZH: &[(&str, &str)] = &[
    (
        "BAE’s plug-in runner is still using its files. Restart the computer and try the update again.",
        "BAE 的插件进程仍在占用文件。请重启电脑以后再更新。",
    ),
    ("an AI tool (bae mcp)", "AI 工具（bae mcp）"),
    (
        "BAE on the command line (bae {command})",
        "命令行里的 BAE（bae {command}）",
    ),
    ("another BAE", "另一个 BAE"),
    ("a plug-in’s process ({program})", "插件的进程（{program}）"),
    (", ", "、"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_in_the_way_is_told_by_what_it_was_started_with() {
        let of = |line: &str| who(&line.split(' ').map(str::to_owned).collect::<Vec<_>>());
        let is = |name: &str| Who::Named(name.into());
        assert_eq!(of("mcp --attach"), Who::Relay);
        assert_eq!(of("--log debug mcp --attach --name x"), Who::Relay);
        assert_eq!(of("plugin runner"), Who::Helper);
        // It may have a project open, or be at work on one.
        assert_eq!(of("mcp film.bae"), is(AI_TOOL));
        assert_eq!(of("render film.bae --comp A"), is("bae render"));
        assert_eq!(of("film.bae"), is(WINDOW));
        assert_eq!(of("--safe-mode"), is(WINDOW));
        assert_eq!(who(&[]), is(WINDOW));
    }

    #[test]
    fn they_are_named_in_the_users_words() {
        let all = "BAE, bae mcp, bae render, bae-aex-runner.exe";
        assert_eq!(
            named(all),
            "another BAE, an AI tool (bae mcp), BAE on the command line (bae render), \
             a plug-in’s process (bae-aex-runner.exe)"
        );
        // What 0.2.12 wrote.
        assert_eq!(named("bae.exe"), "another BAE");
        let said = Problem::InUse("bae mcp".into()).sentence();
        assert!(said.starts_with("An AI tool (bae mcp) is open"), "{said}");
    }

    #[cfg(windows)]
    #[test]
    fn a_stuck_runner_does_not_ask_for_manual_process_cleanup() {
        let others = Others {
            runners: vec![1],
            ..Default::default()
        };
        let problem = others.still_there().unwrap();
        assert!(problem.who().is_none());
        assert!(problem.sentence().contains("Restart the computer"));
    }
}
